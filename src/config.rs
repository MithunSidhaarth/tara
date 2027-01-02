//! Settings that persist between runs, stored as JSON in
//! %APPDATA%\Tara\config.json (or ~/.config/Tara/config.json elsewhere).

use crate::storage;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Goes up when a saved file needs changing before this Tara can use it. See `upgrade`.
const VERSION: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// The VERSION that wrote the file. 0 is any Tara before 0.2.
    pub version: u32,
    /// 0 Glass, 1 Neon, 2 Bare
    pub icon_style: i32,
    /// 0 Fluid, 1 Calm, 2 Off
    pub motion: i32,
    /// The look: a name from look::LOOKS. Anything unknown is Ember.
    pub look: String,
    /// The user's own accent as "#rrggbb". Empty means the look's accent.
    pub accent: String,
    /// Opacity of the widget glass, 0.3 to 1.
    pub glass: f32,
    /// Corner radius of the widgets, 0 to 32.
    pub corners: f32,
    pub glow: bool,
    /// Widgets can't be moved or resized.
    pub locked: bool,
    /// 0 Neon, 1 Terminal, 2 Clean
    pub clock_style: i32,
    pub clock_12h: bool,
    pub clock_seconds: bool,
    pub fav_cols: i32,
    pub used_rows: i32,
    /// Icon size in the drawer: 0 Small, 1 Medium, 2 Large
    pub icon_size: i32,
    /// The name in the prompt: "<name>@os ~ %". Empty means "tara".
    pub prompt_name: String,
    /// Text of the sticky note widget.
    pub note: String,
    /// Widget id -> how much the user scaled it.
    pub widget_zoom: HashMap<String, f32>,
    /// Widget id -> 0 S, 1 M, 2 L. Missing is M, the size every widget had before.
    /// (Not "widget_size": v0.1.1 saved a number under that name.)
    pub card_sizes: HashMap<String, i32>,
    /// The Day arc's city, a name from sun::CITIES. Empty until the user picks one.
    pub city: String,
    /// Play the intro when Tara starts.
    pub welcome: bool,
    /// App name -> group the user moved it to.
    pub overrides: HashMap<String, String>,
    /// App names the user hid.
    pub hidden: Vec<String>,
    /// App name -> (launch count, last launch unix seconds).
    pub usage: HashMap<String, (u32, u64)>,
    /// Apps the user starred, in the order they were added.
    pub favorites: Vec<String>,
    /// Groups the user created.
    pub custom_groups: Vec<String>,
    /// Built-in group name -> the name the user gave it.
    pub renames: HashMap<String, String>,
    /// Group names in the order the user arranged them.
    pub group_order: Vec<String>,
    /// Widget id -> top-left corner the user dragged it to, as a fraction of the screen.
    pub widget_pos: HashMap<String, (f32, f32)>,
    /// Widgets the user switched off.
    pub widgets_off: Vec<String>,
    /// Widgets that start off and the user switched on.
    pub widgets_on: Vec<String>,
    /// What the App folders show, in order: "foryou", "fav" or "g:<group>", like the drawer's tabs.
    pub folders: Vec<String>,
    /// The Claude Code usage widget. It needs csage, so it is off until switched on.
    pub csage: bool,
    /// Settings of another Tara version. Not used here, only carried along on save.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: 0,
            icon_style: 0,
            motion: 0,
            look: "ember".into(),
            accent: String::new(),
            glass: 0.86,
            corners: 20.0,
            glow: true,
            locked: false,
            clock_style: 0,
            clock_12h: false,
            clock_seconds: false,
            fav_cols: 4,
            used_rows: 5,
            icon_size: 1,
            prompt_name: String::new(),
            note: String::new(),
            widget_zoom: HashMap::new(),
            card_sizes: HashMap::new(),
            city: String::new(),
            welcome: true,
            overrides: HashMap::new(),
            hidden: Vec::new(),
            usage: HashMap::new(),
            favorites: Vec::new(),
            custom_groups: Vec::new(),
            renames: HashMap::new(),
            group_order: Vec::new(),
            widget_pos: HashMap::new(),
            // screen time records app names, so the user switches it on
            widgets_off: vec!["note".into(), "screen".into()],
            widgets_on: Vec::new(),
            folders: vec!["foryou".into(), "fav".into()],
            csage: false,
            other: Default::default(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(&storage::file("config.json"))
    }

    fn load_from(p: &Path) -> Self {
        let mut cfg: Self = storage::read(p);
        if cfg.version < VERSION {
            if p.exists() {
                // the file as the older Tara left it, in case someone goes back; the first one stays
                if !p.with_extension("before-0.2.json").exists() {
                    storage::back_up(p, "before-0.2.json");
                }
                cfg.upgrade();
            }
            cfg.version = VERSION;
        }
        cfg
    }

    /// 0.1.0 and 0.1.1 were a different app that kept its settings in the same file.
    /// Favorites, hidden apps, groups and counts mean the same in both and need nothing.
    fn upgrade(&mut self) {
        // Both always saved "layout"; the December builds never had it.
        if !self.other.contains_key("layout") {
            return;
        }
        // Only 0.1.1 had looks, and it saved "csage_hide_names" along with them. Everyone on
        // 0.1.0 saw what is now Dawn.
        let look = if self.other.contains_key("csage_hide_names") { self.look.clone() } else { "dawn".into() };
        self.set_look(if look == "dawn-fixed" { "dawn" } else { &look });
        // 1 was "Frost tint" there and is "Neon" here. Frost tint is gone, so those users get Glass,
        // the style nearest to it. 2 was "Mono" (white icons), also gone, and is "Bare" here.
        if self.icon_style == 1 {
            self.icon_style = 0;
        }
    }

    /// Switches to a look and takes its accent, glass, corners and glow. All four are the
    /// user's to change afterwards, and what they change is what gets saved.
    pub fn set_look(&mut self, name: &str) {
        let l = crate::look::by_name(name);
        self.look = name.into();
        self.accent = String::new();
        self.glass = l.glass;
        self.corners = l.corners;
        self.glow = l.glow;
    }

    pub fn save(&self) {
        storage::write(&storage::file("config.json"), self);
    }

    pub fn record_launch(&mut self, name: &str) {
        let now = now_secs();
        let e = self.usage.entry(name.to_string()).or_insert((0, now));
        e.0 += 1;
        e.1 = now;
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

    fn look(json: &str) -> (&'static str, String) {
        let c: Config = serde_json::from_str(json).unwrap();
        (crate::look::by_name(&c.look).name, c.accent)
    }

    /// Loads a made-up file in its own folder, saves it, and loads it again.
    fn upgraded(name: &str, json: &str) -> Config {
        let dir = std::env::temp_dir().join(format!("tara-upgrade-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        std::fs::write(&p, json).unwrap();
        let first = Config::load_from(&p);
        storage::write(&p, &first);
        assert_eq!(std::fs::read_to_string(p.with_extension("before-0.2.json")).unwrap(), json);
        // the second start changes nothing more
        let second = Config::load_from(&p);
        assert_eq!(serde_json::to_value(&first).unwrap(), serde_json::to_value(&second).unwrap());
        assert_eq!(std::fs::read_to_string(p.with_extension("before-0.2.json")).unwrap(), json);
        // what the user made is still there, whatever version wrote it
        assert_eq!(second.favorites, ["Notes", "Paint"]);
        assert_eq!(second.hidden, ["Setup"]);
        assert_eq!(second.custom_groups, ["Semester 6"]);
        assert_eq!(second.overrides["Notes"], "Semester 6");
        assert_eq!(second.usage["Notes"], (3, 1_790_000_000));
        second
    }

    const MINE: &str = r#""favorites":["Notes","Paint"],"hidden":["Setup"],"custom_groups":["Semester 6"],
        "overrides":{"Notes":"Semester 6"},"usage":{"Notes":[3,1790000000]},"renames":{},"group_order":[]"#;
    const V010: &str = r#""layout":2,"icon_style":1,"motion":1,"welcome":true,"mode":"desktop","focus":true,"background":"sky",
        "widgets":true,"widgets_list":[{"kind":"countdown","size":1}],"widget_size":1,"widget_kind":0,"np_hide_titles":false,
        "countdown_name":"Fest","countdown_date":"2027-03-01","clock_zone":false,"clock_name":"","clock_offset":0,
        "clock_analog":false,"browser":null,"startup":false"#;

    #[test]
    fn a_0_1_0_file_keeps_its_contents_and_turns_dawn() {
        let c = upgraded("010", &format!("{{{MINE},{V010}}}"));
        assert_eq!((c.look.as_str(), c.accent.as_str(), c.icon_style, c.motion), ("dawn", "", 0, 1));
        assert_eq!(c.glass, crate::look::by_name("dawn").glass);
        assert_eq!(c.other["countdown_name"], "Fest");
        assert!(c.widgets_off.contains(&"screen".to_string()));
    }

    #[test]
    fn a_0_1_1_file_keeps_its_look() {
        for (saved, now) in [("forest", "forest"), ("ember", "ember"), ("dawn-fixed", "dawn"), ("dawn", "dawn")] {
            let c = upgraded(saved, &format!(r#"{{{MINE},{V010},"look":"{saved}","csage_labels":{{}},"csage_hide_names":true,"altspace_hint_count":3}}"#));
            assert_eq!((c.look.as_str(), c.accent.as_str()), (now, ""));
            assert_eq!(c.corners, crate::look::by_name(now).corners);
        }
    }

    #[test]
    fn a_december_file_stays_as_it_was() {
        let c = upgraded("december", &format!(r##"{{{MINE},"icon_style":1,"accent":"#22d3ee","glass":0.5,"corners":8.0,"note":"buy tape",
            "widgets_off":["note"],"widget_pos":{{"clock":[0.1,0.2]}},"csage":false}}"##));
        assert_eq!((c.look.as_str(), c.accent.as_str(), c.icon_style), ("ember", "#22d3ee", 1));
        assert_eq!((c.glass, c.corners, c.note.as_str()), (0.5, 8.0, "buy tape"));
        assert_eq!(c.widget_pos["clock"], (0.1, 0.2));
        assert_eq!(c.widgets_off, ["note"]);
    }

    #[test]
    fn upgrading_from_0_2_0_keeps_everything() {
        let dir = std::env::temp_dir().join(format!("tara-upgrade-{}-020", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        let json = format!(r##"{{"version":2,{MINE},"look":"harbor","accent":"#22d3ee","glass":0.7,"corners":12.0,"glow":false,
            "widget_pos":{{"clock":[0.1,0.2],"favs":[0.6,0.05]}},"card_sizes":{{"clock":2}},"widget_zoom":{{"clock":1.2}},
            "widgets_off":["note"],"widgets_on":["arc"],"city":"Bengaluru"}}"##);
        std::fs::write(&p, &json).unwrap();
        let first = Config::load_from(&p);
        storage::write(&p, &first);
        let c = Config::load_from(&p);
        assert_eq!((c.look.as_str(), c.accent.as_str(), c.glass, c.corners, c.glow), ("harbor", "#22d3ee", 0.7, 12.0, false));
        assert_eq!(c.favorites, ["Notes", "Paint"]);
        assert_eq!(c.hidden, ["Setup"]);
        assert_eq!((c.custom_groups.as_slice(), c.overrides["Notes"].as_str()), (["Semester 6".to_string()].as_slice(), "Semester 6"));
        assert_eq!((c.widget_pos["clock"], c.widget_pos["favs"]), ((0.1, 0.2), (0.6, 0.05)));
        assert_eq!((c.card_sizes["clock"], c.widget_zoom["clock"]), (2, 1.2));
        assert_eq!((c.widgets_off.as_slice(), c.widgets_on.as_slice()), (["note".to_string()].as_slice(), ["arc".to_string()].as_slice()));
        assert!(!p.with_extension("before-0.2.json").exists()); // nothing had to be converted
    }

    #[test]
    fn a_0_2_0_file_loads_unchanged_with_folders_off() {
        // everything 0.2.0 saves, which has no "folders"
        let mut old = serde_json::to_value(Config { version: VERSION, widgets_on: vec!["arc".into()], ..Config::default() }).unwrap();
        old.as_object_mut().unwrap().remove("folders");
        let c: Config = serde_json::from_value(old.clone()).unwrap();
        assert!(!c.widgets_on.iter().any(|w| w == "folders"));
        assert_eq!(c.folders, ["foryou", "fav"]); // ready for when they are switched on
        let mut again = serde_json::to_value(&c).unwrap();
        again.as_object_mut().unwrap().remove("folders");
        assert_eq!(again, old);
    }

    #[test]
    fn a_new_install_gets_ember_and_no_backup() {
        let dir = std::env::temp_dir().join(format!("tara-upgrade-{}-new", std::process::id()));
        let c = Config::load_from(&dir.join("config.json"));
        assert_eq!((c.version, c.look.as_str()), (VERSION, "ember"));
        assert!(!dir.exists());
    }

    #[test]
    fn looks_load_from_old_and_new_configs() {
        assert_eq!(crate::look::by_name(&Config::default().look).name, "Ember"); // new install
        // the December app saved an accent and no look: it must look as it did
        assert_eq!(look(r##"{"accent":"#22d3ee"}"##), ("Ember", "#22d3ee".into()));
        // v0.1.1 saved a look and no accent: it gets that look's accent
        assert_eq!(look(r#"{"look":"forest"}"#), ("Forest", String::new()));
        assert_eq!(look(r#"{"look":"from-the-future"}"#), ("Ember", String::new()));
    }

    #[test]
    fn picking_a_look_sets_its_glass_and_keeps_later_changes() {
        let mut c = Config { accent: "#22d3ee".into(), ..Config::default() };
        c.set_look("paper");
        assert_eq!((c.accent.as_str(), c.glass, c.corners, c.glow), ("", 0.93, 22.0, false));
        c.corners = 4.0;
        let back: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!((back.look.as_str(), back.corners), ("paper", 4.0));
        // a new install has Ember's values, as if it had been picked
        let (mut picked, new) = (Config::default(), Config::default());
        picked.set_look("ember");
        assert_eq!((picked.glass, picked.corners, picked.glow), (new.glass, new.corners, new.glow));
    }
}
