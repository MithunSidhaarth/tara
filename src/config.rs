//! Settings that persist between runs, stored as JSON in
//! %APPDATA%\Tara\config.json (or ~/.config/Tara/config.json elsewhere).

use crate::storage;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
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
    /// The Claude Code usage widget. It needs csage, so it is off until switched on.
    pub csage: bool,
    /// Settings of another Tara version. Not used here, only carried along on save.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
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
            csage: false,
            other: Default::default(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        storage::read(&storage::file("config.json"))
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
