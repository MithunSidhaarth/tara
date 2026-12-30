//! Clock widget helpers: a manually-set second time zone (no tz database, no network,
//! so DST never moves it). All pure functions — the actual times come from chrono in
//! main.rs. Offsets are minutes from UTC, 15-minute steps, UTC−12..UTC+14.

/// Parse a typed UTC offset like "+5:30", "-8", "UTC+5:30", "−8:00" into minutes.
/// Rounds to the nearest 15 minutes and rejects anything outside UTC−12..UTC+14.
pub fn parse_offset(input: &str) -> Option<i32> {
    let owned = input.trim().replace('\u{2212}', "-"); // accept the real minus sign too
    let mut s = owned.as_str();
    if let Some(r) = s.strip_prefix("UTC").or_else(|| s.strip_prefix("utc")) {
        s = r;
    }
    s = s.trim();
    let (neg, body) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let body = body.trim();
    if body.is_empty() {
        return None;
    }
    let (h_str, m_str) = match body.split_once(':') {
        Some((h, m)) => (h, m),
        None => (body, "0"),
    };
    let h: i32 = h_str.trim().parse().ok()?;
    let m: i32 = m_str.trim().parse().ok()?;
    if h < 0 || m < 0 || m >= 60 {
        return None;
    }
    let mut total = h * 60 + m;
    if neg {
        total = -total;
    }
    total = ((total as f32 / 15.0).round() as i32) * 15; // snap to 15-min steps
    if !(-720..=840).contains(&total) {
        return None;
    }
    Some(total)
}

/// "UTC+5:30", "UTC−8", "UTC+0" (uses the typographic minus, as the mock does).
pub fn fmt_offset(min: i32) -> String {
    let sign = if min < 0 { '\u{2212}' } else { '+' };
    let a = min.abs();
    let (h, m) = (a / 60, a % 60);
    if m == 0 {
        format!("UTC{sign}{h}")
    } else {
        format!("UTC{sign}{h}:{m:02}")
    }
}

/// The difference between the other zone and here: "+2:30", "−2:30", "±0".
pub fn fmt_diff(min: i32) -> String {
    if min == 0 {
        return "±0".to_string();
    }
    let sign = if min < 0 { '\u{2212}' } else { '+' };
    let a = min.abs();
    format!("{sign}{}:{:02}", a / 60, a % 60)
}

/// The difference in words: "2 h 30 m ahead" / "45 m behind" / "the same time as here".
pub fn diff_words(min: i32) -> String {
    if min == 0 {
        return "the same time as here".to_string();
    }
    let a = min.abs();
    let (h, m) = (a / 60, a % 60);
    let dir = if min < 0 { "behind" } else { "ahead" };
    let mag = match (h, m) {
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    };
    format!("{mag} {dir}")
}

/// No location, so "day" is simply 06:00–18:00 in the other zone.
pub fn is_day(hour: u32) -> bool {
    (6..18).contains(&hour)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_offsets() {
        assert_eq!(parse_offset("+5:30"), Some(330));
        assert_eq!(parse_offset("-8"), Some(-480));
        assert_eq!(parse_offset("\u{2212}8:00"), Some(-480)); // real minus sign
        assert_eq!(parse_offset("UTC+5:30"), Some(330));
        assert_eq!(parse_offset("  utc +14 "), Some(840));
        assert_eq!(parse_offset("+0"), Some(0));
        // snaps to the nearest 15 minutes
        assert_eq!(parse_offset("+5:37"), Some(330));
        assert_eq!(parse_offset("+5:38"), Some(345));
        // out of the UTC−12..+14 range, or malformed
        assert_eq!(parse_offset("+15"), None);
        assert_eq!(parse_offset("-13"), None);
        assert_eq!(parse_offset("+5:99"), None);
        assert_eq!(parse_offset("abc"), None);
        assert_eq!(parse_offset(""), None);
    }

    #[test]
    fn formats_offsets_and_diffs() {
        assert_eq!(fmt_offset(330), "UTC+5:30");
        assert_eq!(fmt_offset(-480), "UTC\u{2212}8");
        assert_eq!(fmt_offset(0), "UTC+0");
        assert_eq!(fmt_offset(825), "UTC+13:45");
        assert_eq!(fmt_diff(150), "+2:30");
        assert_eq!(fmt_diff(-150), "\u{2212}2:30");
        assert_eq!(fmt_diff(120), "+2:00");
        assert_eq!(fmt_diff(0), "±0");
        assert_eq!(diff_words(150), "2 h 30 m ahead");
        assert_eq!(diff_words(120), "2 h ahead");
        assert_eq!(diff_words(-45), "45 m behind");
        assert_eq!(diff_words(0), "the same time as here");
    }

    #[test]
    fn day_night_boundary() {
        assert!(!is_day(5));
        assert!(is_day(6));
        assert!(is_day(17));
        assert!(!is_day(18));
        assert!(!is_day(23));
    }
}
