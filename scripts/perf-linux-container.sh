#!/bin/bash
# Installs the built .deb in the Linux build image and measures the app under Xvfb with demo data, in the two
# states a container can show: the window open (in front: there is no other window) and tray only
# (--autostart). Software rendering (no GPU in the container), so the web view's CPU is higher than on the
# laptop's GPU. Read-only on the host: everything happens inside the container.
#
#   docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist-linux:/out:ro" alien-cockpit-linux bash /src/scripts/perf-linux-container.sh
set -eo pipefail
apt-get update -qq >/dev/null
apt-get install -y -qq --no-install-recommends xvfb dbus-x11 procps /out/*.deb >/dev/null 2>&1
Xvfb :99 -noreset -screen 0 1920x1080x24 >/dev/null 2>&1 &
sleep 2
export DISPLAY=:99 XDG_CONFIG_HOME=/tmp/cfg XDG_STATE_HOME=/tmp/state NO_AT_BRIDGE=1
mkdir -p /tmp/cfg/alien-cockpit
echo '{"demo": true}' > /tmp/cfg/alien-cockpit/settings.json
run() { # label, args...
    local label=$1
    shift
    dbus-run-session -- bash -c "alien-cockpit $* >/tmp/app.log 2>&1 & sleep 25; bash /src/scripts/perf-snapshot-linux.sh 15 '$label'; pkill -x alien-cockpit || true; sleep 2"
}
run "Window open, Cockpit in front (Xvfb, software rendering, demo data)"
run "Tray only (--autostart, demo data)" --autostart
echo "app log (last lines):"
tail -5 /tmp/app.log
du -h /usr/bin/alien-cockpit /usr/bin/cockpit
