//! Reads the Claude-account usage figures that csage
//! (https://github.com/MithunSidhaarth/csage) leaves in its on-disk cache, so the
//! optional "Claude usage" widget can show how full each account's limits are.
//!
//! SECURITY BAR — this module is deliberately narrow (CEO, 2026-12-31):
//!   • It READS ONE FILE and nothing else: `%USERPROFILE%\.csage-backup\cache\usage.json`
//!     (`$HOME/...` off Windows). No other file in that folder is ever opened.
//!   • It NEVER runs csage (no subprocess), NEVER switches accounts, NEVER touches the
//!     network, and NEVER reads credentials, tokens or a keychain. It only parses JSON
//!     that is already sitting on disk.
//!   • It NEVER reads, shows or logs `email` or `organizationUuid`. Accounts are
//!     identified by their SLOT NUMBER only ("Account 1"). A friendly per-slot label is
//!     the user's own, stored in Tara's config — it does not come from this file.
//!   • It parses defensively: a bounded read, a required `schemaVersion == 2` (any other
//!     version is treated as empty), every field optional, non-finite numbers rejected,
//!     no `unwrap` on the file's contents. Anything missing or odd yields an empty
//!     Snapshot, which the widget draws as a calm "csage not found" state.
//!
//! Nothing here runs unless the Claude-usage widget is switched on.

use serde_json::Value;
use std::path::PathBuf;

/// Refuse a cache larger than this (the real file is ~4 KB). A pathological or hostile
/// file never gets parsed — we just fall back to the empty state.
const MAX_BYTES: u64 = 1024 * 1024;

/// The only schema this reader understands. csage writes `{"schemaVersion":2,
/// "accounts":{"1":{…}}}`. Any other version is treated as "nothing to show".
const SCHEMA: i64 = 2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit {
    /// percent of the window used (0..100); None when csage has no figure.
    pub pct: Option<f32>,
    /// when the window resets, unix seconds; None when csage has no figure.
    pub resets_at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// the slot number (the cache's account key). The ONLY identifier we keep — never
    /// the email or the organization id.
    pub slot: i32,
    /// the rolling 5-hour window.
    pub five_hour: Option<Limit>,
    /// the rolling 7-day window.
    pub week: Option<Limit>,
    /// why there is nothing to show for this account, when there isn't anything.
    pub problem: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub accounts: Vec<Account>,
}

impl Snapshot {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }
}

/// The cache file, where csage keeps it. Returns None if we can't even name a home dir.
fn cache_path() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::var_os("HOME").filter(|h| !h.is_empty()))?;
    Some(
        PathBuf::from(home)
            .join(".csage-backup")
            .join("cache")
            .join("usage.json"),
    )
}

/// Read + parse the cache. Any problem (missing file, too big, unreadable, wrong schema)
/// is NOT an error to the caller — it is simply an empty Snapshot, drawn as the calm
/// empty state. The only `Result` is so a caller could tell "no file" from "parsed".
pub fn read() -> Snapshot {
    let Some(path) = cache_path() else {
        return Snapshot::default();
    };
    // bounded read: check the size before loading, so a huge file never reaches memory.
    match std::fs::metadata(&path) {
        Ok(m) if m.len() <= MAX_BYTES => {}
        _ => return Snapshot::default(),
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text),
        Err(_) => Snapshot::default(),
    }
}

/// Parse the cache text. Pure (no I/O) so it is fully unit-testable. Defensive
/// throughout: never reads `email`/`organizationUuid`, tolerates missing or
/// wrong-typed fields, and returns an empty Snapshot for anything it doesn't trust.
pub fn parse(text: &str) -> Snapshot {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return Snapshot::default();
    };
    // schema gate: only version 2; anything else is "nothing to show".
    if v.get("schemaVersion").and_then(Value::as_i64) != Some(SCHEMA) {
        return Snapshot::default();
    }
    let Some(accounts) = v.get("accounts").and_then(Value::as_object) else {
        return Snapshot::default();
    };
    let mut out: Vec<Account> = accounts
        .iter()
        .filter_map(|(key, row)| account(key, row))
        .collect();
    out.sort_by_key(|a| a.slot);
    Snapshot { accounts: out }
}

/// One account row. We read ONLY the slot number (the map key) and the `lastGood`
/// usage figures. `email` and `organizationUuid` sit right there in the row and are
/// never touched.
fn account(key: &str, row: &Value) -> Option<Account> {
    // slot number is the map key; must be a positive integer.
    let slot: i32 = key.parse().ok().filter(|n| *n > 0)?;
    // the last good reading csage saw (the live "usage" is not kept in the cache).
    let good = row.get("lastGood");
    let five_hour = good.and_then(|g| limit(g.get("five_hour")));
    let week = good.and_then(|g| limit(g.get("seven_day")));
    let problem = if five_hour.is_some() || week.is_some() {
        String::new()
    } else {
        // Don't echo the raw lastError string (it is csage-internal); a generic,
        // calm line is enough for the widget.
        "No reading yet".to_string()
    };
    Some(Account {
        slot,
        five_hour,
        week,
        problem,
    })
}

/// A `{pct, resets_at}` block, or None if the block is absent or has neither figure.
/// Non-finite / out-of-range numbers are dropped rather than shown.
fn limit(v: Option<&Value>) -> Option<Limit> {
    let v = v?;
    if !v.is_object() {
        return None;
    }
    let pct = v
        .get("pct")
        .and_then(Value::as_f64)
        .filter(|p| p.is_finite())
        .map(|p| p.clamp(0.0, 100.0) as f32);
    let resets_at = v
        .get("resets_at")
        .and_then(Value::as_str)
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.timestamp());
    if pct.is_none() && resets_at.is_none() {
        return None;
    }
    Some(Limit { pct, resets_at })
}

/// How a limit reads in the widget: how full its bar is (0..1), the percent label, and
/// the time-until-reset words. A window whose reset is in the past reads as "reset".
pub fn describe(l: &Limit, now: i64) -> (f32, String, String) {
    match l.resets_at {
        Some(t) if t <= now => (0.0, "0%".into(), "reset".into()),
        t => {
            let left = t.map_or(String::new(), |t| until(t - now));
            match l.pct {
                Some(p) => (
                    (p / 100.0).clamp(0.0, 1.0),
                    format!("{}%", p.round() as i64),
                    left,
                ),
                None => (0.0, "?".into(), left),
            }
        }
    }
}

/// Seconds-until as short words: "45m", "2h 10m", "3d".
fn until(secs: i64) -> String {
    let mins = (secs + 59) / 60;
    if mins >= 48 * 60 {
        format!("{}d", mins / (24 * 60))
    } else if mins >= 60 {
        format!("{}h {:02}m", mins / 60, mins % 60)
    } else {
        format!("{mins}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A v2 cache with PII fields PRESENT, to prove the reader never surfaces them.
    const SAMPLE: &str = r#"{
      "schemaVersion": 2,
      "accounts": {
        "2": {
          "email": "someone@example.com",
          "organizationUuid": "11111111-2222-3333-4444-555555555555",
          "lastError": "rate429",
          "lastGood": {
            "five_hour": {"pct": 42.4},
            "seven_day": {"pct": 71.0, "resets_at": "2026-12-20T07:00:00.123456+00:00"}
          }
        },
        "1": {
          "email": "me@example.com",
          "organizationUuid": "aaaa",
          "lastGood": {
            "five_hour": {"pct": 12.0},
            "seven_day": {"pct": 90.5, "resets_at": "2026-12-20T07:00:00Z"}
          }
        },
        "3": {
          "email": "spare@example.com",
          "organizationUuid": "bbbb",
          "lastError": "relogin",
          "lastGood": null
        }
      }
    }"#;

    #[test]
    fn reads_slots_and_percentages_in_order() {
        let s = parse(SAMPLE);
        assert_eq!(s.accounts.len(), 3);
        // sorted by slot number, not file order
        assert_eq!(s.accounts[0].slot, 1);
        assert_eq!(s.accounts[1].slot, 2);
        assert_eq!(s.accounts[2].slot, 3);
        assert_eq!(s.accounts[0].five_hour.as_ref().unwrap().pct, Some(12.0));
        assert_eq!(s.accounts[1].week.as_ref().unwrap().pct, Some(71.0));
        assert!(s.accounts[1].week.as_ref().unwrap().resets_at.is_some());
    }

    #[test]
    fn never_exposes_email_or_org() {
        // The Account struct has no field that could carry PII; this test documents
        // that the parsed value, debug-printed, contains none of the sample's PII.
        let dump = format!("{:?}", parse(SAMPLE));
        assert!(!dump.contains("example.com"));
        assert!(!dump.contains("@"));
        assert!(!dump.to_lowercase().contains("uuid"));
        assert!(!dump.contains("11111111"));
    }

    #[test]
    fn missing_reading_is_a_problem_not_a_crash() {
        let a = &parse(SAMPLE).accounts[2];
        assert!(a.five_hour.is_none() && a.week.is_none());
        assert_eq!(a.problem, "No reading yet");
        // the raw csage error string is never surfaced
        assert_ne!(a.problem, "relogin");
    }

    #[test]
    fn wrong_schema_is_empty() {
        assert!(parse(r#"{"schemaVersion":1,"accounts":{"1":{}}}"#).is_empty());
        assert!(parse(r#"{"accounts":{"1":{}}}"#).is_empty());
        assert!(parse(r#"{"schemaVersion":"2","accounts":{}}"#).is_empty());
    }

    #[test]
    fn garbage_is_empty_never_panics() {
        assert!(parse("").is_empty());
        assert!(parse("not json").is_empty());
        assert!(parse("[]").is_empty());
        assert!(parse(r#"{"schemaVersion":2,"accounts":[]}"#).is_empty());
        // a slot key that isn't a positive int is skipped
        assert!(parse(r#"{"schemaVersion":2,"accounts":{"x":{"lastGood":{}},"-1":{}}}"#).is_empty());
    }

    #[test]
    fn non_finite_and_out_of_range_pct_is_tamed() {
        // pct over 100 clamps; a wrong-typed pct is dropped
        let s = parse(
            r#"{"schemaVersion":2,"accounts":{"1":{"lastGood":{"five_hour":{"pct":250.0},"seven_day":{"pct":"oops","resets_at":"2026-12-20T07:00:00Z"}}}}}"#,
        );
        let a = &s.accounts[0];
        assert_eq!(a.five_hour.as_ref().unwrap().pct, Some(100.0));
        // seven_day pct was wrong-typed → None, but resets_at still read
        assert_eq!(a.week.as_ref().unwrap().pct, None);
        assert!(a.week.as_ref().unwrap().resets_at.is_some());
    }

    #[test]
    fn limits_in_words() {
        let now = 1_000_000;
        let l = |pct, at| Limit { pct, resets_at: at };
        assert_eq!(describe(&l(Some(50.0), Some(now + 7800)), now), (0.5, "50%".into(), "2h 10m".into()));
        assert_eq!(describe(&l(Some(42.4), None), now).1, "42%");
        assert_eq!(describe(&l(Some(71.0), Some(now + 3 * 86400 + 60)), now).2, "3d");
        assert_eq!(describe(&l(Some(99.0), Some(now - 5)), now), (0.0, "0%".into(), "reset".into()));
        assert_eq!(describe(&l(None, None), now), (0.0, "?".into(), "".into()));
    }
}
