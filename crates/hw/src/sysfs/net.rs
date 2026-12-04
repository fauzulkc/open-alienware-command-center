//! Network throughput from `/proc/net/dev`: every adapter but the loopback, received plus sent.

use std::path::Path;
use std::time::Instant;

/// Bytes received plus sent by every adapter except loopback, from `/proc/net/dev`'s text.
pub fn total_bytes(text: &str) -> u64 {
    text.lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let name = name.trim();
            if name == "lo" || name.starts_with("loopback") {
                return None;
            }
            let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            // Receive bytes is the 1st field, transmit bytes the 9th.
            Some(f.first()? + f.get(8)?)
        })
        .sum()
}

/// KB/s between two calls.
#[derive(Default)]
pub struct NetRate {
    last: Option<(Instant, u64)>,
}

impl NetRate {
    /// KB/s since the last call (`None` on the first, or when `/proc/net/dev` can't be read).
    pub fn sample(&mut self, root: &Path) -> Option<f64> {
        let bytes = total_bytes(&std::fs::read_to_string(root.join("proc/net/dev")).ok()?);
        let now = Instant::now();
        let out = self.last.map(|(t, b)| (bytes.saturating_sub(b) as f64 / 1024.0 / now.duration_since(t).as_secs_f64().max(1e-3)).round());
        self.last = Some((now, bytes));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Captured from a WSL 2 guest (2026-11-28), interface names kept.
    const PROC_NET_DEV: &str = "Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 2112123   10848    0    0    0     0          0         0  2112123   10848    0    0    0     0       0          0
  eth0: 305854649  352523    0    0    0     0          0       337 187847706  177966    0    0    0     0       0          0
loopback0: 1912191607 2742629    0    0    0     0          0         0 1849912157 1799462    0    0    0     0       0          0
";

    #[test]
    fn loopback_is_left_out() {
        assert_eq!(total_bytes(PROC_NET_DEV), 305_854_649 + 187_847_706);
        assert_eq!(total_bytes(""), 0);
    }
}
