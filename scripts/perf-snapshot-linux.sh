#!/bin/bash
# The Linux counterpart of scripts/perf-snapshot.ps1: RAM (resident set) and CPU (% of one core) of Alien
# Cockpit and its web view processes (WebKitWebProcess, WebKitNetworkProcess) over N seconds, read from /proc.
# Read-only.
#
#   scripts/perf-snapshot-linux.sh 15 "Cockpit in front"
set -euo pipefail
secs=${1:-15}
label=${2:-snapshot}
hz=$(getconf CLK_TCK)
pids() {
    local root
    root=$(pgrep -x alien-cockpit | head -1 || true)
    [ -n "$root" ] || { echo "alien-cockpit isn't running" >&2; exit 1; }
    # The app and every process below it (WebKitGTK starts its web and network processes as children).
    echo "$root"
    pgrep -P "$root" || true
    for c in $(pgrep -P "$root" || true); do pgrep -P "$c" || true; done
}
ticks() { awk '{print $14 + $15}' "/proc/$1/stat" 2>/dev/null || echo 0; }
declare -A t0
list=$(pids | sort -u)
for p in $list; do t0[$p]=$(ticks "$p"); done
sleep "$secs"
printf '%s, %s s\n%-28s %10s %10s\n' "$label" "$secs" "process" "RSS MB" "CPU %"
tot_rss=0; tot_cpu=0
for p in $list; do
    [ -r "/proc/$p/status" ] || continue
    name=$(tr -d '\0' < "/proc/$p/comm")
    rss=$(awk '/^VmRSS:/ {print $2}' "/proc/$p/status")
    rss=$(( ${rss:-0} / 1024 ))
    t1=$(ticks "$p")
    cpu=$(awk -v a="${t0[$p]}" -v b="$t1" -v hz="$hz" -v s="$secs" 'BEGIN { printf "%.1f", (b - a) / hz / s * 100 }')
    printf '%-28s %10s %10s\n' "$name ($p)" "$rss" "$cpu"
    tot_rss=$((tot_rss + rss))
    tot_cpu=$(awk -v a="$tot_cpu" -v b="$cpu" 'BEGIN { printf "%.1f", a + b }')
done
printf '%-28s %10s %10s\n' "total" "$tot_rss" "$tot_cpu"
