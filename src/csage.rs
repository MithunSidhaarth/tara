//! Reads Claude Code accounts, limits and token totals from csage
//! (https://github.com/MithunSidhaarth/csage) by running it, and asks it to switch accounts.
//! Nothing here runs unless the csage widget is switched on.

use chrono::{DateTime, Datelike, NaiveDate};
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limit {
    /// percent used; None when csage has no figure
    pub pct: Option<f32>,
    /// unix seconds
    pub resets_at: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub number: i32,
    pub name: String,
    pub plan: String,
    pub active: bool,
    pub five_hour: Option<Limit>,
    pub week: Option<Limit>,
    /// why there are no limits to show, when there aren't any
    pub problem: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub today: u64,
    pub all_time: u64,
    /// (weekday initial, tokens), oldest first, today last
    pub days: Vec<(String, u64)>,
    pub accounts: Vec<Account>,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    NotInstalled,
    Other(String),
}

pub fn parse(text: &str) -> Result<Snapshot, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "csage sent something unreadable".to_string())?;
    if let Some(e) = v.get("error") {
        return Err(e.get("message").and_then(Value::as_str).unwrap_or("csage reported an error").to_string());
    }
    let total = |span: &str| v["total"][span]["total"].as_u64().unwrap_or(0);
    let dates = v["days"].as_array().cloned().unwrap_or_default();
    let daily = v["daily"].as_array().cloned().unwrap_or_default();
    let mut days: Vec<(String, u64)> = dates
        .iter()
        .zip(daily.iter())
        .map(|(d, n)| {
            let initial = d
                .as_str()
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                .map_or("", |d| ["m", "t", "w", "t", "f", "s", "s"][d.weekday().num_days_from_monday() as usize]);
            (initial.to_string(), n.as_u64().unwrap_or(0))
        })
        .collect();
    if days.len() > 7 {
        days.drain(..days.len() - 7);
    }
    let Some(rows) = v["limits"].as_array() else { return Err("this csage is too old for the widget. update it".into()) };
    let accounts = rows.iter().filter_map(account).collect();
    Ok(Snapshot { today: total("today"), all_time: total("all"), days, accounts })
}

fn account(row: &Value) -> Option<Account> {
    let number = i32::try_from(row["number"].as_i64()?).ok()?;
    let text = |key: &str| row[key].as_str().unwrap_or("").to_string();
    let alias = text("alias");
    // Label by the user's alias if they set one, otherwise by slot number. Tara never
    // reads the account email address (privacy — W-1).
    let name = if !alias.is_empty() {
        alias
    } else {
        format!("account {number}")
    };
    // an older reading is still worth showing when there is no fresh one
    let usage = if row["usage"].is_object() { &row["usage"] } else { &row["lastGoodUsage"] };
    let five_hour = limit(&usage["fiveHour"]);
    let week = limit(&usage["sevenDay"]);
    let problem = if five_hour.is_some() || week.is_some() {
        String::new()
    } else {
        match row["usageStatus"].as_str().unwrap_or("") {
            "relogin_required" => "needs a new login",
            "token_expired" => "token expired",
            "api_key" => "api key, no limits",
            "no_credentials" => "no saved login",
            "foreign_credential" => "login belongs to another account",
            _ => "limits unavailable",
        }
        .to_string()
    };
    Some(Account {
        number,
        name,
        plan: row["plan"]["label"].as_str().unwrap_or("").to_string(),
        active: row["active"].as_bool().unwrap_or(false),
        five_hour,
        week,
        problem,
    })
}

fn limit(v: &Value) -> Option<Limit> {
    if !v.is_object() {
        return None;
    }
    Some(Limit {
        pct: v["pct"].as_f64().map(|p| p as f32),
        resets_at: v["resetsAt"].as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|t| t.timestamp()),
    })
}

/// 1234 -> "1.2k", 12_400_000 -> "12.4M", the way csage writes them.
pub fn compact(n: u64) -> String {
    for (suffix, size) in [("B", 1e9), ("M", 1e6), ("k", 1e3)] {
        if n as f64 >= size * 0.9995 {
            let value = n as f64 / size;
            return if value >= 99.95 { format!("{value:.0}{suffix}") } else { format!("{value:.1}{suffix}") };
        }
    }
    n.to_string()
}

/// How a limit reads in the widget: how full its bar is, and the words beside it.
pub fn describe(l: &Limit, now: i64) -> (f32, String, String) {
    match l.resets_at {
        // the figure belongs to a window that has ended
        Some(t) if t <= now => (0.0, "0%".into(), "reset".into()),
        t => {
            let left = t.map_or(String::new(), |t| until(t - now));
            match l.pct {
                Some(p) => (p.clamp(0.0, 100.0) / 100.0, format!("{}%", p.round() as i64), left),
                None => (0.0, "?".into(), left),
            }
        }
    }
}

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

/// csage wherever it usually is: on PATH, or where uv and pipx put it.
fn find() -> Option<PathBuf> {
    let name = if cfg!(windows) { "csage.exe" } else { "csage" };
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    // Tara may have been started before csage was installed, with the PATH from back then
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        dirs.push(PathBuf::from(home).join(".local").join("bin"));
    }
    dirs.into_iter().filter(|d| d.is_absolute()).map(|d| d.join(name)).find(|p| p.is_file())
}

fn run(args: &[&str]) -> Result<String, Failure> {
    let exe = find().ok_or(Failure::NotInstalled)?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up
    }
    let mut child = cmd.spawn().map_err(|e| Failure::Other(format!("couldn't start csage: {e}")))?;
    let mut out = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    // the first run reads all of Claude Code's history, so it is given a while
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Other("csage took too long to answer".into()));
            }
        }
    }
    Ok(reader.join().unwrap_or_default())
}

pub fn read() -> Result<Snapshot, Failure> {
    parse(&run(&["burn", "--json", "--days", "7"])?).map_err(Failure::Other)
}

pub fn switch_to(number: i32) -> Result<(), Failure> {
    let text = run(&["switch", &number.to_string(), "--json"])?;
    let v: Value = serde_json::from_str(&text).map_err(|_| Failure::Other("csage sent something unreadable".into()))?;
    if let Some(e) = v.get("error") {
        return Err(Failure::Other(e["message"].as_str().unwrap_or("csage couldn't switch").to_string()));
    }
    if v["switched"].as_bool() == Some(true) || v["reason"].as_str() == Some("already-active") {
        return Ok(());
    }
    Err(Failure::Other(v["message"].as_str().unwrap_or("csage couldn't switch").to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "schemaVersion": 1,
      "limits": [
        {"number": 1, "email": "kc@example.com", "active": true, "usageStatus": "ok", "alias": "main",
         "plan": {"label": "Max 5x"},
         "usage": {"fiveHour": {"pct": 42.4, "resetsAt": "2026-12-17T09:10:00Z"},
                   "sevenDay": {"pct": 71, "resetsAt": "2026-12-20T07:00:00.123456+00:00"}}},
        {"number": 2, "email": "college@example.com", "active": false, "usageStatus": "unavailable", "usage": null,
         "lastGoodUsage": {"sevenDay": {"pct": null}}},
        {"number": 3, "email": "spare@example.com", "active": false, "usageStatus": "relogin_required", "usage": null}
      ],
      "accounts": {},
      "total": {"today": {"total": 12400000}, "week": {"total": 80000000}, "all": {"total": 1210000000}},
      "days": ["2026-12-10","2026-12-11","2026-12-12","2026-12-13","2026-12-14","2026-12-15","2026-12-16","2026-12-17"],
      "daily": [9, 1, 2, 3, 4, 5, 6, 7]
    }"#;

    #[test]
    fn reads_what_csage_prints() {
        let s = parse(SAMPLE).unwrap();
        assert_eq!(s.today, 12_400_000);
        assert_eq!(s.all_time, 1_210_000_000);
        assert_eq!(s.days.len(), 7);
        assert_eq!(s.days.last().unwrap(), &("t".to_string(), 7));
        assert_eq!(s.accounts.len(), 3);
        let a = &s.accounts[0];
        assert_eq!((a.number, a.name.as_str(), a.plan.as_str(), a.active), (1, "main", "Max 5x", true));
        assert_eq!(a.five_hour.as_ref().unwrap().pct, Some(42.4));
        assert!(a.week.as_ref().unwrap().resets_at.is_some());
    }

    #[test]
    fn falls_back_to_the_last_good_reading() {
        let s = parse(SAMPLE).unwrap();
        let a = &s.accounts[1];
        assert_eq!(a.name, "account 2"); // the fixture has an email, but it is ignored now
        assert!(a.five_hour.is_none());
        assert_eq!(a.week, Some(Limit { pct: None, resets_at: None }));
        assert_eq!(a.problem, "");
    }

    #[test]
    fn says_why_there_are_no_limits() {
        assert_eq!(parse(SAMPLE).unwrap().accounts[2].problem, "needs a new login");
    }

    #[test]
    fn no_accounts_is_not_an_error() {
        let s = parse(r#"{"schemaVersion":1,"limits":[],"total":{},"days":[],"daily":[]}"#).unwrap();
        assert!(s.accounts.is_empty());
    }

    #[test]
    fn errors_come_through() {
        assert_eq!(parse(r#"{"schemaVersion":1,"error":{"message":"burn.db is locked"}}"#).unwrap_err(), "burn.db is locked");
        assert!(parse("").is_err());
    }

    #[test]
    fn compact_numbers() {
        assert_eq!(compact(0), "0");
        assert_eq!(compact(940), "940");
        assert_eq!(compact(1_234), "1.2k");
        assert_eq!(compact(12_400_000), "12.4M");
        assert_eq!(compact(345_000_000), "345M");
        assert_eq!(compact(1_210_000_000), "1.2B");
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
