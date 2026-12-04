//! NVIDIA's management library (NVML), loaded at run time: `nvml.dll` from System32 on Windows,
//! `libnvidia-ml.so.1` (installed with the NVIDIA driver) on Linux. Read-only queries only: clocks, the
//! performance state, power and its limit, load and temperature.
//!
//! Asking NVML anything wakes a sleeping laptop GPU, so callers ask only while a page that shows the GPU is
//! open (and on Linux check `crate::sysfs::pci::nvidia_asleep` first where they poll in the background).

use crate::clocks::GpuClocks;
use std::ffi::c_void;

type Fn0 = unsafe extern "C" fn() -> i32;
type FnCount = unsafe extern "C" fn(*mut u32) -> i32;
type FnHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type FnName = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32;
type FnClock = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type FnU32 = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type FnTemp = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct Utilization {
    gpu: u32,
    memory: u32,
}
type FnUtil = unsafe extern "C" fn(*mut c_void, *mut Utilization) -> i32;

const NVML_CLOCK_GRAPHICS: u32 = 0;
const NVML_CLOCK_MEM: u32 = 2;
const NVML_TEMPERATURE_GPU: u32 = 0;

/// The loaded library, the first GPU's handle and the functions used.
pub struct Nvml {
    device: *mut c_void,
    name: String,
    clock: FnClock,
    max_clock: FnClock,
    pstate: FnU32,
    power: FnU32,
    util: FnUtil,
    temp: FnTemp,
    limit: FnU32,
    shutdown: Fn0,
}

// SAFETY: NVML is thread-safe (documented); the handle is only used through `&self` / `&mut self` of a value
// the caller keeps behind a mutex.
unsafe impl Send for Nvml {}

/// Looks up `name` (NUL-terminated) in the loaded library.
#[cfg(windows)]
fn loader() -> Result<impl Fn(&[u8]) -> Result<*const c_void, String>, String> {
    use windows::core::{w, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    // SAFETY: nvml.dll from System32 only (no search of the current or app folder).
    let lib = unsafe { LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|_| "no NVIDIA driver library (nvml.dll)".to_string())?;
    Ok(move |name: &[u8]| {
        // SAFETY: `name` is NUL-terminated.
        unsafe { GetProcAddress(lib, PCSTR(name.as_ptr())) }.map(|f| f as *const c_void).ok_or_else(|| format!("nvml.dll has no {}", String::from_utf8_lossy(&name[..name.len() - 1])))
    })
}

#[cfg(target_os = "linux")]
fn loader() -> Result<impl Fn(&[u8]) -> Result<*const c_void, String>, String> {
    // SAFETY: dlopen by soname (the driver installs it in the system library path); the handle stays loaded
    // for the process's life (NVML is never unloaded while a handle from it may be used).
    let lib = unsafe { libc::dlopen(c"libnvidia-ml.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if lib.is_null() {
        return Err("no NVIDIA driver library (libnvidia-ml.so.1): the proprietary NVIDIA driver isn't installed".into());
    }
    let lib = lib as usize;
    Ok(move |name: &[u8]| {
        // SAFETY: `name` is NUL-terminated; `lib` is a live dlopen handle.
        let p = unsafe { libc::dlsym(lib as *mut c_void, name.as_ptr().cast()) };
        if p.is_null() {
            Err(format!("libnvidia-ml.so.1 has no {}", String::from_utf8_lossy(&name[..name.len() - 1])))
        } else {
            Ok(p as *const c_void)
        }
    })
}

impl Nvml {
    /// Loads the library and opens the first GPU.
    pub fn open() -> Result<Nvml, String> {
        let get = loader()?;
        // SAFETY: every function is looked up by its documented name and called with the documented C
        // signature. The library is shut down once: on a failure here, or when the `Nvml` built at the end is
        // dropped.
        unsafe {
            let f = |name: &[u8]| get(name);
            let init: Fn0 = std::mem::transmute::<*const c_void, Fn0>(f(b"nvmlInit_v2\0")?);
            let shutdown: Fn0 = std::mem::transmute::<*const c_void, Fn0>(f(b"nvmlShutdown\0")?);
            let count: FnCount = std::mem::transmute::<*const c_void, FnCount>(f(b"nvmlDeviceGetCount_v2\0")?);
            let handle: FnHandle = std::mem::transmute::<*const c_void, FnHandle>(f(b"nvmlDeviceGetHandleByIndex_v2\0")?);
            let name_fn: FnName = std::mem::transmute::<*const c_void, FnName>(f(b"nvmlDeviceGetName\0")?);
            let clock: FnClock = std::mem::transmute::<*const c_void, FnClock>(f(b"nvmlDeviceGetClockInfo\0")?);
            let max_clock: FnClock = std::mem::transmute::<*const c_void, FnClock>(f(b"nvmlDeviceGetMaxClockInfo\0")?);
            let pstate: FnU32 = std::mem::transmute::<*const c_void, FnU32>(f(b"nvmlDeviceGetPerformanceState\0")?);
            let power: FnU32 = std::mem::transmute::<*const c_void, FnU32>(f(b"nvmlDeviceGetPowerUsage\0")?);
            let util: FnUtil = std::mem::transmute::<*const c_void, FnUtil>(f(b"nvmlDeviceGetUtilizationRates\0")?);
            let temp: FnTemp = std::mem::transmute::<*const c_void, FnTemp>(f(b"nvmlDeviceGetTemperature\0")?);
            let limit: FnU32 = std::mem::transmute::<*const c_void, FnU32>(f(b"nvmlDeviceGetEnforcedPowerLimit\0")?);
            let st = init();
            if st != 0 {
                return Err(format!("the NVIDIA library didn't start (NVML {st})"));
            }
            let mut c = 0u32;
            if count(&mut c) != 0 || c == 0 {
                shutdown();
                return Err("no NVIDIA GPU found".into());
            }
            let mut device = std::ptr::null_mut();
            if handle(0, &mut device) != 0 {
                shutdown();
                return Err("the NVIDIA GPU can't be opened".into());
            }
            let mut buf = [0u8; 96];
            let name = if name_fn(device, buf.as_mut_ptr(), buf.len() as u32) == 0 { String::from_utf8_lossy(&buf[..buf.iter().position(|b| *b == 0).unwrap_or(0)]).into_owned() } else { "NVIDIA GPU".into() };
            Ok(Nvml { device, name, clock, max_clock, pstate, power, util, temp, limit, shutdown })
        }
    }

    /// Every reading now; a query the GPU doesn't answer is `None`.
    pub fn read(&self) -> GpuClocks {
        let ok = |st: i32, v: u32| (st == 0).then_some(v);
        // SAFETY: the device handle from `open`, out-pointers to locals.
        unsafe {
            let (mut core, mut mem, mut max_core, mut max_mem, mut p, mut mw, mut t, mut lim) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
            let mut u = Utilization::default();
            let core = ok((self.clock)(self.device, NVML_CLOCK_GRAPHICS, &mut core), core);
            let mem = ok((self.clock)(self.device, NVML_CLOCK_MEM, &mut mem), mem);
            let max_core = ok((self.max_clock)(self.device, NVML_CLOCK_GRAPHICS, &mut max_core), max_core);
            let max_mem = ok((self.max_clock)(self.device, NVML_CLOCK_MEM, &mut max_mem), max_mem);
            let pstate = ok((self.pstate)(self.device, &mut p), p);
            let power_w = ok((self.power)(self.device, &mut mw), mw).map(|mw| mw as f64 / 1_000.0);
            let load = ((self.util)(self.device, &mut u) == 0).then_some(u.gpu);
            let temp = ok((self.temp)(self.device, NVML_TEMPERATURE_GPU, &mut t), t);
            let power_limit_w = ok((self.limit)(self.device, &mut lim), lim).map(|mw| mw as f64 / 1_000.0);
            GpuClocks { name: self.name.clone(), core_mhz: core, mem_mhz: mem, max_core_mhz: max_core, max_mem_mhz: max_mem, pstate, power_w, load_pct: load, temp_c: temp, power_limit_w }
        }
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        // SAFETY: started in `open`.
        unsafe {
            (self.shutdown)();
        }
    }
}
