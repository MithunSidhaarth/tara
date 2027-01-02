//! Sunrise and sunset for the Day arc, worked out on this PC from a bundled list of
//! cities. No location lookup and no network.

use chrono::{DateTime, Duration, Local, NaiveTime, TimeZone, Utc};

/// Name, latitude, longitude (degrees, north and east positive).
pub const CITIES: [(&str, f64, f64); 36] = [
    ("Ahmedabad", 23.02, 72.57),
    ("Bengaluru", 12.97, 77.59),
    ("Bhopal", 23.26, 77.41),
    ("Bhubaneswar", 20.30, 85.82),
    ("Chandigarh", 30.73, 76.78),
    ("Chennai", 13.08, 80.27),
    ("Coimbatore", 11.02, 76.96),
    ("Delhi", 28.61, 77.21),
    ("Goa", 15.49, 73.83),
    ("Guwahati", 26.14, 91.74),
    ("Hyderabad", 17.39, 78.49),
    ("Jaipur", 26.91, 75.79),
    ("Kochi", 9.93, 76.27),
    ("Kolkata", 22.57, 88.36),
    ("Lucknow", 26.85, 80.95),
    ("Mangaluru", 12.91, 74.86),
    ("Mumbai", 19.08, 72.88),
    ("Mysuru", 12.30, 76.64),
    ("Patna", 25.59, 85.14),
    ("Pune", 18.52, 73.86),
    ("Visakhapatnam", 17.69, 83.22),
    ("Berlin", 52.52, 13.41),
    ("Cairo", 30.04, 31.24),
    ("Chicago", 41.88, -87.63),
    ("Dubai", 25.20, 55.27),
    ("Jakarta", -6.21, 106.85),
    ("London", 51.51, -0.13),
    ("Nairobi", -1.29, 36.82),
    ("New York", 40.71, -74.01),
    ("Paris", 48.86, 2.35),
    ("San Francisco", 37.77, -122.42),
    ("Sao Paulo", -23.55, -46.63),
    ("Singapore", 1.35, 103.82),
    ("Sydney", -33.87, 151.21),
    ("Tokyo", 35.68, 139.69),
    ("Toronto", 43.65, -79.38),
];

/// Sunrise and sunset around the solar noon nearest to `noon`. Good to about two minutes.
/// The formula is the "sunrise equation"; angles are in degrees.
pub fn rise_set(noon: DateTime<Utc>, lat: f64, lon: f64) -> (DateTime<Utc>, DateTime<Utc>) {
    const J2000: f64 = 2451545.0;
    const UNIX_EPOCH: f64 = 2440587.5;
    let sin = |d: f64| d.to_radians().sin();
    let cos = |d: f64| d.to_radians().cos();
    let days = noon.timestamp() as f64 / 86400.0 + UNIX_EPOCH - J2000;
    let j = (days + lon / 360.0).round() - lon / 360.0; // mean solar noon
    let m = (357.5291 + 0.98560028 * j).rem_euclid(360.0); // where Earth is on its orbit
    let c = 1.9148 * sin(m) + 0.02 * sin(2.0 * m) + 0.0003 * sin(3.0 * m);
    let long = m + c + 180.0 + 102.9372;
    let transit = j + 0.0053 * sin(m) - 0.0069 * sin(2.0 * long); // true solar noon
    let tilt = (sin(long) * sin(23.4397)).asin().to_degrees();
    // -0.833: the top edge of the sun, and the air bending its light
    let half = (sin(-0.833) - sin(lat) * sin(tilt)) / (cos(lat) * cos(tilt));
    let half = half.clamp(-1.0, 1.0).acos().to_degrees() / 360.0;
    let at = |d: f64| {
        let secs = (d + J2000 - UNIX_EPOCH) * 86400.0;
        Utc.timestamp_opt(secs as i64, 0).single().unwrap_or(noon)
    };
    (at(transit - half), at(transit + half))
}

/// What the card shows at a moment: sunrise, sunset, how much daylight has gone (0 to 1),
/// and the line under the arc.
pub struct Day {
    pub rise: DateTime<Local>,
    pub set: DateTime<Local>,
    pub frac: f32,
    pub up: bool,
    pub left: String,
}

pub fn day(now: DateTime<Local>, lat: f64, lon: f64) -> Day {
    let noon = NaiveTime::from_hms_opt(12, 0, 0)
        .and_then(|t| Local.from_local_datetime(&now.date_naive().and_time(t)).earliest())
        .unwrap_or(now)
        .with_timezone(&Utc);
    let t = now.with_timezone(&Utc);
    let (rise, set) = rise_set(noon, lat, lon);
    let up = t >= rise && t < set;
    let span = (set - rise).num_seconds().max(1) as f32;
    let words = |d: Duration| {
        let m = d.num_minutes().max(0);
        if m < 60 { format!("{m}m") } else { format!("{}h {}m", m / 60, m % 60) }
    };
    let left = if up {
        format!("{} of daylight left", words(set - t))
    } else {
        // a far-away city's sunrise can already be tomorrow's, or still be today's
        let next = [-1, 0, 1, 2].iter().map(|d| rise_set(noon + Duration::days(*d), lat, lon).0).find(|r| *r > t);
        next.map_or(String::new(), |r| format!("sunrise in {}", words(r - t)))
    };
    Day {
        rise: rise.with_timezone(&Local),
        set: set.with_timezone(&Local),
        frac: ((t - rise).num_seconds() as f32 / span).clamp(0.0, 1.0),
        up,
        left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minutes between a UTC time of day and the one expected.
    fn off(t: DateTime<Utc>, h: u32, m: u32) -> i64 {
        (t.time() - NaiveTime::from_hms_opt(h, m, 0).unwrap()).num_minutes().abs()
    }

    #[test]
    fn known_sunrises() {
        // Bengaluru, 2 Jan 2027: about 06:41 and 18:05 in India, which is UTC + 5:30
        let (r, s) = rise_set(Utc.with_ymd_and_hms(2027, 1, 2, 6, 30, 0).unwrap(), 12.97, 77.59);
        assert!(off(r, 1, 11) <= 4 && off(s, 12, 35) <= 4, "{r} {s}");
        // London, 21 June 2027: about 04:43 and 21:21 in summer time, which is UTC + 1
        let (r, s) = rise_set(Utc.with_ymd_and_hms(2027, 6, 21, 12, 0, 0).unwrap(), 51.51, -0.13);
        assert!(off(r, 3, 43) <= 4 && off(s, 20, 21) <= 4, "{r} {s}");
    }

    #[test]
    fn every_city_has_a_day() {
        let noon = Utc.with_ymd_and_hms(2027, 6, 21, 12, 0, 0).unwrap();
        for (name, lat, lon) in CITIES {
            let (r, s) = rise_set(noon, lat, lon);
            let hours = (s - r).num_hours();
            assert!((9..18).contains(&hours), "{name}: {hours}");
            assert!((r + (s - r) / 2 - noon).num_hours().abs() <= 12, "{name}: wrong day");
        }
    }
}
