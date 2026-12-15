//! Settings that persist between runs, stored as JSON in
//! %APPDATA%\Tara\config.json (or ~/.config/tara/config.json elsewhere).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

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
        }
    }
}

fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Tara").join("config.json")
}

impl Config {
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
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, s);
        }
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
