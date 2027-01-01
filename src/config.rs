//! Settings that persist between runs, stored as JSON in
//! %APPDATA%\Tara\config.json (or ~/.config/tara/config.json elsewhere).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// The widget kinds, indexed the same way the UI dispatches them (0..8).
pub const WIDGET_KINDS: [&str; 9] = [
    "most_used",
    "now_playing",
    "day_arc",
    "focus",
    "countdown",
    "month",
    "clock",
    "system",
    "claude_usage",
];

/// kind index (0..8) -> stored name. Out-of-range falls back to "most_used".
pub fn widget_kind_name(i: i32) -> String {
    WIDGET_KINDS
        .get(i.max(0) as usize)
        .copied()
        .unwrap_or("most_used")
        .to_string()
}

/// stored name -> kind index (0..8). Unknown falls back to 0.
pub fn widget_kind_index(name: &str) -> i32 {
    WIDGET_KINDS.iter().position(|k| *k == name).unwrap_or(0) as i32
}

/// One widget shown in the host region. `size`: 0 small, 1 medium, 2 large.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WidgetSlot {
    pub kind: String,
    pub size: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// 0 Library, 1 Shelves, 2 Monolith, 3 Ribbon
    pub layout: i32,
    /// 0 Glass, 1 Frost tint, 2 Mono
    pub icon_style: i32,
    /// 0 Fluid, 1 Calm, 2 Off
    pub motion: i32,
    /// Play the welcome animation when Tara starts.
    pub welcome: bool,
    /// "desktop": lives on the desktop under your windows.
    /// "overlay": hidden until the hotkey is pressed.
    pub mode: String,
    /// App name -> category the user moved it to.
    pub overrides: HashMap<String, String>,
    /// App names the user hid.
    pub hidden: Vec<String>,
    /// App name -> (launch count, last launch unix seconds) for "Next up" and ranking.
    pub usage: HashMap<String, (u32, u64)>,
    /// Apps the user starred, in the order they were added.
    pub favorites: Vec<String>,
    /// Only show apps you actually use (plus favorites); the rest stay in search
    /// and in "Everything else".
    pub focus: bool,
    /// "sky" (day/night sky that follows the clock), "wallpaper" (your desktop
    /// picture, frosted) or "live" (see-through: whatever runs on the desktop shows).
    pub background: String,
    /// Groups the user created.
    pub custom_groups: Vec<String>,
    /// Built-in group name -> the name the user gave it.
    pub renames: HashMap<String, String>,
    /// Group names in the order the user arranged them.
    pub group_order: Vec<String>,
    /// Show the widget host (Most used etc.). Off by default — a clean install
    /// shows no widgets until the user turns them on in Look.
    pub widgets: bool,
    /// Widgets shown in the host region, top→bottom. Replaces the single
    /// widget_kind/widget_size below (kept for one-version migration into this list).
    pub widgets_list: Vec<WidgetSlot>,
    /// DEPRECATED (migrated into widgets_list; kept one version so an in-place
    /// upgrade doesn't lose the user's chosen widget/size). 0 small, 1 med, 2 large.
    pub widget_size: i32,
    /// DEPRECATED: which single widget was shown. Migrated into widgets_list.
    pub widget_kind: i32,
    /// Now playing: blank the track title/artist (privacy on a shared screen).
    /// Only this preference is stored — the track data itself is never written.
    pub np_hide_titles: bool,
    /// Countdown widget: what the user is counting to. Date is ISO "YYYY-MM-DD"
    /// (empty = no date set).
    pub countdown_name: String,
    pub countdown_date: String,
    /// Clock widget: a second time zone set BY HAND (no tz database, so DST never
    /// moves it — the user edits the offset). zone=false means none configured.
    pub clock_zone: bool,
    pub clock_name: String,
    /// Minutes from UTC, 15-min steps, −720..+840.
    pub clock_offset: i32,
    /// Clock face: false = digital rolling digits, true = 64px analog face.
    pub clock_analog: bool,
    /// The saved look name, one of look::PICKER. "dawn" (the default) follows the clock.
    /// An unknown value falls back to Dawn.
    pub look: String,
    /// Claude-usage (csage) widget: the user's own label for each account, keyed by
    /// slot number (e.g. "1" -> "College"). Their words, stored locally — never an
    /// email or anything read from csage's cache.
    pub csage_labels: HashMap<String, String>,
    /// Hide the labels and show "Account N" instead. Default ON (privacy on a shared
    /// screen): a clean install never shows a name you might have typed.
    pub csage_hide_names: bool,
    /// Browser the first-use chooser picked, as an absolute path to its `.exe`
    /// (Aki or any browser). None = not chosen yet; the hand-off falls back to the
    /// OS default browser. Only the path is stored — never anything the user typed.
    pub browser: Option<String>,
    /// Start Tara when Windows starts (per-user HKCU Run entry; no admin). Off by
    /// default — a fresh install never adds itself to startup until the user asks.
    pub startup: bool,
    /// How many times the "Alt + Space brings Tara back" hint has been shown. The hint
    /// appears the first few launches (while this is < 3) so a new user learns how to
    /// re-summon Tara after it drops behind their windows, then never again.
    pub altspace_hint_count: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            layout: 0,
            icon_style: 0,
            motion: 0,
            welcome: true,
            mode: "desktop".into(),
            overrides: HashMap::new(),
            hidden: Vec::new(),
            usage: HashMap::new(),
            favorites: Vec::new(),
            focus: true,
            background: "sky".into(),
            custom_groups: Vec::new(),
            renames: HashMap::new(),
            group_order: Vec::new(),
            widgets: false,
            widgets_list: Vec::new(),
            widget_size: 1,
            widget_kind: 0,
            np_hide_titles: false,
            countdown_name: String::new(),
            countdown_date: String::new(),
            clock_zone: false,
            clock_name: String::new(),
            clock_offset: 0,
            clock_analog: false,
            look: "dawn".into(),
            csage_labels: HashMap::new(),
            csage_hide_names: true,
            browser: None,
            startup: false,
            altspace_hint_count: 0,
        }
    }
}

fn path() -> PathBuf {
    // Throwaway/scratch override: run against a disposable dir without touching the
    // real profile. When set, this is the ONLY place Tara writes (config.json, its
    // .tmp and a .bad.json on corruption); everything else Tara does is read-only.
    if let Some(dir) = std::env::var_os("TARA_CONFIG_DIR") {
        return PathBuf::from(dir).join("config.json");
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Tara").join("config.json")
}

impl Config {
    /// A new install starts in Ember. `default()` stays Dawn on purpose: serde uses it for
    /// keys missing from an existing config.json, so nobody who already has Tara is switched.
    fn first_run() -> Self {
        Self { look: "ember".into(), ..Self::default() }
    }

    pub fn load() -> Self {
        Self::load_from(path())
    }

    fn load_from(p: PathBuf) -> Self {
        let mut cfg = match std::fs::read_to_string(&p) {
            Ok(s) => match serde_json::from_str::<Config>(&s) {
                Ok(cfg) => cfg,
                // A corrupt file must NOT be silently overwritten with defaults (that
                // would wipe favorites, hidden apps, groups and usage history). Keep a
                // copy at config.bad.json so it can be recovered, then start fresh.
                Err(_) => {
                    let _ = std::fs::rename(&p, p.with_extension("bad.json"));
                    Self::default()
                }
            },
            // No file yet = first run; that's a normal default, not corruption.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::first_run(),
            Err(_) => Self::default(),
        };
        cfg.migrate_widgets();
        cfg
    }

    /// One-version migration: an old config (or a fresh default) has no widgets_list,
    /// so seed it with the single widget the user had (widget_kind/widget_size). A
    /// fresh default seeds [{most_used, medium}] so turning widgets on shows something.
    /// Idempotent — a non-empty list is left untouched.
    pub fn migrate_widgets(&mut self) {
        if self.widgets_list.is_empty() {
            self.widgets_list.push(WidgetSlot {
                kind: widget_kind_name(self.widget_kind),
                size: self.widget_size.clamp(0, 2) as u8,
            });
        }
    }

    /// Move the widget of `kind` one slot toward the front (delta < 0) or the
    /// back (delta >= 0) of widgets_list, which is the on-screen stack order.
    /// No-op (returns false) at the ends or if the kind isn't on.
    pub fn move_widget(&mut self, kind: &str, delta: i32) -> bool {
        let i = match self.widgets_list.iter().position(|w| w.kind == kind) {
            Some(i) => i,
            None => return false,
        };
        let j = i as i32 + if delta < 0 { -1 } else { 1 };
        if j < 0 || j as usize >= self.widgets_list.len() {
            return false;
        }
        self.widgets_list.swap(i, j as usize);
        true
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            // Write to a temp file then rename over the real one. rename is atomic on
            // the same volume, so a crash/power-loss mid-write can never leave a
            // truncated config.json — a reader always sees either the old or new whole
            // file. (Plain fs::write truncates-then-writes: not crash-safe.)
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    pub fn record_launch(&mut self, name: &str) {
        let now = now_secs();
        let e = self.usage.entry(name.to_string()).or_insert((0, now));
        e.0 += 1;
        e.1 = now;
    }

    /// Should the "Alt + Space brings Tara back" hint show on this launch? True for the
    /// first few launches only; each true answer counts one more toward the cap, so the
    /// hint fades out once the user has seen it a handful of times. The caller saves.
    pub fn note_altspace_hint(&mut self) -> bool {
        if self.altspace_hint_count < 3 {
            self.altspace_hint_count += 1;
            true
        } else {
            false
        }
    }

    /// Frequency weighted by recency (halves every 7 days).
    pub fn frecency(&self, name: &str) -> f32 {
        match self.usage.get(name) {
            Some((count, last)) => {
                let days = now_secs().saturating_sub(*last) as f32 / 86_400.0;
                (*count as f32) * 0.5f32.powf(days / 7.0)
            }
            None => 0.0,
        }
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_old_single_widget_into_list() {
        // An old config has no widgets_list, just the single widget_kind/widget_size.
        let mut cfg: Config =
            serde_json::from_str(r#"{"widget_kind":4,"widget_size":0}"#).unwrap();
        assert!(cfg.widgets_list.is_empty());
        cfg.migrate_widgets();
        assert_eq!(cfg.widgets_list.len(), 1);
        assert_eq!(cfg.widgets_list[0].kind, "countdown"); // kind 4
        assert_eq!(cfg.widgets_list[0].size, 0);
        // idempotent: migrating again must not duplicate the entry
        cfg.migrate_widgets();
        assert_eq!(cfg.widgets_list.len(), 1);
    }

    #[test]
    fn old_and_odd_look_settings_load() {
        // Before looks existed, from v0.1.1, and from some later version we don't know.
        for (json, index) in [
            (r#"{"layout":1}"#, 0),
            (r#"{"look":"ember"}"#, 1),
            (r#"{"look":"from-the-future"}"#, 0),
        ] {
            let cfg: Config = serde_json::from_str(json).unwrap();
            assert_eq!(crate::look::by_name(&cfg.look).0, index, "{json}");
        }
    }

    /// Only a missing file is a new install. Anything else is someone who has Tara already.
    #[test]
    fn only_new_installs_start_in_ember() {
        let dir = std::env::temp_dir().join(format!("tara-look-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |json: Option<&str>| {
            let p = dir.join("config.json");
            let _ = std::fs::remove_file(&p);
            if let Some(json) = json {
                std::fs::write(&p, json).unwrap();
            }
            let cfg = Config::load_from(p);
            crate::look::name_of(crate::look::by_name(&cfg.look).0)
        };
        assert_eq!(load(None), "ember");
        assert_eq!(load(Some(r#"{"layout":1}"#)), "dawn"); // no "look" key
        assert_eq!(load(Some(r#"{"look":"dawn"}"#)), "dawn");
        assert_eq!(load(Some(r#"{"look":"from-the-future"}"#)), "dawn");
        assert_eq!(load(Some("{ broken")), "dawn");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_an_existing_list() {
        let mut cfg: Config = serde_json::from_str(
            r#"{"widgets_list":[{"kind":"month","size":2}],"widget_kind":0}"#,
        )
        .unwrap();
        cfg.migrate_widgets();
        assert_eq!(cfg.widgets_list.len(), 1);
        assert_eq!(cfg.widgets_list[0].kind, "month");
        assert_eq!(cfg.widgets_list[0].size, 2);
    }

    #[test]
    fn fresh_default_seeds_most_used() {
        let mut cfg = Config::default();
        cfg.migrate_widgets();
        assert_eq!(cfg.widgets_list.len(), 1);
        assert_eq!(cfg.widgets_list[0].kind, "most_used");
    }

    #[test]
    fn move_widget_reorders_and_clamps_at_the_ends() {
        let mut cfg = Config::default();
        cfg.widgets_list = ["clock", "month", "day_arc"]
            .iter()
            .map(|k| WidgetSlot { kind: k.to_string(), size: 1 })
            .collect();
        // Move "month" up one slot (toward the front).
        assert!(cfg.move_widget("month", -1));
        assert_eq!(cfg.widgets_list[0].kind, "month");
        assert_eq!(cfg.widgets_list[1].kind, "clock");
        // The front item can't move up; the back item can't move down.
        assert!(!cfg.move_widget("month", -1));
        assert!(!cfg.move_widget("day_arc", 1));
        // A kind that isn't on the list never moves.
        assert!(!cfg.move_widget("focus", -1));
        // Move "clock" down one slot (toward the back).
        assert!(cfg.move_widget("clock", 1));
        assert_eq!(cfg.widgets_list[2].kind, "clock");
    }

    #[test]
    fn altspace_hint_shows_a_few_times_then_stops() {
        let mut cfg = Config::default();
        // Shown for the first three launches...
        assert!(cfg.note_altspace_hint());
        assert!(cfg.note_altspace_hint());
        assert!(cfg.note_altspace_hint());
        // ...and never again.
        assert!(!cfg.note_altspace_hint());
        assert_eq!(cfg.altspace_hint_count, 3);
    }
}
