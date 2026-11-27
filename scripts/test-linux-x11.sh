#!/bin/bash
# The X11 pointer and screen readers against a real X server (Xvfb), read-only. Run in the Linux build image:
#   docker run --rm -v "$PWD:/src:ro" alien-cockpit-linux bash /src/scripts/test-linux-x11.sh
set -eo pipefail
apt-get update -qq >/dev/null && apt-get install -y -qq --no-install-recommends xvfb x11-xserver-utils xdotool >/dev/null
mkdir -p /xbuild && cd /src && tar --exclude=./target --exclude=./app/node_modules --exclude=./dist-linux --exclude=./.git -cf - . | (cd /xbuild && tar -xf -)
cd /xbuild
export CARGO_TARGET_DIR=/xbuild/target
Xvfb :99 -noreset -screen 0 1920x1080x24 >/dev/null 2>&1 &
sleep 2
export DISPLAY=:99
xsetroot -solid '#ff8000'
xdotool mousemove 100 200 || true; eval "$(xdotool getmouselocation --shell)"; export COCKPIT_X11_POINTER="$X,$Y"; echo "xdotool says the pointer is at $X,$Y"
cargo test -q -p cockpit-core x11 -- --include-ignored 2>&1 | tail -15
