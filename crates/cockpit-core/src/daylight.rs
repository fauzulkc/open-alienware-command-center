//! Day and night: the keyboard brighter in daylight and dimmer after dark, following the real sun where you
//! are (`lighting.daylight`).
//!
//! - Where: the time zone names a city ([`CITIES`]: each Windows zone's own or main city, found by the
//!   Windows id or, on Linux, the IANA zone; zones not in the list by the tz database's `zone1970.tab`), so
//!   nothing is looked up online and no location permission is needed. The region setting isn't used: it is
//!   often where the laptop was bought, not where it is. A city can be chosen (the list adds the world's big
//!   cities and the far north and south), or a latitude and longitude typed in.
//! - When: the sun's height over the horizon, from the date and that place (NOAA's solar equations, good to a
//!   minute or so), so the season and the latitude are in it: long summer evenings far north, short winter days,
//!   twelve-hour days near the equator, the polar night.
//! - How bright: the night level while the sun is more than 6° below the horizon (after civil dusk), the day
//!   level once it is 6° above, and an eased blend through dawn and dusk, so the change is gradual.
//!
//! [`pct_at`] is the level the keyboard should show; the app looks every 30 s and passes it to the power rules
//! (`lightctl::PowerEvent::Daylight`), which send a brightness report when it moved.

use serde::{Deserialize, Serialize};

/// Below this sun height, degrees: night (civil dusk to civil dawn).
pub const NIGHT_ELEV: f64 = -6.0;
/// From this sun height, degrees: full day.
pub const DAY_ELEV: f64 = 6.0;
/// The sun's upper edge on the horizon, refraction included: sunrise and sunset.
pub const HORIZON: f64 = -0.833;

/// `lighting.daylight` in settings.json.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DaylightSettings {
    pub on: bool,
    /// Brightness in daylight, %.
    pub day: u32,
    /// Brightness at night, %: 0 turns the keyboard off after dusk.
    pub night: u32,
    /// "auto" (from the time zone), a city from [`CITIES`], or "custom" ([`Self::lat`], [`Self::lon`]).
    pub place: String,
    /// Degrees, north positive (custom place).
    pub lat: f64,
    /// Degrees, east positive (custom place).
    pub lon: f64,
}

impl Default for DaylightSettings {
    fn default() -> Self {
        DaylightSettings { on: false, day: 100, night: 25, place: "auto".into(), lat: 0.0, lon: 0.0 }
    }
}

impl DaylightSettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.day > 100 || self.night > 100 {
            return Err("day and night brightness are 0–100 %".into());
        }
        if !(self.lat.is_finite() && (-90.0..=90.0).contains(&self.lat)) {
            return Err(format!("latitude {} is out of range: -90 to 90", self.lat));
        }
        if !(self.lon.is_finite() && (-180.0..=180.0).contains(&self.lon)) {
            return Err(format!("longitude {} is out of range: -180 to 180", self.lon));
        }
        if self.place != "auto" && self.place != "custom" && city(&self.place).is_none() {
            return Err(format!("'{}' isn't a place: use auto, custom or a city from the list", self.place));
        }
        Ok(())
    }
}

/// A city, its time zone on Windows and in the tz database (Linux), and where it is (degrees).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct City {
    /// Windows' time zone id ("W. Europe Standard Time").
    pub zone: &'static str,
    /// The IANA zone ("Europe/Berlin"): what Linux's clock names.
    pub iana: &'static str,
    pub name: &'static str,
    pub lat: f64,
    pub lon: f64,
}

const fn c(zone: &'static str, iana: &'static str, name: &'static str, lat: f64, lon: f64) -> City {
    City { zone, iana, name, lat, lon }
}

/// The places day and night knows, the same list on Windows and Linux. First, every Windows time zone with a
/// place (the `UTC±n` zones and the old Mid-Atlantic have none) and its city: the one its name gives, or the
/// biggest in it; for India its middle, Nagpur, as the zone spans the country. Then more cities to choose from.
pub const CITIES: &[City] = &[
    // Each Windows zone's own city first: `city_of_zone` takes the first one listed for a zone.
    c("Aleutian Standard Time", "America/Adak", "Adak", 51.88, -176.66),
    c("Hawaiian Standard Time", "Pacific/Honolulu", "Honolulu", 21.31, -157.86),
    c("Marquesas Standard Time", "Pacific/Marquesas", "Taiohae", -8.91, -140.10),
    c("Alaskan Standard Time", "America/Anchorage", "Anchorage", 61.22, -149.90),
    c("British Columbia Standard Time", "America/Vancouver", "Vancouver", 49.28, -123.12),
    c("Pacific Standard Time (Mexico)", "America/Tijuana", "Tijuana", 32.51, -117.04),
    c("Pacific Standard Time", "America/Los_Angeles", "Los Angeles", 34.05, -118.24),
    c("Alberta Standard Time", "America/Edmonton", "Calgary", 51.05, -114.07),
    c("US Mountain Standard Time", "America/Phoenix", "Phoenix", 33.45, -112.07),
    c("Mountain Standard Time (Mexico)", "America/Mazatlan", "Mazatlán", 23.25, -106.41),
    c("Mountain Standard Time", "America/Denver", "Denver", 39.74, -104.99),
    c("Yukon Standard Time", "America/Whitehorse", "Whitehorse", 60.72, -135.06),
    c("Manitoba Standard Time", "America/Winnipeg", "Winnipeg", 49.90, -97.14),
    c("Central America Standard Time", "America/Guatemala", "Guatemala City", 14.63, -90.51),
    c("Central Standard Time", "America/Chicago", "Chicago", 41.88, -87.63),
    c("Easter Island Standard Time", "Pacific/Easter", "Hanga Roa", -27.15, -109.43),
    c("Central Standard Time (Mexico)", "America/Mexico_City", "Mexico City", 19.43, -99.13),
    c("Canada Central Standard Time", "America/Regina", "Regina", 50.45, -104.61),
    c("SA Pacific Standard Time", "America/Bogota", "Bogotá", 4.71, -74.07),
    c("Eastern Standard Time (Mexico)", "America/Cancun", "Chetumal", 18.50, -88.30),
    c("Eastern Standard Time", "America/New_York", "New York", 40.71, -74.01),
    c("Haiti Standard Time", "America/Port-au-Prince", "Port-au-Prince", 18.54, -72.34),
    c("Cuba Standard Time", "America/Havana", "Havana", 23.11, -82.37),
    c("US Eastern Standard Time", "America/Indiana/Indianapolis", "Indianapolis", 39.77, -86.16),
    c("Turks And Caicos Standard Time", "America/Grand_Turk", "Cockburn Town", 21.46, -71.14),
    c("Atlantic Standard Time", "America/Halifax", "Halifax", 44.65, -63.58),
    c("Venezuela Standard Time", "America/Caracas", "Caracas", 10.48, -66.90),
    c("Central Brazilian Standard Time", "America/Cuiaba", "Cuiabá", -15.60, -56.10),
    c("SA Western Standard Time", "America/Manaus", "Manaus", -3.12, -60.02),
    c("Pacific SA Standard Time", "America/Santiago", "Santiago", -33.45, -70.67),
    c("Newfoundland Standard Time", "America/St_Johns", "St. John's", 47.56, -52.71),
    c("Tocantins Standard Time", "America/Araguaina", "Araguaína", -7.19, -48.21),
    c("Paraguay Standard Time", "America/Asuncion", "Asunción", -25.26, -57.58),
    c("E. South America Standard Time", "America/Sao_Paulo", "Brasília", -15.79, -47.88),
    c("SA Eastern Standard Time", "America/Fortaleza", "Fortaleza", -3.73, -38.52),
    c("Argentina Standard Time", "America/Argentina/Buenos_Aires", "Buenos Aires", -34.60, -58.38),
    c("Montevideo Standard Time", "America/Montevideo", "Montevideo", -34.90, -56.16),
    c("Magallanes Standard Time", "America/Punta_Arenas", "Punta Arenas", -53.16, -70.91),
    c("Saint Pierre Standard Time", "America/Miquelon", "Saint-Pierre", 46.78, -56.18),
    c("Bahia Standard Time", "America/Bahia", "Salvador", -12.97, -38.50),
    c("Greenland Standard Time", "America/Nuuk", "Nuuk", 64.18, -51.69),
    c("Azores Standard Time", "Atlantic/Azores", "Ponta Delgada", 37.74, -25.67),
    c("Cape Verde Standard Time", "Atlantic/Cape_Verde", "Praia", 14.93, -23.51),
    c("Morocco Standard Time", "Africa/Casablanca", "Casablanca", 33.57, -7.59),
    c("GMT Standard Time", "Europe/London", "London", 51.51, -0.13),
    c("Greenwich Standard Time", "Africa/Monrovia", "Monrovia", 6.30, -10.80),
    c("Sao Tome Standard Time", "Africa/Sao_Tome", "São Tomé", 0.34, 6.73),
    c("W. Europe Standard Time", "Europe/Berlin", "Berlin", 52.52, 13.40),
    c("Central Europe Standard Time", "Europe/Budapest", "Budapest", 47.50, 19.04),
    c("Romance Standard Time", "Europe/Paris", "Paris", 48.86, 2.35),
    c("Central European Standard Time", "Europe/Warsaw", "Warsaw", 52.23, 21.01),
    c("W. Central Africa Standard Time", "Africa/Lagos", "Lagos", 6.52, 3.38),
    c("GTB Standard Time", "Europe/Athens", "Athens", 37.98, 23.73),
    c("Middle East Standard Time", "Asia/Beirut", "Beirut", 33.89, 35.50),
    c("Egypt Standard Time", "Africa/Cairo", "Cairo", 30.04, 31.24),
    c("E. Europe Standard Time", "Europe/Chisinau", "Chișinău", 47.01, 28.86),
    c("West Bank Standard Time", "Asia/Hebron", "Hebron", 31.53, 35.10),
    c("South Africa Standard Time", "Africa/Johannesburg", "Pretoria", -25.75, 28.19),
    c("FLE Standard Time", "Europe/Kyiv", "Kyiv", 50.45, 30.52),
    c("Israel Standard Time", "Asia/Jerusalem", "Jerusalem", 31.77, 35.21),
    c("South Sudan Standard Time", "Africa/Juba", "Juba", 4.85, 31.58),
    c("Kaliningrad Standard Time", "Europe/Kaliningrad", "Kaliningrad", 54.71, 20.51),
    c("Sudan Standard Time", "Africa/Khartoum", "Khartoum", 15.50, 32.56),
    c("Libya Standard Time", "Africa/Tripoli", "Tripoli", 32.89, 13.19),
    c("Namibia Standard Time", "Africa/Windhoek", "Windhoek", -22.56, 17.08),
    c("Jordan Standard Time", "Asia/Amman", "Amman", 31.95, 35.93),
    c("Arabic Standard Time", "Asia/Baghdad", "Baghdad", 33.31, 44.36),
    c("Syria Standard Time", "Asia/Damascus", "Damascus", 33.51, 36.28),
    c("Turkey Standard Time", "Europe/Istanbul", "Istanbul", 41.01, 28.98),
    c("Arab Standard Time", "Asia/Riyadh", "Riyadh", 24.71, 46.68),
    c("Belarus Standard Time", "Europe/Minsk", "Minsk", 53.90, 27.56),
    c("Russian Standard Time", "Europe/Moscow", "Moscow", 55.76, 37.62),
    c("E. Africa Standard Time", "Africa/Nairobi", "Nairobi", -1.29, 36.82),
    c("Volgograd Standard Time", "Europe/Volgograd", "Volgograd", 48.71, 44.51),
    c("Iran Standard Time", "Asia/Tehran", "Tehran", 35.69, 51.39),
    c("Arabian Standard Time", "Asia/Dubai", "Dubai", 25.20, 55.27),
    c("Astrakhan Standard Time", "Europe/Astrakhan", "Astrakhan", 46.35, 48.04),
    c("Azerbaijan Standard Time", "Asia/Baku", "Baku", 40.41, 49.87),
    c("Russia Time Zone 3", "Europe/Samara", "Samara", 53.20, 50.15),
    c("Mauritius Standard Time", "Indian/Mauritius", "Port Louis", -20.16, 57.50),
    c("Saratov Standard Time", "Europe/Saratov", "Saratov", 51.53, 46.03),
    c("Georgian Standard Time", "Asia/Tbilisi", "Tbilisi", 41.72, 44.79),
    c("Caucasus Standard Time", "Asia/Yerevan", "Yerevan", 40.18, 44.51),
    c("Afghanistan Standard Time", "Asia/Kabul", "Kabul", 34.56, 69.21),
    c("West Asia Standard Time", "Asia/Tashkent", "Tashkent", 41.30, 69.24),
    c("Qyzylorda Standard Time", "Asia/Almaty", "Astana", 51.17, 71.45),
    c("Ekaterinburg Standard Time", "Asia/Yekaterinburg", "Yekaterinburg", 56.84, 60.61),
    c("Pakistan Standard Time", "Asia/Karachi", "Karachi", 24.86, 67.01),
    c("India Standard Time", "Asia/Kolkata", "Nagpur (central India)", 21.15, 79.09),
    c("Sri Lanka Standard Time", "Asia/Colombo", "Colombo", 6.93, 79.86),
    c("Nepal Standard Time", "Asia/Kathmandu", "Kathmandu", 27.72, 85.32),
    c("Central Asia Standard Time", "Asia/Bishkek", "Bishkek", 42.87, 74.59),
    c("Bangladesh Standard Time", "Asia/Dhaka", "Dhaka", 23.81, 90.41),
    c("Omsk Standard Time", "Asia/Omsk", "Omsk", 54.99, 73.37),
    c("Myanmar Standard Time", "Asia/Yangon", "Yangon", 16.87, 96.20),
    c("SE Asia Standard Time", "Asia/Bangkok", "Bangkok", 13.76, 100.50),
    c("Altai Standard Time", "Asia/Barnaul", "Barnaul", 53.35, 83.78),
    c("W. Mongolia Standard Time", "Asia/Hovd", "Khovd", 48.01, 91.64),
    c("North Asia Standard Time", "Asia/Krasnoyarsk", "Krasnoyarsk", 56.01, 92.89),
    c("N. Central Asia Standard Time", "Asia/Novosibirsk", "Novosibirsk", 55.03, 82.92),
    c("Tomsk Standard Time", "Asia/Tomsk", "Tomsk", 56.48, 84.95),
    c("China Standard Time", "Asia/Shanghai", "Beijing", 39.90, 116.41),
    c("North Asia East Standard Time", "Asia/Irkutsk", "Irkutsk", 52.29, 104.28),
    c("Singapore Standard Time", "Asia/Singapore", "Singapore", 1.35, 103.82),
    c("W. Australia Standard Time", "Australia/Perth", "Perth", -31.95, 115.86),
    c("Taipei Standard Time", "Asia/Taipei", "Taipei", 25.03, 121.57),
    c("Ulaanbaatar Standard Time", "Asia/Ulaanbaatar", "Ulaanbaatar", 47.89, 106.91),
    c("Aus Central W. Standard Time", "Australia/Eucla", "Eucla", -31.68, 128.88),
    c("Transbaikal Standard Time", "Asia/Chita", "Chita", 52.03, 113.50),
    c("Tokyo Standard Time", "Asia/Tokyo", "Tokyo", 35.68, 139.69),
    c("North Korea Standard Time", "Asia/Pyongyang", "Pyongyang", 39.04, 125.76),
    c("Korea Standard Time", "Asia/Seoul", "Seoul", 37.57, 126.98),
    c("Yakutsk Standard Time", "Asia/Yakutsk", "Yakutsk", 62.03, 129.73),
    c("Cen. Australia Standard Time", "Australia/Adelaide", "Adelaide", -34.93, 138.60),
    c("AUS Central Standard Time", "Australia/Darwin", "Darwin", -12.46, 130.84),
    c("E. Australia Standard Time", "Australia/Brisbane", "Brisbane", -27.47, 153.03),
    c("AUS Eastern Standard Time", "Australia/Sydney", "Sydney", -33.87, 151.21),
    c("West Pacific Standard Time", "Pacific/Port_Moresby", "Port Moresby", -9.44, 147.18),
    c("Tasmania Standard Time", "Australia/Hobart", "Hobart", -42.88, 147.33),
    c("Vladivostok Standard Time", "Asia/Vladivostok", "Vladivostok", 43.12, 131.89),
    c("Lord Howe Standard Time", "Australia/Lord_Howe", "Lord Howe Island", -31.55, 159.08),
    c("Bougainville Standard Time", "Pacific/Bougainville", "Arawa", -6.23, 155.57),
    c("Russia Time Zone 10", "Asia/Srednekolymsk", "Chokurdakh", 70.62, 147.90),
    c("Magadan Standard Time", "Asia/Magadan", "Magadan", 59.56, 150.80),
    c("Norfolk Standard Time", "Pacific/Norfolk", "Kingston (Norfolk Island)", -29.06, 167.96),
    c("Sakhalin Standard Time", "Asia/Sakhalin", "Yuzhno-Sakhalinsk", 46.96, 142.73),
    c("Central Pacific Standard Time", "Pacific/Guadalcanal", "Honiara", -9.43, 159.95),
    c("Russia Time Zone 11", "Asia/Kamchatka", "Petropavlovsk-Kamchatsky", 53.04, 158.65),
    c("New Zealand Standard Time", "Pacific/Auckland", "Auckland", -36.85, 174.76),
    c("Fiji Standard Time", "Pacific/Fiji", "Suva", -18.14, 178.44),
    c("Kamchatka Standard Time", "Asia/Kamchatka", "Petropavlovsk-Kamchatsky (old zone)", 53.04, 158.65),
    c("Chatham Islands Standard Time", "Pacific/Chatham", "Waitangi (Chatham Islands)", -43.95, -176.56),
    c("Tonga Standard Time", "Pacific/Tongatapu", "Nuku'alofa", -21.14, -175.20),
    c("Samoa Standard Time", "Pacific/Apia", "Apia", -13.83, -171.76),
    c("Line Islands Standard Time", "Pacific/Kiritimati", "Kiritimati", 1.87, -157.43),
    // More cities to choose from: every continent, both hemispheres, and the far north and south where
    // the sun doesn't set in summer or rise in winter.
    c("GMT Standard Time", "Europe/Dublin", "Dublin", 53.35, -6.26),
    c("GMT Standard Time", "Europe/Lisbon", "Lisbon", 38.72, -9.14),
    c("Greenwich Standard Time", "Atlantic/Reykjavik", "Reykjavík", 64.15, -21.94),
    c("Greenwich Standard Time", "Africa/Accra", "Accra", 5.60, -0.19),
    c("Greenwich Standard Time", "Africa/Dakar", "Dakar", 14.72, -17.47),
    c("Romance Standard Time", "Europe/Madrid", "Madrid", 40.42, -3.70),
    c("Romance Standard Time", "Europe/Brussels", "Brussels", 50.85, 4.35),
    c("W. Europe Standard Time", "Europe/Amsterdam", "Amsterdam", 52.37, 4.90),
    c("W. Europe Standard Time", "Europe/Rome", "Rome", 41.90, 12.50),
    c("W. Europe Standard Time", "Europe/Zurich", "Zurich", 47.37, 8.54),
    c("W. Europe Standard Time", "Europe/Vienna", "Vienna", 48.21, 16.37),
    c("W. Europe Standard Time", "Europe/Stockholm", "Stockholm", 59.33, 18.07),
    c("W. Europe Standard Time", "Europe/Oslo", "Oslo", 59.91, 10.75),
    c("W. Europe Standard Time", "Europe/Oslo", "Tromsø", 69.65, 18.96),
    c("W. Europe Standard Time", "Arctic/Longyearbyen", "Longyearbyen", 78.22, 15.65),
    c("Romance Standard Time", "Europe/Copenhagen", "Copenhagen", 55.68, 12.57),
    c("Central Europe Standard Time", "Europe/Prague", "Prague", 50.08, 14.44),
    c("FLE Standard Time", "Europe/Helsinki", "Helsinki", 60.17, 24.94),
    c("FLE Standard Time", "Europe/Tallinn", "Tallinn", 59.44, 24.75),
    c("Russian Standard Time", "Europe/Moscow", "Saint Petersburg", 59.93, 30.36),
    c("Russian Standard Time", "Europe/Moscow", "Murmansk", 68.97, 33.08),
    c("W. Central Africa Standard Time", "Africa/Kinshasa", "Kinshasa", -4.44, 15.27),
    c("W. Central Africa Standard Time", "Africa/Algiers", "Algiers", 36.75, 3.06),
    c("E. Africa Standard Time", "Africa/Addis_Ababa", "Addis Ababa", 9.03, 38.74),
    c("E. Africa Standard Time", "Africa/Dar_es_Salaam", "Dar es Salaam", -6.79, 39.21),
    c("South Africa Standard Time", "Africa/Johannesburg", "Johannesburg", -26.20, 28.05),
    c("South Africa Standard Time", "Africa/Johannesburg", "Cape Town", -33.92, 18.42),
    c("South Africa Standard Time", "Africa/Maputo", "Maputo", -25.97, 32.57),
    c("Arab Standard Time", "Asia/Qatar", "Doha", 25.29, 51.53),
    c("India Standard Time", "Asia/Kolkata", "Mumbai", 19.08, 72.88),
    c("India Standard Time", "Asia/Kolkata", "Delhi", 28.61, 77.21),
    c("India Standard Time", "Asia/Kolkata", "Bengaluru", 12.97, 77.59),
    c("India Standard Time", "Asia/Kolkata", "Kolkata", 22.57, 88.36),
    c("SE Asia Standard Time", "Asia/Jakarta", "Jakarta", -6.21, 106.85),
    c("SE Asia Standard Time", "Asia/Ho_Chi_Minh", "Ho Chi Minh City", 10.82, 106.63),
    c("Singapore Standard Time", "Asia/Kuala_Lumpur", "Kuala Lumpur", 3.14, 101.69),
    c("Singapore Standard Time", "Asia/Manila", "Manila", 14.60, 120.98),
    c("China Standard Time", "Asia/Shanghai", "Shanghai", 31.23, 121.47),
    c("China Standard Time", "Asia/Hong_Kong", "Hong Kong", 22.32, 114.17),
    c("Tokyo Standard Time", "Asia/Tokyo", "Osaka", 34.69, 135.50),
    c("North Asia Standard Time", "Asia/Krasnoyarsk", "Norilsk", 69.35, 88.20),
    c("AUS Eastern Standard Time", "Australia/Melbourne", "Melbourne", -37.81, 144.96),
    c("AUS Eastern Standard Time", "Australia/Sydney", "Canberra", -35.28, 149.13),
    c("New Zealand Standard Time", "Pacific/Auckland", "Wellington", -41.29, 174.78),
    c("New Zealand Standard Time", "Pacific/Auckland", "Christchurch", -43.53, 172.64),
    c("New Zealand Standard Time", "Antarctica/McMurdo", "McMurdo Station", -77.85, 166.67),
    c("Eastern Standard Time", "America/Toronto", "Toronto", 43.65, -79.38),
    c("Eastern Standard Time", "America/Toronto", "Montreal", 45.50, -73.57),
    c("Eastern Standard Time", "America/New_York", "Washington", 38.91, -77.04),
    c("Eastern Standard Time", "America/Iqaluit", "Iqaluit", 63.75, -68.52),
    c("Central Standard Time", "America/Chicago", "Houston", 29.76, -95.37),
    c("Pacific Standard Time", "America/Los_Angeles", "San Francisco", 37.77, -122.42),
    c("Pacific Standard Time", "America/Los_Angeles", "Seattle", 47.61, -122.33),
    c("Alaskan Standard Time", "America/Anchorage", "Utqiaġvik", 71.29, -156.79),
    c("SA Pacific Standard Time", "America/Lima", "Lima", -12.05, -77.04),
    c("SA Pacific Standard Time", "America/Guayaquil", "Quito", -0.18, -78.47),
    c("E. South America Standard Time", "America/Sao_Paulo", "São Paulo", -23.55, -46.63),
    c("E. South America Standard Time", "America/Sao_Paulo", "Rio de Janeiro", -22.91, -43.17),
    c("Argentina Standard Time", "America/Argentina/Ushuaia", "Ushuaia", -54.80, -68.30),
    c("Pacific SA Standard Time", "America/Santiago", "Valparaíso", -33.05, -71.62),
];

/// A city by its name in [`CITIES`].
pub fn city(name: &str) -> Option<&'static City> {
    CITIES.iter().find(|c| c.name == name)
}

/// The city for a Windows time zone id: the zone's own, the first listed for it.
pub fn city_of_zone(zone: &str) -> Option<&'static City> {
    CITIES.iter().find(|c| c.zone == zone)
}

/// The city for an IANA zone (Linux's clock): the first listed with it.
pub fn city_of_iana(zone: &str) -> Option<&'static City> {
    CITIES.iter().find(|c| c.iana == zone)
}

/// Where the sun is reckoned for.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// "zone" (the time zone's city), "city" (chosen), "custom" (typed in), "estimate" (no city for the zone:
    /// the longitude from the clock's offset, the equator for latitude).
    pub from: &'static str,
    /// Windows' time zone id, when it was read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// The place for these settings: chosen or typed in, else the time zone's city (`zone`), else an estimate from
/// the clock's offset (`offset_s`, local minus UTC).
pub fn place_for(d: &DaylightSettings, zone: Option<&str>, offset_s: i64) -> Place {
    let zone_s = zone.map(str::to_string);
    if d.place == "custom" {
        return Place { name: format!("{:.2}°, {:.2}°", d.lat, d.lon), lat: d.lat, lon: d.lon, from: "custom", zone: zone_s };
    }
    if let Some(c) = city(&d.place) {
        return Place { name: c.name.into(), lat: c.lat, lon: c.lon, from: "city", zone: zone_s };
    }
    if let Some(c) = zone.and_then(|z| city_of_zone(z).or_else(|| city_of_iana(z))) {
        return Place { name: c.name.into(), lat: c.lat, lon: c.lon, from: "zone", zone: zone_s };
    }
    let lon = ((offset_s as f64 / 3_600.0) * 15.0).clamp(-180.0, 180.0);
    Place { name: format!("UTC{:+}", offset_s as f64 / 3_600.0), lat: 0.0, lon, from: "estimate", zone: zone_s }
}

/// The place for these settings on this machine. Off Windows an IANA zone has no entry in the Windows zone
/// table, so its city comes from the tz database (`zone1970.tab`) instead of an estimate.
pub fn place(d: &DaylightSettings) -> Place {
    place_in(d, zone_id().as_deref(), local_offset_s(), std::path::Path::new("/"))
}

/// [`place_for`], then for an IANA zone the tz database's city under `root`.
pub fn place_in(d: &DaylightSettings, zone: Option<&str>, offset_s: i64, root: &std::path::Path) -> Place {
    let p = place_for(d, zone, offset_s);
    if p.from != "estimate" {
        return p;
    }
    match zone.filter(|z| z.contains('/')).and_then(|z| crate::localtime::zone_place_at(root, z)) {
        Some((name, lat, lon)) => Place { name, lat, lon, from: "zone", zone: zone.map(str::to_string) },
        None => p,
    }
}

// ---------------------------------------------------------------------------------------------------------
// The sun (NOAA's solar position equations).

/// The sun's height above the horizon at `unix_ms`, degrees (no refraction).
pub fn elevation(unix_ms: i64, lat: f64, lon: f64) -> f64 {
    let jd = unix_ms as f64 / 86_400_000.0 + 2_440_587.5;
    let t = (jd - 2_451_545.0) / 36_525.0;
    let l0 = (280.466_46 + t * (36_000.769_83 + t * 0.000_303_2)).rem_euclid(360.0);
    let m = 357.529_11 + t * (35_999.050_29 - 0.000_153_7 * t);
    let e = 0.016_708_634 - t * (0.000_042_037 + 0.000_000_126_7 * t);
    let mr = m.to_radians();
    let c = mr.sin() * (1.914_602 - t * (0.004_817 + 0.000_014 * t)) + (2.0 * mr).sin() * (0.019_993 - 0.000_101 * t) + (3.0 * mr).sin() * 0.000_289;
    let omega = (125.04 - 1_934.136 * t).to_radians();
    let lambda = (l0 + c - 0.005_69 - 0.004_78 * omega.sin()).to_radians();
    let eps0 = 23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.000_59 - t * 0.001_813))) / 60.0) / 60.0;
    let eps = (eps0 + 0.002_56 * omega.cos()).to_radians();
    let decl = (eps.sin() * lambda.sin()).asin();
    let y = (eps / 2.0).tan().powi(2);
    let l0r = l0.to_radians();
    let eot = 4.0 * (y * (2.0 * l0r).sin() - 2.0 * e * mr.sin() + 4.0 * e * y * mr.sin() * (2.0 * l0r).cos() - 0.5 * y * y * (4.0 * l0r).sin() - 1.25 * e * e * (2.0 * mr).sin()).to_degrees();
    let utc_min = (unix_ms.rem_euclid(86_400_000)) as f64 / 60_000.0;
    let solar_min = (utc_min + eot + 4.0 * lon).rem_euclid(1_440.0);
    let ha = (solar_min / 4.0 - 180.0).to_radians();
    let latr = lat.to_radians();
    let cos_z = (latr.sin() * decl.sin() + latr.cos() * decl.cos() * ha.cos()).clamp(-1.0, 1.0);
    90.0 - cos_z.acos().to_degrees()
}

/// How much of the day level shows at sun height `elev`: 0 at night, 1 in daylight, eased in between.
pub fn share(elev: f64) -> f64 {
    let x = ((elev - NIGHT_ELEV) / (DAY_ELEV - NIGHT_ELEV)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The brightness for sun height `elev`, %.
pub fn pct_for(d: &DaylightSettings, elev: f64) -> u32 {
    let (n, day) = (d.night.min(100) as f64, d.day.min(100) as f64);
    (n + (day - n) * share(elev)).round() as u32
}

/// The brightness the keyboard should show at `unix_ms` at `place`, %.
pub fn pct_at(d: &DaylightSettings, p: &Place, unix_ms: i64) -> u32 {
    pct_for(d, elevation(unix_ms, p.lat, p.lon))
}

/// The level now when day and night is on, for the power rules (`PowerState::daylight`).
pub fn now_pct(d: &DaylightSettings) -> Option<u32> {
    d.on.then(|| pct_at(d, &place(d), now_ms()))
}

// ---------------------------------------------------------------------------------------------------------
// Today, for the Lighting page.

/// Today at the place: the sun's times (ms since the epoch; `None` when it doesn't happen, as in the polar
/// night) and the brightness through the day.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub place: Place,
    pub now: i64,
    pub now_pct: u32,
    /// The sun's height now, degrees.
    pub elevation: f64,
    /// "day", "night", "dawn" or "dusk".
    pub phase: &'static str,
    /// Local midnight that starts today, and the clock's offset from UTC, s.
    pub day_start: i64,
    pub offset_s: i64,
    pub dawn: Option<i64>,
    pub sunrise: Option<i64>,
    pub noon: i64,
    pub sunset: Option<i64>,
    pub dusk: Option<i64>,
    /// The sun's highest today, degrees.
    pub noon_elevation: f64,
    /// Sunrise to sunset, minutes (0 in the polar night, 1440 under the midnight sun).
    pub day_min: u32,
    /// Every 15 minutes from local midnight: [ms, brightness %, the sun's height in degrees].
    pub curve: Vec<(i64, u32, f64)>,
}

/// When the sun passes `level` going up (`rising`) or down during the 24 h after `start`, to the second.
fn crossing(start: i64, lat: f64, lon: f64, level: f64, rising: bool) -> Option<i64> {
    let step = 60_000;
    let mut prev = elevation(start, lat, lon);
    for i in 1..=1_440 {
        let t = start + i * step;
        let e = elevation(t, lat, lon);
        let hit = if rising { prev < level && e >= level } else { prev >= level && e < level };
        if hit {
            let k = (level - prev) / (e - prev);
            return Some(t - step + (k * step as f64).round() as i64);
        }
        prev = e;
    }
    None
}

pub fn today_at(d: &DaylightSettings, place: Place, now: i64, offset_s: i64) -> Today {
    let off = offset_s * 1_000;
    let local = now + off;
    let day_start = local - local.rem_euclid(86_400_000) - off;
    let (lat, lon) = (place.lat, place.lon);
    let elev = elevation(now, lat, lon);
    let (noon, noon_elevation) = (0..=1_440).map(|m| day_start + m * 60_000).map(|t| (t, elevation(t, lat, lon))).fold((day_start, f64::MIN), |a, b| if b.1 > a.1 { b } else { a });
    let sunrise = crossing(day_start, lat, lon, HORIZON, true);
    let sunset = crossing(day_start, lat, lon, HORIZON, false);
    let day_min = match (sunrise, sunset) {
        (Some(r), Some(s)) if s > r => ((s - r) / 60_000) as u32,
        (Some(r), Some(s)) => 1_440 - ((r - s) / 60_000) as u32,
        _ if noon_elevation > HORIZON => 1_440,
        _ => 0,
    };
    let phase = if elev >= DAY_ELEV {
        "day"
    } else if elev <= NIGHT_ELEV {
        "night"
    } else if elevation(now + 300_000, lat, lon) > elev {
        "dawn"
    } else {
        "dusk"
    };
    Today {
        now,
        now_pct: pct_for(d, elev),
        elevation: elev,
        phase,
        day_start,
        offset_s,
        dawn: crossing(day_start, lat, lon, NIGHT_ELEV, true),
        sunrise,
        noon,
        sunset,
        dusk: crossing(day_start, lat, lon, NIGHT_ELEV, false),
        noon_elevation,
        day_min,
        curve: (0..=96)
            .map(|i| day_start + i * 900_000)
            .map(|t| {
                let e = elevation(t, lat, lon);
                (t, pct_for(d, e), (e * 10.0).round() / 10.0)
            })
            .collect(),
        place,
    }
}

/// Today on this machine.
pub fn today(d: &DaylightSettings) -> Today {
    today_at(d, place(d), now_ms(), local_offset_s())
}

// ---------------------------------------------------------------------------------------------------------
// The clock.

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Days from 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The local clock's offset from UTC now, seconds (local minus UTC), rounded to the quarter hour.
pub fn local_offset_s() -> i64 {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::SYSTEMTIME;
        use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
        let secs = |t: SYSTEMTIME| days_from_civil(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 86_400 + t.wHour as i64 * 3_600 + t.wMinute as i64 * 60 + t.wSecond as i64;
        let (local, utc) = unsafe { (GetLocalTime(), GetSystemTime()) };
        let raw = secs(local) - secs(utc);
        (raw as f64 / 900.0).round() as i64 * 900
    }
    #[cfg(unix)]
    {
        let _ = days_from_civil;
        (crate::localtime::now().offset_s as f64 / 900.0).round() as i64 * 900
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = days_from_civil;
        0
    }
}

/// The time zone: Windows' id ("W. Europe Standard Time"), the key the zone table uses; elsewhere the IANA name
/// ("Europe/Berlin"), placed through the tz database ([`place`]).
pub fn zone_id() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Time::{GetDynamicTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION};
        let mut tz = DYNAMIC_TIME_ZONE_INFORMATION::default();
        unsafe { GetDynamicTimeZoneInformation(&mut tz) };
        let n = tz.TimeZoneKeyName.iter().position(|&c| c == 0).unwrap_or(tz.TimeZoneKeyName.len());
        let s = String::from_utf16_lossy(&tz.TimeZoneKeyName[..n]);
        (!s.is_empty()).then_some(s)
    }
    #[cfg(not(windows))]
    {
        crate::localtime::iana_zone(std::path::Path::new("/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ms since the epoch for a UTC date and time.
    fn utc(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> i64 {
        (days_from_civil(y, mo, d) * 86_400 + h * 3_600 + mi * 60) * 1_000
    }

    fn at(name: &str) -> Place {
        let c = city(name).unwrap();
        Place { name: c.name.into(), lat: c.lat, lon: c.lon, from: "city", zone: None }
    }

    /// "hh:mm" local for a time, with the offset in hours.
    fn hm(t: Option<i64>, off_h: f64) -> String {
        let t = t.expect("happens today");
        let m = ((t as f64 / 60_000.0 + off_h * 60.0).round() as i64).rem_euclid(1_440);
        format!("{:02}:{:02}", m / 60, m % 60)
    }

    fn close(t: Option<i64>, off_h: f64, want: &str) {
        let got = hm(t, off_h);
        let mins = |s: &str| s[..2].parse::<i64>().unwrap() * 60 + s[3..].parse::<i64>().unwrap();
        assert!((mins(&got) - mins(want)).abs() <= 3, "got {got}, published {want}");
    }

    #[test]
    fn sun_times_match_published_tables() {
        let d = DaylightSettings::default();
        // London, midsummer and midwinter 2024 (BST +1 / GMT): sunrise 04:43 / 08:04, sunset 21:21 / 15:54.
        let june = today_at(&d, at("London"), utc(2024, 6, 21, 12, 0), 3_600);
        close(june.sunrise, 1.0, "04:43");
        close(june.sunset, 1.0, "21:21");
        let dec = today_at(&d, at("London"), utc(2024, 12, 21, 12, 0), 0);
        close(dec.sunrise, 0.0, "08:04");
        close(dec.sunset, 0.0, "15:54");
        assert!(june.day_min > dec.day_min + 480, "the season shows: {} vs {} min", june.day_min, dec.day_min);
        // Singapore, 26 November 2026 (+8), timeanddate.com: civil dawn 06:27, sunrise 06:50, sunset 18:53,
        // civil dusk 19:15.
        let sg = today_at(&d, at("Singapore"), utc(2026, 11, 26, 4, 0), 8 * 3_600);
        close(sg.sunrise, 8.0, "06:50");
        close(sg.sunset, 8.0, "18:53");
        close(sg.dawn, 8.0, "06:27");
        close(sg.dusk, 8.0, "19:15");
        // Civil dawn and dusk sit about 23 minutes outside sunrise and sunset in the tropics.
        let gap = (sg.sunrise.unwrap() - sg.dawn.unwrap()) / 60_000;
        assert!((18..=28).contains(&gap), "dawn to sunrise: {gap} min");
        assert!(sg.noon > sg.sunrise.unwrap() && sg.noon < sg.sunset.unwrap());
    }

    #[test]
    fn the_polar_night_and_the_midnight_sun() {
        let d = DaylightSettings::default();
        let tromso = Place { name: "Tromsø".into(), lat: 69.65, lon: 18.96, from: "custom", zone: None };
        let winter = today_at(&d, tromso.clone(), utc(2024, 12, 21, 11, 0), 3_600);
        assert_eq!((winter.sunrise, winter.sunset, winter.day_min), (None, None, 0), "polar night: no sunrise");
        assert!(winter.dawn.is_some(), "but a civil twilight at noon");
        let summer = today_at(&d, tromso, utc(2024, 6, 21, 11, 0), 7_200);
        assert_eq!((summer.sunrise, summer.sunset, summer.day_min), (None, None, 1_440), "midnight sun");
        // At midnight the sun dips to about 3° over the horizon there: not quite full day, never night.
        assert!(summer.curve.iter().all(|(_, p, _)| *p >= 85), "bright all day: {:?}", summer.curve.iter().map(|c| c.1).min());
    }

    #[test]
    fn brightness_eases_from_night_to_day() {
        let d = DaylightSettings { on: true, day: 100, night: 20, ..Default::default() };
        assert_eq!((pct_for(&d, -20.0), pct_for(&d, -6.0), pct_for(&d, 0.0), pct_for(&d, 6.0), pct_for(&d, 60.0)), (20, 20, 60, 100, 100));
        let mut last = 0;
        for i in -80..=80 {
            let p = pct_for(&d, i as f64 / 10.0);
            assert!(p >= last, "never goes back down on the way up");
            last = p;
        }
        // Through a real dawn the level climbs over about the hour around sunrise (the tropics' quick
        // twilight; longer further from the equator), never in a jump.
        let sg = today_at(&d, at("Singapore"), utc(2026, 11, 26, 4, 0), 8 * 3_600);
        let steps: Vec<i64> = sg.curve.windows(2).map(|w| (w[1].1 as i64 - w[0].1 as i64).abs()).collect();
        assert!(steps.iter().all(|s| *s <= 35), "15-minute steps stay small: {steps:?}");
        assert!(steps.iter().filter(|s| **s > 0).count() >= 8, "dawn and dusk each take an hour or so");
        let london = today_at(&d, at("London"), utc(2024, 12, 21, 12, 0), 0);
        let slow = london.curve.windows(2).filter(|w| w[0].1 != w[1].1).count();
        assert!(slow > steps.iter().filter(|s| **s > 0).count(), "a winter dawn in London is slower than one in Singapore");
        assert_eq!(sg.curve.len(), 97);
        assert_eq!((sg.curve[0].1, sg.curve[48].1), (20, 100), "night at midnight, day at noon");
        // Night above day is allowed (an inverted schedule).
        let inv = DaylightSettings { day: 10, night: 90, ..d };
        assert_eq!((pct_for(&inv, -30.0), pct_for(&inv, 30.0)), (90, 10));
    }

    #[test]
    fn the_place_comes_from_the_time_zone_unless_chosen() {
        let d = DaylightSettings::default();
        let p = place_for(&d, Some("GMT Standard Time"), 0);
        assert_eq!((p.name.as_str(), p.from), ("London", "zone"));
        let p = place_for(&d, Some("Europe/London"), 0);
        assert_eq!((p.name.as_str(), p.from), ("London", "zone"), "Linux's IANA zone finds the same city");
        assert_eq!(place_for(&d, Some("Asia/Kolkata"), 19_800).name, "Nagpur (central India)", "a zone's own city before the others in it");
        let chosen = place_for(&DaylightSettings { place: "Gotham".into(), ..d.clone() }, Some("Eastern Standard Time"), 0);
        assert_eq!(chosen.from, "zone", "an unknown name falls back to the zone (validation refuses it on save)");
        let chosen = place_for(&DaylightSettings { place: "Tokyo".into(), ..d.clone() }, Some("GMT Standard Time"), 0);
        assert_eq!((chosen.name.as_str(), chosen.from), ("Tokyo", "city"));
        let custom = place_for(&DaylightSettings { place: "custom".into(), lat: 43.65, lon: -79.38, ..d.clone() }, None, 0);
        assert_eq!((custom.lat, custom.lon, custom.from), (43.65, -79.38, "custom"));
        let est = place_for(&d, Some("UTC-11"), -11 * 3_600);
        assert_eq!((est.lon, est.from), (-165.0, "estimate"));
    }

    #[test]
    fn the_zone_table_is_sound() {
        let mut names: Vec<&str> = CITIES.iter().map(|c| c.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), CITIES.len(), "city names are unique (they are the setting's value)");
        for c in CITIES {
            assert!(c.lat.is_finite() && c.lon.is_finite() && c.lat.abs() <= 90.0 && c.lon.abs() <= 180.0, "{}: {}, {}", c.name, c.lat, c.lon);
            assert!(!c.name.is_empty() && c.name != "auto" && c.name != "custom");
            assert_eq!(city(c.name).map(|x| x.name), Some(c.name), "{} is found by its name (the setting)", c.name);
            DaylightSettings { place: c.name.into(), ..Default::default() }.validate().unwrap();
            // Its zone resolves on both systems: Windows by the zone id, Linux by the IANA name, each to a city
            // in that same zone.
            assert!(c.zone.contains(" Time"), "{}: '{}' isn't a Windows zone id", c.name, c.zone);
            assert!(city_of_zone(c.zone).is_some_and(|x| x.zone == c.zone), "{}", c.name);
            assert!(c.iana.contains('/') && !c.iana.contains(' '), "{}: '{}' isn't an IANA zone", c.name, c.iana);
            assert!(city_of_iana(c.iana).is_some_and(|x| x.iana == c.iana), "{}", c.name);
            assert_eq!(place_for(&DaylightSettings::default(), Some(c.iana), 0).from, "zone", "{}", c.iana);
        }
        // The zone's own city is the first listed for it: added cities never take over a zone.
        let mut zones: Vec<&str> = CITIES.iter().map(|c| c.zone).collect();
        zones.sort_unstable();
        zones.dedup();
        assert!(zones.len() >= 135, "every Windows zone with a place: {}", zones.len());
        assert_eq!(city_of_zone("GMT Standard Time").unwrap().name, "London", "not Dublin or Lisbon");
        assert_eq!(city_of_zone("W. Europe Standard Time").unwrap().name, "Berlin", "not the cities added after it");
        assert_eq!(city_of_iana("Europe/Oslo").unwrap().name, "Oslo", "not Tromsø");
        // Every continent, both hemispheres, the far north and south.
        let any = |f: &dyn Fn(&City) -> bool| CITIES.iter().any(f);
        for prefix in ["Europe/", "Africa/", "Asia/", "America/", "Australia/", "Pacific/", "Atlantic/", "Antarctica/", "Arctic/"] {
            assert!(any(&|c| c.iana.starts_with(prefix)), "no city in {prefix}");
        }
        assert!(any(&|c| c.lat > 70.0) && any(&|c| c.lat < -70.0), "high latitudes both ways");
        // Every zone this Windows knows (when the test runs on Windows) has a city or is a UTC offset.
        if let Some(z) = zone_id().filter(|_| cfg!(windows)) {
            assert!(city_of_zone(&z).is_some() || z.starts_with("UTC") || z == "Dateline Standard Time" || z == "Mid-Atlantic Standard Time", "no city for {z}");
        }
    }

    /// The list against the system's own zones: on Windows every zone `tzutil /l` lists has a city (or is a UTC
    /// offset) and every city's Windows id is one of them; on Linux every city's IANA zone is in the tz
    /// database. Skipped where the system has neither.
    #[test]
    fn every_zone_resolves_on_this_system() {
        #[cfg(windows)]
        {
            let out = std::process::Command::new("tzutil").arg("/l").output().expect("tzutil runs");
            let text = String::from_utf8_lossy(&out.stdout);
            let ids: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('(')).collect();
            assert!(ids.len() > 100, "tzutil listed {} zones", ids.len());
            for id in &ids {
                assert!(city_of_zone(id).is_some() || id.starts_with("UTC") || *id == "Dateline Standard Time" || *id == "Mid-Atlantic Standard Time", "no city for Windows' {id}");
            }
            // Kept for older Windows installs that still report it (newer ones list Russia Time Zone 11).
            const RETIRED: &[&str] = &["Kamchatka Standard Time"];
            for c in CITIES.iter().filter(|c| !RETIRED.contains(&c.zone)) {
                assert!(ids.contains(&c.zone), "{}: Windows doesn't know '{}'", c.name, c.zone);
            }
        }
        #[cfg(not(windows))]
        {
            let db = std::path::Path::new("/usr/share/zoneinfo");
            if !db.join("zone1970.tab").exists() {
                eprintln!("no tz database here; skipped");
                return;
            }
            for c in CITIES {
                assert!(db.join(c.iana).is_file(), "{}: the tz database has no {}", c.name, c.iana);
            }
        }
    }

    #[test]
    fn every_city_survives_both_solstices() {
        let d = DaylightSettings { on: true, day: 100, night: 20, ..Default::default() };
        for c in CITIES {
            let p = Place { name: c.name.into(), lat: c.lat, lon: c.lon, from: "city", zone: None };
            for t in [utc(2026, 6, 21, 12, 0), utc(2026, 12, 21, 12, 0)] {
                let off = ((c.lon / 15.0).round() as i64) * 3_600;
                let day = today_at(&d, p.clone(), t, off);
                assert_eq!(day.curve.len(), 97, "{}", c.name);
                assert!(day.curve.iter().all(|(_, pct, el)| (20..=100).contains(pct) && el.is_finite() && el.abs() <= 90.0), "{}", c.name);
                assert!((0..=1_440).contains(&day.day_min), "{}: {}", c.name, day.day_min);
                assert_eq!(day.sunrise.is_some(), day.sunset.is_some(), "{}: a sunrise without a sunset", c.name);
                if let (Some(r), Some(s)) = (day.sunrise, day.sunset) {
                    assert!(r < day.noon && day.noon < s, "{}", c.name);
                }
            }
        }
    }

    #[test]
    fn polar_day_and_night_in_the_far_north_and_south() {
        let d = DaylightSettings { on: true, day: 100, night: 20, ..Default::default() };
        let at_city = |n: &str| at(n);
        // Longyearbyen (78° N): in December the sun stays more than 6° under the horizon all day: night only.
        let winter = today_at(&d, at_city("Longyearbyen"), utc(2026, 12, 21, 11, 0), 3_600);
        assert_eq!((winter.sunrise, winter.sunset, winter.dawn, winter.day_min), (None, None, None, 0));
        assert!(winter.curve.iter().all(|(_, p, _)| *p == 20), "night level all day");
        let summer = today_at(&d, at_city("Longyearbyen"), utc(2026, 6, 21, 11, 0), 7_200);
        assert_eq!((summer.sunrise, summer.sunset, summer.day_min), (None, None, 1_440));
        assert!(summer.curve.iter().all(|(_, p, _)| *p == 100), "day level all day");
        // McMurdo (78° S): the same, the other way round.
        let south_summer = today_at(&d, at_city("McMurdo Station"), utc(2026, 12, 21, 0, 0), 13 * 3_600);
        assert_eq!(south_summer.day_min, 1_440, "midnight sun in December");
        let south_winter = today_at(&d, at_city("McMurdo Station"), utc(2026, 6, 21, 0, 0), 12 * 3_600);
        assert_eq!((south_winter.day_min, south_winter.sunrise), (0, None), "polar night in June");
        // Reykjavík (64° N) has a sunrise every day, short in winter and long in summer.
        let dec = today_at(&d, at_city("Reykjavík"), utc(2026, 12, 21, 13, 0), 0);
        let jun = today_at(&d, at_city("Reykjavík"), utc(2026, 6, 21, 13, 0), 0);
        assert!(dec.sunrise.is_some() && dec.day_min < 300 && jun.day_min > 1_200, "{} / {} min", dec.day_min, jun.day_min);
    }

    #[test]
    fn settings_are_checked() {
        let ok = DaylightSettings::default();
        ok.validate().unwrap();
        let bad = |f: &dyn Fn(&mut DaylightSettings)| {
            let mut d = DaylightSettings::default();
            f(&mut d);
            d.validate().is_err()
        };
        assert!(bad(&|d| d.day = 101));
        assert!(bad(&|d| d.night = 150));
        assert!(bad(&|d| d.lat = 91.0));
        assert!(bad(&|d| d.lon = f64::NAN));
        assert!(bad(&|d| d.place = "Atlantis".into()));
        assert!(!bad(&|d| d.place = "London".into()));
        assert!(!bad(&|d| d.place = "Reykjavík".into()), "an added city");
        assert!(!bad(&|d| d.night = 0), "0 turns the keyboard off at night");
        let old: crate::lightctl::LightingSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.daylight, DaylightSettings::default(), "older settings files: off");
    }

    #[test]
    fn an_iana_zone_finds_its_city_in_the_list_or_the_tz_database() {
        let t = wiregent_hw::sysfs::tree::Tree::from_text(wiregent_hw::sysfs::tree::fixtures::X17_R2);
        let d = DaylightSettings::default();
        let p = place_in(&d, Some("Europe/Berlin"), 3_600, t.root());
        assert_eq!((p.name.as_str(), p.lat, p.lon, p.from), ("Berlin", 52.52, 13.40, "zone"), "a listed zone: the list's city");
        assert_eq!(p.zone.as_deref(), Some("Europe/Berlin"));
        let p = place_in(&d, Some("Pacific/Pitcairn"), -8 * 3_600, t.root());
        assert_eq!((p.name.as_str(), p.lat, p.lon, p.from), ("Pitcairn", -25.07, -130.08, "zone"), "an unlisted zone: the tz database's");
        assert_eq!(place_in(&d, Some("Mars/Olympus"), 3_600, t.root()).from, "estimate", "not in the database: the offset's estimate");
        assert_eq!(place_in(&d, Some("W. Europe Standard Time"), 3_600, t.root()).name, "Berlin", "a Windows id still uses the zone table");
    }

    #[test]
    fn the_clock_offset_is_whole_quarter_hours() {
        let o = local_offset_s();
        assert_eq!(o % 900, 0);
        assert!(o.abs() <= 14 * 3_600);
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    }
}
