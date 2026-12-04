//! A HID report descriptor, read for what Windows' `HidP_GetCaps` gives the probe: each top-level
//! collection's usage page and usage, and its longest input, output and feature report in bytes, report id
//! byte included (Windows counts it even when the device uses no report ids). On Linux a hidraw node carries the
//! whole interface's descriptor (`/sys/class/hidraw/hidrawN/device/report_descriptor`), several collections
//! in one; Windows splits them into `Col01`, `Col02`... With this, [`crate::classify`] gets the same numbers on
//! both systems.
//!
//! Pure: parses bytes, touches no device. HID 1.11, 6.2.2 (items), 6.2.2.7 (global items: usage page, report
//! size, id, count, push and pop), 6.2.2.8 (local items: usage), 6.2.2.4 (main items: input, output, feature,
//! collection, end collection). Long items are skipped.
#![forbid(unsafe_code)]

/// One top-level collection, as `HIDP_CAPS` describes it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Collection {
    pub usage_page: u16,
    pub usage: u16,
    pub input_len: u16,
    pub output_len: u16,
    pub feature_len: u16,
    /// The report ids its reports use (empty: the device uses none).
    pub report_ids: Vec<u8>,
}

#[derive(Clone, Copy, Default)]
struct Globals {
    usage_page: u32,
    report_size: u32,
    report_count: u32,
    report_id: u8,
}

/// The top-level collections of `desc`. `Err` for a descriptor that ends inside an item.
pub fn parse(desc: &[u8]) -> Result<Vec<Collection>, String> {
    let mut out: Vec<Collection> = Vec::new();
    // Bits per (collection index, report id, kind 0 input / 1 output / 2 feature).
    let mut bits: Vec<(usize, u8, usize, u32)> = Vec::new();
    let mut g = Globals::default();
    let mut stack: Vec<Globals> = Vec::new();
    let mut usages: Vec<u32> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < desc.len() {
        let prefix = desc[i];
        if prefix == 0xFE {
            // Long item: size in the next byte, then a tag byte and the data.
            let size = *desc.get(i + 1).ok_or("a long item is cut short")? as usize;
            i += 3 + size;
            continue;
        }
        let size = match prefix & 0x03 {
            3 => 4,
            n => n as usize,
        };
        let data = desc.get(i + 1..i + 1 + size).ok_or_else(|| format!("the descriptor ends inside the item at byte {i}"))?;
        let value = data.iter().rev().fold(0u32, |v, b| (v << 8) | *b as u32);
        let kind = (prefix >> 2) & 0x03;
        let tag = prefix >> 4;
        match (kind, tag) {
            // Main items.
            (0, 0x8) | (0, 0x9) | (0, 0xB) => {
                if let Some(top) = out.len().checked_sub(1).filter(|_| depth > 0) {
                    let k = match tag {
                        0x8 => 0,
                        0x9 => 1,
                        _ => 2,
                    };
                    let add = g.report_size.saturating_mul(g.report_count);
                    match bits.iter_mut().find(|(c, id, kk, _)| *c == top && *id == g.report_id && *kk == k) {
                        Some(e) => e.3 += add,
                        None => bits.push((top, g.report_id, k, add)),
                    }
                }
                usages.clear();
            }
            (0, 0xA) => {
                if depth == 0 {
                    let u = usages.first().copied().unwrap_or(0);
                    // A 4-byte usage carries its own page in the high half.
                    let (page, usage) = if u > 0xFFFF { (u >> 16, u & 0xFFFF) } else { (g.usage_page, u) };
                    out.push(Collection { usage_page: page as u16, usage: usage as u16, ..Default::default() });
                }
                depth += 1;
                usages.clear();
            }
            (0, 0xC) => {
                depth = depth.saturating_sub(1);
                usages.clear();
            }
            // Global items.
            (1, 0x0) => g.usage_page = value,
            (1, 0x7) => g.report_size = value,
            (1, 0x8) => g.report_id = value as u8,
            (1, 0x9) => g.report_count = value,
            (1, 0xA) => stack.push(g),
            (1, 0xB) => g = stack.pop().unwrap_or_default(),
            // Local items: Usage (a usage minimum counts as one too, for the collection's usage).
            (2, 0x0) | (2, 0x1) => usages.push(if size == 4 { value } else { value & 0xFFFF }),
            _ => {}
        }
        i += 1 + size;
    }
    for (c, id, k, b) in bits {
        let col = &mut out[c];
        let len = (b.div_ceil(8) + 1) as u16;
        let slot = match k {
            0 => &mut col.input_len,
            1 => &mut col.output_len,
            _ => &mut col.feature_len,
        };
        *slot = (*slot).max(len);
        if id != 0 && !col.report_ids.contains(&id) {
            col.report_ids.push(id);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The x17 R2 keyboard's lighting interface as the fixture tree gives it: a consumer-control collection,
    /// then the AlienFX one (FF89:00CC, feature report 0xCC of 63 bytes + id = 64, as Windows reported).
    const KEYBOARD: &[u8] = &[
        0x05, 0x0C, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x02, 0x15, 0x00, 0x26, 0xFF, 0x03, 0x19, 0x00, 0x2A, 0xFF, 0x03, 0x75, 0x10, 0x95, 0x01, 0x81, 0x00, 0xC0, //
        0x06, 0x89, 0xFF, 0x09, 0xCC, 0xA1, 0x01, 0x85, 0xCC, 0x09, 0xCC, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x3F, 0xB1, 0x02, 0xC0,
    ];
    /// The zone controller: FF00:0001, no report ids, 33-byte input and output reports (Windows: 34).
    const ZONES: &[u8] = &[0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x21, 0x09, 0x01, 0x81, 0x02, 0x95, 0x21, 0x09, 0x01, 0x91, 0x02, 0xC0];

    #[test]
    fn collections_and_lengths_as_windows_reports_them() {
        let k = parse(KEYBOARD).unwrap();
        assert_eq!(k.len(), 2);
        assert_eq!(k[0], Collection { usage_page: 0x0C, usage: 0x01, input_len: 3, output_len: 0, feature_len: 0, report_ids: vec![0x02] });
        assert_eq!(k[1], Collection { usage_page: 0xFF89, usage: 0xCC, input_len: 0, output_len: 0, feature_len: 64, report_ids: vec![0xCC] });
        let z = parse(ZONES).unwrap();
        assert_eq!(z, vec![Collection { usage_page: 0xFF00, usage: 0x01, input_len: 34, output_len: 34, feature_len: 0, report_ids: vec![] }]);
    }

    #[test]
    fn nested_collections_push_pop_and_a_cut_descriptor() {
        // A mouse: application collection holding a physical one; push/pop around a report size.
        let mouse = [0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x09, 0x01, 0xA1, 0x00, 0xA4, 0x75, 0x01, 0x95, 0x03, 0x81, 0x02, 0xB4, 0x75, 0x08, 0x95, 0x02, 0x81, 0x06, 0xC0, 0xC0];
        assert_eq!(parse(&mouse).unwrap(), vec![Collection { usage_page: 1, usage: 2, input_len: 1 + 1 + 2, output_len: 0, feature_len: 0, report_ids: vec![] }], "3 bits + 16 bits = 3 bytes, + 1");
        assert!(parse(&[0x06, 0x89]).unwrap_err().contains("ends inside"));
        assert_eq!(parse(&[]).unwrap(), vec![]);
    }
}
