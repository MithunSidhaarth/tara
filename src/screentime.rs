//! How long the user has been at the computer, per day and per app.
//! Tara counts it itself and keeps it in %APPDATA%\Tara\screentime.json. It never leaves the PC.

use chrono::{Duration as Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

const KEEP_DAYS: i64 = 60;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Day {
    /// Seconds at the computer.
    pub total: u64,
    /// App name -> seconds it was the app in front.
    pub apps: HashMap<String, u64>,
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Log {
    /// "2026-12-17" -> that day.
    days: BTreeMap<String, Day>,
}

fn key(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Tara").join("screentime.json")
}

impl Log {
    pub fn load() -> Self {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string(self) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    pub fn add(&mut self, day: NaiveDate, secs: u64, app: Option<&str>) {
        let k = key(day);
        if !self.days.contains_key(&k) {
            let oldest = key(day - Days::days(KEEP_DAYS));
            self.days.retain(|k, _| *k >= oldest);
        }
        let d = self.days.entry(k).or_default();
        d.total += secs;
        if let Some(app) = app {
            *d.apps.entry(app.to_string()).or_insert(0) += secs;
        }
    }

    pub fn total(&self, day: NaiveDate) -> u64 {
        self.days.get(&key(day)).map_or(0, |d| d.total)
    }

    /// The day's apps with at least a minute on them, longest first.
    pub fn top(&self, day: NaiveDate, n: usize) -> Vec<(String, u64)> {
        let Some(d) = self.days.get(&key(day)) else { return Vec::new() };
        let mut v: Vec<(String, u64)> = d.apps.iter().filter(|a| *a.1 >= 60).map(|(k, s)| (k.clone(), *s)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }

    /// The seven days ending with `today`, oldest first.
    pub fn week(&self, today: NaiveDate) -> Vec<(NaiveDate, u64)> {
        (0..7).rev().map(|i| today - Days::days(i)).map(|d| (d, self.total(d))).collect()
    }
}

/// "4h 12m", "3h", "37m"
pub fn pretty(secs: u64) -> String {
    let m = secs / 60;
    match (m / 60, m % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// The line under today's total.
pub fn compared(today: u64, yesterday: u64) -> String {
    if yesterday < 60 {
        return "today so far".into();
    }
    let (t, y) = (today / 60, yesterday / 60);
    match t.cmp(&y) {
        std::cmp::Ordering::Equal => "same as yesterday".into(),
        std::cmp::Ordering::Less => format!("{} less than yesterday", pretty((y - t) * 60)),
        std::cmp::Ordering::Greater => format!("{} more than yesterday", pretty((t - y) * 60)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
    }

    #[test]
    fn counts_the_day_and_each_app() {
        let mut log = Log::default();
        log.add(day(17), 300, Some("Chrome"));
        log.add(day(17), 120, Some("Code"));
        log.add(day(17), 60, None);
        log.add(day(17), 30, Some("Notepad"));
        assert_eq!(log.total(day(17)), 510);
        assert_eq!(log.top(day(17), 3), vec![("Chrome".to_string(), 300), ("Code".to_string(), 120)]);
    }

    #[test]
    fn week_ends_today_and_fills_gaps_with_zero() {
        let mut log = Log::default();
        log.add(day(17), 10, None);
        log.add(day(14), 20, None);
        let week = log.week(day(17));
        assert_eq!(week.len(), 7);
        assert_eq!(week[0], (day(11), 0));
        assert_eq!(week[3], (day(14), 20));
        assert_eq!(week[6], (day(17), 10));
    }

    #[test]
    fn old_days_are_dropped() {
        let mut log = Log::default();
        log.add(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(), 10, None);
        log.add(day(17), 10, None);
        assert_eq!(log.days.len(), 1);
    }

    #[test]
    fn durations_read_naturally() {
        assert_eq!(pretty(0), "0m");
        assert_eq!(pretty(37 * 60 + 59), "37m");
        assert_eq!(pretty(3 * 3600), "3h");
        assert_eq!(pretty(4 * 3600 + 12 * 60), "4h 12m");
    }

    #[test]
    fn compares_with_yesterday() {
        assert_eq!(compared(3600, 0), "today so far");
        assert_eq!(compared(3600, 5400), "30m less than yesterday");
        assert_eq!(compared(7200, 3600), "1h more than yesterday");
        assert_eq!(compared(3630, 3610), "same as yesterday");
    }
}
