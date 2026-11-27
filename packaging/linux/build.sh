#!/bin/bash
# Builds the Linux release: runs every test, builds the `cockpit` command line, then the app as a .deb (with
# `cockpit`, the udev rule and the tmpfiles entry) and an AppImage. Run it in the build image (Dockerfile here),
# which copies the source so a Windows checkout's node_modules and target folders are never touched:
#
#   docker build -t alien-cockpit-linux packaging/linux
#   docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist-linux:/out" alien-cockpit-linux bash /src/packaging/linux/build.sh
#
# The bundles land in dist-linux/. Or run it on an Ubuntu 24.04+ machine with the Dockerfile's packages.
set -euo pipefail
src=${SRC:-/src}
work=${WORK:-/build}
out=${OUT:-/out}
if [ "$src" != "$work" ]; then
    mkdir -p "$work"
    (cd "$src" && tar --exclude=./target --exclude=./app/node_modules --exclude=./app/ui/dist --exclude=./dist-linux --exclude=./.git -cf - .) | (cd "$work" && tar -xf -)
fi
cd "$work"
# Files the .deb installs keep plain permissions whatever the checkout's file system gave them.
chmod 644 packaging/linux/*.rules packaging/linux/*.conf
export CARGO_TARGET_DIR="$work/target"
# Release binaries without symbols (the Windows build's size, near enough).
export CARGO_PROFILE_RELEASE_STRIP=symbols
# The window's files first: the app crate's tests compile its context, which includes them.
(cd app && npm ci --no-audit --no-fund && npm test && npm run build)
cargo test --workspace --quiet
# `wayland`: the screen mirror on Wayland desktops (ScreenCast portal + PipeWire).
cargo build --release -p cockpit-cli --features wayland
cd app
# AppImage tooling runs without FUSE inside a container; the binaries are already stripped.
export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
npx tauri build --bundles deb,appimage --features wayland
mkdir -p "$out"
cp -v "$work"/target/release/bundle/deb/*.deb "$work"/target/release/bundle/appimage/*.AppImage "$work"/target/release/cockpit "$out"/
ls -la "$out"
