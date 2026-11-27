//! Where readings come from, in order: the hardware service (normal), a direct firmware read when this app
//! runs elevated, or the 2026-10-07 capture when the person turns on demo data. Never a guess: with none of
//! these the app says so and shows the system's own numbers (CPU power, RAM, GPU, network, processes) only.
//!
//! On Linux "direct" is the kernel's alienware-wmi driver through sysfs (any user may read it; coretemp and
//! NVML fill what it lacks), and the system's numbers come from RAPL, NVML and `/proc/net/dev`
//! ([`Counters`]).

#[cfg(windows)]
use crate::processes::gpu_pid;
use crate::processes::{Sampler, Top};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Service,
    Direct,
    Demo,
    Unavailable,
}

/// One moment of the charts, with what was using the machine then.
#[derive(Debug, Clone, Serialize)]
pub struct Point {
    pub t: u64,
    /// Wall-clock time, ms since the Unix epoch (for the hover read-out).
    pub at: u64,
    pub cpu_c: Option<i64>,
    pub gpu_c: Option<i64>,
    pub cpu_w: Option<f64>,
    pub fans: Vec<Option<u64>>,
    pub profile: Option<String>,
    pub ram_gb: f64,
    /// Total CPU load, % of all cores.
    pub cpu_pct: f64,
    pub gpu_pct: Option<f64>,
    pub net_kbps: Option<f64>,
    pub top: Top,
}

#[derive(Default)]
pub struct State {
    pub source: Option<Source>,
    pub snapshot: Option<Value>,
    pub lists: Option<Value>,
    pub power: Option<Value>,
    pub error: Option<String>,
    pub history: VecDeque<Point>,
    /// Alert texts already shown, with when (ms since start).
    pub announced: Vec<(String, u64)>,
    pub updated: Option<Instant>,
}

pub const HISTORY: usize = 600;

pub type Shared = Arc<Mutex<State>>;

#[cfg(windows)]
const COUNTERS: &[&str] = &["\\Energy Meter(*)\\Power", "\\Processor Information(_Total)\\% Processor Performance", "\\GPU Engine(*)\\Utilization Percentage", "\\Network Interface(*)\\Bytes Total/sec"];

/// One sample of the system's own numbers.
struct Sample {
    power: Value,
    gpu_by_pid: HashMap<u32, f64>,
    gpu_pct: Option<f64>,
    net_kbps: Option<f64>,
}

/// The system's own numbers, sampled each tick: Windows' performance counters, or on Linux the RAPL energy
/// counters, NVML (only while the GPU is awake: asking wakes it) and `/proc/net/dev`.
#[derive(Default)]
struct Counters {
    #[cfg(target_os = "linux")]
    linux: Option<LinuxCounters>,
}

#[cfg(target_os = "linux")]
struct LinuxCounters {
    rapl: wiregent_hw::sysfs::rapl::Rapl,
    net: wiregent_hw::sysfs::net::NetRate,
    nvml: Option<Result<wiregent_hw::nvml::Nvml, String>>,
}

impl Counters {
    #[cfg(windows)]
    fn sample(&mut self) -> Sample {
        windows_counters()
    }

    #[cfg(target_os = "linux")]
    fn sample(&mut self) -> Sample {
        let root = std::path::Path::new("/");
        let c = self.linux.get_or_insert_with(|| LinuxCounters { rapl: wiregent_hw::sysfs::rapl::Rapl::open(root), net: Default::default(), nvml: None });
        // The tick's own pace (about 1.6 s) is the energy counters' interval.
        let rails = c.rapl.read().unwrap_or_default();
        let w = |suffix: &str| rails.iter().find(|(n, _)| n.ends_with(suffix)).map(|(_, w)| (w * 10.0).round() / 10.0);
        let gpu_pct = if wiregent_hw::sysfs::pci::nvidia_asleep(root) == Some(false) {
            match c.nvml.get_or_insert_with(wiregent_hw::nvml::Nvml::open) {
                Ok(n) => n.read().load_pct.map(|p| p as f64),
                Err(_) => None,
            }
        } else {
            None
        };
        Sample { power: json!({ "cpuPackageW": w("_pkg"), "cpuCoresW": w("_pp0"), "cpuPerformancePct": null }), gpu_by_pid: HashMap::new(), gpu_pct, net_kbps: c.net.sample(root) }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn sample(&mut self) -> Sample {
        Sample { power: json!({}), gpu_by_pid: HashMap::new(), gpu_pct: None, net_kbps: None }
    }
}

/// One sample of the Windows counters: CPU package power, GPU engines (per process), network total.
#[cfg(windows)]
fn windows_counters() -> Sample {
    let rows = wiregent_hw::power::sample_paths(COUNTERS, Duration::from_millis(400)).unwrap_or_default();
    let mw = |inst: &str| rows.iter().find(|(p, i, _)| p.contains("Energy Meter") && i == inst).and_then(|(_, _, v)| v.as_ref().ok().map(|mw| (mw / 100.0).round() / 10.0));
    let perf = rows.iter().find(|(p, _, _)| p.contains("% Processor Performance")).and_then(|(_, _, v)| v.as_ref().ok().copied());
    let mut gpu_by_pid: HashMap<u32, f64> = HashMap::new();
    let mut per_engine: HashMap<String, f64> = HashMap::new();
    for (p, inst, v) in &rows {
        if !p.contains("GPU Engine") {
            continue;
        }
        let Ok(v) = v else { continue };
        if let Some(pid) = gpu_pid(inst) {
            let e = gpu_by_pid.entry(pid).or_default();
            *e = e.max(*v);
        }
        let engine = inst.split("_engtype_").nth(1).unwrap_or("").to_string();
        *per_engine.entry(engine).or_default() += v;
    }
    let gpu_pct = per_engine.values().copied().fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v)))).map(|v| v.min(100.0).round());
    let net: Vec<f64> = rows.iter().filter(|(p, _, _)| p.contains("Network Interface")).filter_map(|(_, _, v)| v.as_ref().ok().copied()).collect();
    let net_kbps = (!net.is_empty()).then(|| (net.iter().sum::<f64>() / 1024.0).round());
    Sample { power: json!({ "cpuPackageW": mw("RAPL_Package0_PKG"), "cpuCoresW": mw("RAPL_Package0_PP0"), "cpuPerformancePct": perf }), gpu_by_pid, gpu_pct, net_kbps }
}

fn sensor(snapshot: &Value, name: &str) -> Option<i64> {
    snapshot["sensors"].as_array()?.iter().find(|s| s["name"] == name).and_then(|s| s["celsius"].as_i64())
}

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Runs forever on its own thread. `demo` is read each tick (the person can switch it on and off).
/// `on_reading` sees every tick's source, time (ms since start) and snapshot, after the state is updated.
pub fn run(state: Shared, demo: Arc<Mutex<bool>>, on_alert: impl Fn(String) + Send + 'static, on_reading: impl Fn(Source, u64, &Value) + Send + 'static) {
    use wiregent_hw::reader::Reader;
    let start = Instant::now();
    #[cfg(windows)]
    let mut direct: Option<Reader<Box<dyn wiregent_hw::Firmware>>> = None;
    let mut counters = Counters::default();
    let mut demo_reader: Option<Reader<Box<dyn wiregent_hw::Firmware>>> = None;
    let mut sampler = Sampler::new();
    let mut last_tick = Instant::now();
    loop {
        let t = start.elapsed().as_millis() as u64;
        let (mut source, mut snapshot, mut lists, mut error) = (Source::Unavailable, None, None, None);
        #[cfg(windows)]
        if wiregent_hw::client::service_present() {
            use wiregent_hw::proto::{Request, Response, PIPE_NAME};
            match wiregent_hw::client::request(PIPE_NAME, &Request::Snapshot, wiregent_hw::client::SERVICE_IMAGE) {
                Ok(Response::Snapshot { snapshot: s, .. }) => {
                    source = Source::Service;
                    snapshot = s;
                    if let Ok(Response::Lists { lists: l }) = wiregent_hw::client::request(PIPE_NAME, &Request::Lists, wiregent_hw::client::SERVICE_IMAGE) {
                        lists = Some(l);
                    }
                }
                Ok(other) => error = Some(format!("the hardware service answered {other:?}")),
                Err(e) => error = Some(format!("{e:#}")),
            }
        }
        #[cfg(windows)]
        if source == Source::Unavailable && wiregent_hw::is_admin() {
            if direct.is_none() {
                direct = wiregent_hw::wmi::Awcc::open().and_then(|fw| Reader::new(Box::new(fw) as Box<dyn wiregent_hw::Firmware>)).map_err(|e| error = Some(format!("{e:#}"))).ok();
            }
            if let Some(r) = direct.as_mut() {
                source = Source::Direct;
                snapshot = serde_json::to_value(r.tick(t)).ok();
                lists = serde_json::to_value(r.lists()).ok();
            }
        }
        // Linux: the alienware-wmi driver (and coretemp / NVML) through sysfs, readable by any user.
        #[cfg(not(windows))]
        if source == Source::Unavailable {
            match crate::platform::linux_reading(t) {
                Ok((s, l)) => {
                    source = Source::Direct;
                    snapshot = Some(s);
                    lists = Some(l);
                }
                Err(e) => error = Some(e),
            }
        }
        if source == Source::Unavailable && *demo.lock().unwrap() {
            let r = demo_reader.get_or_insert_with(|| Reader::new(Box::new(wiregent_hw::replay::Replay::october()) as Box<dyn wiregent_hw::Firmware>).expect("the October capture decodes"));
            source = Source::Demo;
            snapshot = serde_json::to_value(r.tick(t)).ok();
            lists = serde_json::to_value(r.lists()).ok();
        }
        let win = counters.sample();
        let (top, ram_gb, cpu_pct) = sampler.sample(&win.gpu_by_pid, last_tick.elapsed().as_secs_f64());
        last_tick = Instant::now();
        let mut alerts = Vec::new();
        let snapshot_for_rules = snapshot.clone();
        {
            let mut st = state.lock().unwrap();
            let s = snapshot.clone().unwrap_or(Value::Null);
            st.history.push_back(Point {
                t,
                at: now_epoch_ms(),
                cpu_c: sensor(&s, "CPU"),
                gpu_c: sensor(&s, "GPU"),
                cpu_w: win.power["cpuPackageW"].as_f64(),
                fans: s["fans"].as_array().map(|f| f.iter().map(|x| x["rpm"].as_u64()).collect()).unwrap_or_default(),
                profile: s["profile_name"].as_str().map(String::from),
                ram_gb,
                cpu_pct,
                gpu_pct: win.gpu_pct,
                net_kbps: win.net_kbps,
                top,
            });
            while st.history.len() > HISTORY {
                st.history.pop_front();
            }
            for a in s["alerts"].as_array().into_iter().flatten() {
                let text = alert_text(a);
                if should_announce(&mut st.announced, source, &text, t) {
                    alerts.push(text);
                }
            }
            st.source = Some(source);
            st.snapshot = snapshot;
            if lists.is_some() {
                st.lists = lists;
            }
            st.power = Some(win.power);
            st.error = error;
            st.updated = Some(Instant::now());
        }
        for a in alerts {
            on_alert(a);
        }
        if let Some(s) = &snapshot_for_rules {
            on_reading(source, t, s);
        }
        let hot = state.lock().unwrap().history.back().and_then(|p| p.cpu_c).unwrap_or(0) >= 80;
        std::thread::sleep(Duration::from_millis(if hot { 700 } else { 1_600 }));
    }
}

/// The same alert again within this long is the same episode (the service's snapshot can repeat one).
pub const REANNOUNCE_MS: u64 = 10 * 60_000;

/// Whether to show this alert: never for demo data, and not twice within [`REANNOUNCE_MS`]. A later episode
/// of the same fault is shown again (it used to stay silent for the rest of the session).
pub fn should_announce(announced: &mut Vec<(String, u64)>, source: Source, text: &str, t_ms: u64) -> bool {
    if source == Source::Demo {
        return false;
    }
    announced.retain(|(_, at)| t_ms.saturating_sub(*at) < REANNOUNCE_MS);
    if announced.iter().any(|(x, _)| x == text) {
        return false;
    }
    announced.push((text.to_string(), t_ms));
    true
}

/// The person-facing text of a reader alert (shared with the command line).
pub use cockpit_core::readout::alert_text;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_show_once_per_episode_and_never_for_demo_data() {
        let mut seen = Vec::new();
        assert!(!should_announce(&mut seen, Source::Demo, "a", 0), "demo data never alerts");
        assert!(should_announce(&mut seen, Source::Direct, "a", 0));
        assert!(!should_announce(&mut seen, Source::Service, "a", 1_000), "the same episode");
        assert!(should_announce(&mut seen, Source::Direct, "b", 2_000), "a different alert");
        assert!(!should_announce(&mut seen, Source::Direct, "a", REANNOUNCE_MS - 1));
        assert!(should_announce(&mut seen, Source::Direct, "a", REANNOUNCE_MS), "a later episode is shown again");
    }
}
