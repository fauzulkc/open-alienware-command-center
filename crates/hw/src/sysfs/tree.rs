//! Fixture trees: a whole sysfs / procfs layout in one text file, written out to a temporary directory for a
//! test. A text file rather than a checked-in directory, because real sysfs names (`intel-rapl:0`,
//! `0003:0D62:CABC.0003`) can't be file names on Windows, where the tests run too.
//!
//! ```text
//! # A comment (only before the first file).
//! == sys/class/hwmon/hwmon3/name
//! alienware_wmi
//! == sys/class/hidraw/hidraw1/device/report_descriptor @hex
//! 06 00 ff 09 cc a1 01
//! ```
//!
//! Each `== path` starts a file; its lines follow, each written with a trailing newline (as sysfs gives
//! them). `@hex` makes it binary: whitespace-separated hex bytes. `scripts/capture-linux-tree.sh` writes this
//! format from a real machine (read-only).
//!
//! On Windows a `:` in a path is written as `_` ([`fs_rel`]); the readers that list such directories
//! (`intel-rapl:0`, `0000:01:00.0`) match them either way, so the same tests run on both systems.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// `rel` as it is written on this system: `:` can't be in a Windows file name, so it becomes `_` there.
pub fn fs_rel(rel: &str) -> String {
    if cfg!(windows) {
        rel.replace(':', "_")
    } else {
        rel.to_string()
    }
}

/// Writes every file of `text` under `dir`.
pub fn materialize(text: &str, dir: &Path) -> std::io::Result<()> {
    let mut current: Option<(String, bool, Vec<&str>)> = None;
    let flush = |f: Option<(String, bool, Vec<&str>)>| -> std::io::Result<()> {
        let Some((path, hex, lines)) = f else { return Ok(()) };
        let p = dir.join(fs_rel(&path));
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        if hex {
            let bytes: Vec<u8> = lines.iter().flat_map(|l| l.split_whitespace()).filter_map(|b| u8::from_str_radix(b, 16).ok()).collect();
            fs::write(p, bytes)
        } else {
            let mut s = String::new();
            for l in &lines {
                s.push_str(l);
                s.push('\n');
            }
            fs::write(p, s)
        }
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("== ") {
            flush(current.take())?;
            let rest = rest.trim();
            let (path, hex) = match rest.strip_suffix("@hex") {
                Some(p) => (p.trim().to_string(), true),
                None => (rest.to_string(), false),
            };
            current = Some((path, hex, Vec::new()));
        } else if let Some((_, _, lines)) = current.as_mut() {
            lines.push(line);
        }
    }
    flush(current)
}

/// A materialized tree in a fresh temporary directory, removed when dropped.
pub struct Tree {
    root: PathBuf,
}

impl Tree {
    pub fn new() -> Tree {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("cockpit-tree-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a temporary directory");
        Tree { root }
    }

    pub fn from_text(text: &str) -> Tree {
        let t = Tree::new();
        materialize(text, &t.root).expect("the fixture tree is written");
        t
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(fs_rel(rel))
    }

    pub fn put(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    pub fn get(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap().trim().to_string()
    }

    /// Every file and its bytes, to show that something refused wrote nothing.
    pub fn contents(&self) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, out: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>) {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if let Ok(b) = fs::read(&p) {
                    out.insert(p, b);
                }
            }
        }
        let mut out = std::collections::BTreeMap::new();
        walk(&self.root, &mut out);
        out
    }

    pub fn remove(&self, rel: &str) {
        let p = self.path(rel);
        if p.is_dir() {
            fs::remove_dir_all(p).unwrap();
        } else {
            fs::remove_file(p).unwrap();
        }
    }
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// The fixture trees in `crates/hw/tests/fixtures/linux/`, compiled in so any crate's tests can use them.
pub mod fixtures {
    /// The x17 R2 on a kernel with the alienware-wmi AWCC driver's hwmon and fan boost (6.15+), the
    /// NVIDIA driver, an NVMe drive, the battery and both lighting devices.
    pub const X17_R2: &str = include_str!("../../tests/fixtures/linux/x17r2.tree");
    /// The same laptop on an older kernel: no alienware-wmi platform profile or hwmon, coretemp only.
    pub const X17_R2_OLD_KERNEL: &str = include_str!("../../tests/fixtures/linux/x17r2-old-kernel.tree");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_hex_files_are_written() {
        let t = Tree::from_text("# comment\n== a/b/name\nalienware_wmi\n== a/empty\n== a/bin @hex\n06 00 ff\n09 cc\n");
        assert_eq!(fs::read_to_string(t.path("a/b/name")).unwrap(), "alienware_wmi\n");
        assert_eq!(fs::read(t.path("a/empty")).unwrap(), b"");
        assert_eq!(fs::read(t.path("a/bin")).unwrap(), vec![0x06, 0x00, 0xff, 0x09, 0xcc]);
        let root = t.root().to_path_buf();
        drop(t);
        assert!(!root.exists(), "removed on drop");
    }
}
