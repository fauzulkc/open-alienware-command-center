# The Linux build environment for Alien Cockpit OSS: Rust, Node and the libraries Tauri links against.
# Ubuntu 24.04: the oldest Ubuntu whose PipeWire headers (1.0) the PipeWire bindings build against (the Wayland
# screen mirror). The AppImage then needs glibc 2.39 or newer (Ubuntu 24.04+, Fedora 40+, Debian 13+).
#
#   docker build -t alien-cockpit-linux packaging/linux
#   docker run --rm -v "$PWD:/src:ro" -v "$PWD/dist-linux:/out" alien-cockpit-linux bash /src/packaging/linux/build.sh
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential curl ca-certificates file pkg-config git xz-utils \
      libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev \
      libdbus-1-dev patchelf desktop-file-utils fuse3 libfuse2t64 squashfs-tools \
      libpipewire-0.3-dev libclang-dev clang \
    && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL https://nodejs.org/dist/v20.18.1/node-v20.18.1-linux-x64.tar.xz | tar -xJ -C /opt \
    && ln -s /opt/node-v20.18.1-linux-x64/bin/* /usr/local/bin/
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && chmod -R a+rwX /opt/rustup /opt/cargo
