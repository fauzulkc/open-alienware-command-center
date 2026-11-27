//! The local clock and time zone off Windows: `localtime_r` (which follows `TZ` and `/etc/localtime`) for the
//! date, time and UTC offset, and the IANA zone name with its place from the tz database's `zone1970.tab`
//! (every zone's principal city, as ISO 6709 coordinates), so day and night finds the sun without a city
//! being chosen, as the Windows zone table does there.

use std::path::Path;

/// The local date and time now, and its offset from UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// Local minus UTC, seconds.
    pub offset_s: i64,
}

/// Now, in the local zone (unix: `localtime_r`).
#[cfg(unix)]
pub fn now() -> Local {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    // SAFETY: `tm` is a plain C struct filled by localtime_r, which reads `t` and the zone; both outlive the call.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    if !ok {
        return utc(t as i64);
    }
    Local { year: tm.tm_year + 1900, month: (tm.tm_mon + 1) as u8, day: tm.tm_mday as u8, hour: tm.tm_hour as u8, minute: tm.tm_min as u8, second: tm.tm_sec as u8, offset_s: tm.tm_gmtoff as i64 }
}

/// UTC from seconds since 1970 (the fallback when the zone can't be read).
pub fn utc(secs: i64) -> Local {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    Local { year: y, month: m, day: d, hour: (rem / 3_600) as u8, minute: (rem / 60 % 60) as u8, second: (rem % 60) as u8, offset_s: 0 }
}

/// Days since 1970-01-01 as (year, month, day) (Howard Hinnant's algorithm).
pub fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y as i32, m, d)
}

/// The IANA zone ("Europe/Berlin"): `TZ` if it names one, else where `/etc/localtime` links to, else
/// `/etc/timezone`.
pub fn iana_zone(root: &Path) -> Option<String> {
    let from_path = |p: &str| p.split_once("zoneinfo/").map(|(_, z)| z.trim_start_matches("posix/").trim_start_matches("right/").to_string());
    if let Ok(tz) = std::env::var("TZ") {
        let tz = tz.trim_start_matches(':');
        if tz.contains('/') && !tz.starts_with('/') {
            return Some(tz.to_string());
        }
        if let Some(z) = from_path(tz) {
            return Some(z);
        }
    }
    if let Some(z) = std::fs::read_link(root.join("etc/localtime")).ok().and_then(|t| from_path(&t.to_string_lossy())) {
        return Some(z);
    }
    std::fs::read_to_string(root.join("etc/timezone")).ok().map(|s| s.trim().to_string()).filter(|s| s.contains('/'))
}

/// An ISO 6709 coordinate pair as `zone1970.tab` writes it (`+5230+01322`, `+404251-0740023`): degrees.
pub fn iso6709(s: &str) -> Option<(f64, f64)> {
    let split = s.get(1..)?.find(['+', '-'])? + 1;
    let (lat, lon) = s.split_at(split);
    let one = |part: &str, deg_digits: usize| -> Option<f64> {
        let sign = match part.as_bytes().first()? {
            b'+' => 1.0,
            b'-' => -1.0,
            _ => return None,
        };
        let digits = &part[1..];
        if !digits.bytes().all(|b| b.is_ascii_digit()) || digits.len() < deg_digits + 2 {
            return None;
        }
        let deg: f64 = digits[..deg_digits].parse().ok()?;
        let min: f64 = digits[deg_digits..deg_digits + 2].parse().ok()?;
        let sec: f64 = digits.get(deg_digits + 2..deg_digits + 4).map_or(Some(0.0), |x| x.parse().ok())?;
        Some(sign * (deg + min / 60.0 + sec / 3_600.0))
    };
    Some((one(lat, 2)?, one(lon, 3)?))
}

/// The zone's principal city and where it is, from `zone1970.tab` (or the older `zone.tab`) text.
pub fn zone_place(tab: &str, zone: &str) -> Option<(String, f64, f64)> {
    tab.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let mut cols = l.split('\t');
        let (_, coords, name) = (cols.next()?, cols.next()?, cols.next()?);
        (name == zone).then_some(())?;
        let (lat, lon) = iso6709(coords)?;
        let city = zone.rsplit('/').next().unwrap_or(zone).replace('_', " ");
        Some((city, (lat * 100.0).round() / 100.0, (lon * 100.0).round() / 100.0))
    })
}

/// [`zone_place`] from the system's tz database under `root`.
pub fn zone_place_at(root: &Path, zone: &str) -> Option<(String, f64, f64)> {
    ["usr/share/zoneinfo/zone1970.tab", "usr/share/zoneinfo/zone.tab"].iter().find_map(|f| zone_place(&std::fs::read_to_string(root.join(f)).ok()?, zone))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_and_places_from_the_tz_database() {
        assert_eq!(iso6709("+5230+01322"), Some((52.5, 13.0 + 22.0 / 60.0)));
        let (lat, lon) = iso6709("+404251-0740023").unwrap();
        assert!((lat - 40.714_166).abs() < 1e-4 && (lon + 74.006_388).abs() < 1e-4);
        assert_eq!(iso6709("nonsense"), None);
        let tab = "# comment\nDE,DK\t+5230+01322\tEurope/Berlin\tmost of Germany\nUS\t+404251-0740023\tAmerica/New_York\tEastern\n";
        assert_eq!(zone_place(tab, "America/New_York"), Some(("New York".into(), 40.71, -74.01)));
        assert_eq!(zone_place(tab, "Mars/Olympus"), None);
        let t = wiregent_hw::sysfs::tree::Tree::from_text(wiregent_hw::sysfs::tree::fixtures::X17_R2);
        assert_eq!(zone_place_at(t.root(), "Australia/Sydney"), Some(("Sydney".into(), -33.87, 151.22)));
    }

    #[test]
    fn utc_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_017), (2000, 3, 1));
        let l = utc(1_795_811_378);
        assert_eq!((l.year, l.month, l.day, l.offset_s), (2026, 11, 27, 0));
    }

    #[cfg(unix)]
    #[test]
    fn the_local_clock_is_whole_quarter_hours_from_utc() {
        let l = now();
        assert!(l.offset_s % 900 == 0 && l.offset_s.abs() <= 14 * 3_600, "{l:?}");
        assert!((1..=12).contains(&l.month) && l.hour < 24);
    }
}
