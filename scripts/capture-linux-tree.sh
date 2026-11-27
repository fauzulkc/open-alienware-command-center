#!/bin/bash
# Prints what Alien Cockpit reads on this Linux machine as a fixture tree (the `== path` format of
# crates/hw/src/sysfs/tree.rs), so the tests can run against a real capture:
#
#   sudo scripts/capture-linux-tree.sh > crates/hw/tests/fixtures/linux/x17r2.tree
#
# READ-ONLY: it only reads files (cat, od). It writes nothing to sysfs, opens no device node, and changes no
# setting. Root is needed only for the files root keeps (RAPL energy counters, debugfs); without it those are
# left out. Serial numbers are not captured. Check the output before committing it.
set -u
emit() { # path
    local p=$1
    [ -f "$p" ] && [ -r "$p" ] || return 0
    case "$p" in *serial*) return 0 ;; esac
    local v
    v=$(cat "$p" 2>/dev/null) || return 0
    printf '== %s\n%s\n' "${p#/}" "$v"
}
emit_hex() {
    local p=$1
    [ -r "$p" ] || return 0
    printf '== %s @hex\n' "${p#/}"
    od -An -tx1 -v "$p" | sed 's/^ //'
}
echo "# Captured $(date -u +%Y-%m-%d) from $(cat /sys/class/dmi/id/product_name 2>/dev/null), kernel $(uname -r), by scripts/capture-linux-tree.sh"
for f in sys_vendor product_name bios_version; do emit /sys/class/dmi/id/$f; done
emit /proc/cmdline
for d in /sys/class/platform-profile/*; do for f in name choices profile; do emit "$d/$f"; done; done
emit /sys/firmware/acpi/platform_profile; emit /sys/firmware/acpi/platform_profile_choices
for d in /sys/class/hwmon/hwmon*; do
    for f in "$d"/name "$d"/temp*_input "$d"/temp*_label "$d"/fan*_input "$d"/fan*_label "$d"/fan*_min "$d"/fan*_max "$d"/fan*_boost "$d"/pwm*_auto_channels_temp; do emit "$f"; done
done
for d in /sys/class/nvme/nvme*; do emit "$d/model"; for h in "$d"/hwmon*; do emit "$h/name"; emit "$h/temp1_input"; emit "$h/temp1_label"; done; done
emit /sys/devices/system/cpu/online; emit /sys/devices/cpu_core/cpus; emit /sys/devices/cpu_atom/cpus
for c in /sys/devices/system/cpu/cpu[0-9]*; do
    for f in topology/core_cpus_list topology/thread_siblings_list cpufreq/scaling_cur_freq cpufreq/base_frequency cpufreq/cpuinfo_max_freq cpufreq/scaling_driver; do emit "$c/$f"; done
done
for z in /sys/class/powercap/intel-rapl*; do for f in name energy_uj max_energy_range_uj; do emit "$z/$f"; done; done
for s in /sys/class/power_supply/*; do
    for f in type online present status technology cycle_count voltage_min_design voltage_now power_now current_now energy_full_design energy_full energy_now charge_full_design charge_full capacity scope; do emit "$s/$f"; done
done
for d in /sys/bus/pci/devices/*; do
    # Display controllers and the GPU's audio function (the runtime power state Alien Cockpit checks).
    case "$(cat "$d/class" 2>/dev/null)" in 0x03*|0x0403*) for f in vendor class device power/runtime_status; do emit "$d/$f"; done ;; esac
done
for h in /sys/class/hidraw/hidraw*; do
    if [ -r "$h/device/uevent" ]; then
        printf '== %s\n' "${h#/}/device/uevent"
        grep -E '^(DRIVER|HID_ID|HID_NAME|HID_PHYS)=' "$h/device/uevent"
    fi
    emit_hex "$h/device/report_descriptor"
done
for e in /sys/class/input/event*; do
    emit "$e/device/name"
    for f in ev key rel abs; do emit "$e/device/capabilities/$f"; done
done
for l in /proc/acpi/button/lid/*/state; do emit "$l"; done
for d in /sys/class/drm/card*-eDP-*; do emit "$d/dpms"; done
emit /proc/net/dev
