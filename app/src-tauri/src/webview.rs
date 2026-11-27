//! The web view on Linux (WebKitGTK): its DMA-BUF renderer off where it costs or breaks.
//!
//! Measured in the build container under Xvfb (software rendering, demo data, the Cockpit in front,
//! 2026-11-28): with the DMA-BUF renderer the web process took about 2.9 cores and 750 MB; without it about
//! 0.7 of a core and 390 MB (`docs/performance.md`). Turning on reduced motion changed nothing, so the cost is
//! the renderer, not the animations. With the proprietary NVIDIA driver the same renderer is known to show a
//! blank window. So it goes off when there's no GPU render node (software rendering) or when NVIDIA's DRM
//! driver is loaded; with a Mesa GPU (Intel, AMD) WebKit keeps its default. A person who sets
//! `WEBKIT_DISABLE_DMABUF_RENDERER` themself decides.

use std::path::Path;

/// Why the DMA-BUF renderer should be off on the system under `root`, or `None` to keep WebKit's default.
pub fn dmabuf_off_reason(root: &Path) -> Option<&'static str> {
    let render_node = std::fs::read_dir(root.join("dev/dri")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("renderD"));
    if !render_node {
        return Some("no GPU render node: software rendering");
    }
    if root.join("sys/module/nvidia_drm").exists() {
        return Some("the NVIDIA driver");
    }
    None
}

/// Sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` when [`dmabuf_off_reason`] says so and the person hasn't set it.
/// Call before the first window (before any thread starts).
pub fn configure() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some() {
        return;
    }
    if let Some(why) = dmabuf_off_reason(Path::new("/")) {
        eprintln!("web view: DMA-BUF renderer off ({why})");
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiregent_hw::sysfs::tree::Tree;

    #[test]
    fn off_without_a_render_node_or_with_nvidia_else_webkits_default() {
        assert_eq!(dmabuf_off_reason(Tree::new().root()), Some("no GPU render node: software rendering"));
        let t = Tree::from_text("== dev/dri/card1\n== dev/dri/renderD128\n");
        assert_eq!(dmabuf_off_reason(t.root()), None, "a Mesa GPU");
        t.put("sys/module/nvidia_drm/refcnt", "2");
        assert_eq!(dmabuf_off_reason(t.root()), Some("the NVIDIA driver"));
    }
}
