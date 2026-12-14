//! Automatic categories. Matching is on whole words of the app name, so "Word"
//! does not catch "WordPad" or "Password". Anything the user moves by hand
//! (stored in config.overrides) always wins.

pub struct Category {
    pub name: &'static str,
    keys: &'static [&'static str],
    /// Words that describe what these apps do, used by "search by intent".
    pub intents: &'static str,
}

pub const CATEGORIES: &[Category] = &[
    Category {
        name: "Development",
        keys: &["visual studio", "vs code", "code", "terminal", "powershell", "command prompt", "git", "github",
            "python", "node", "nodejs", "docker", "postman", "pycharm", "intellij", "jetbrains", "android studio",
            "sublime", "wsl", "ubuntu", "cursor", "rider", "webstorm", "dbeaver", "mysql", "putty", "virtualbox",
            "vmware", "arduino", "unity", "unreal", "godot"],
        intents: "code coding programming develop developer editor terminal compile debug git",
    },
    Category {
        name: "Study",
        keys: &["notion", "obsidian", "anki", "zotero", "onenote", "mendeley", "evernote", "logseq", "joplin",
            "xmind", "geogebra", "matlab", "mathematica", "duolingo", "kindle"],
        intents: "notes study learn learning write research flashcards read revise",
    },
    Category {
        name: "Creative",
        keys: &["photoshop", "illustrator", "premiere", "after effects", "lightroom", "indesign", "figma", "blender",
            "gimp", "krita", "inkscape", "paint", "photos", "clipchamp", "davinci", "resolve", "obs", "canva",
            "affinity", "audacity", "fl studio", "ableton", "capcut", "handbrake", "camera"],
        intents: "edit photo photos image picture design draw paint video record stream 3d music audio create",
    },
    Category {
        name: "Social",
        keys: &["discord", "whatsapp", "telegram", "teams", "zoom", "slack", "skype", "mail", "outlook",
            "thunderbird", "signal", "messenger", "instagram", "phone link"],
        intents: "chat message call meeting email mail friends talk video call",
    },
    Category {
        name: "Games",
        keys: &["steam", "epic games", "valorant", "riot", "minecraft", "xbox", "battle net", "ea", "ubisoft",
            "gog", "roblox", "rockstar", "league of legends", "game", "games", "playnite"],
        intents: "game games play gaming",
    },
    Category {
        name: "Web & Files",
        keys: &["chrome", "edge", "firefox", "brave", "opera", "vivaldi", "arc", "file explorer", "explorer",
            "everything", "7 zip", "winrar", "onedrive", "dropbox", "google drive", "qbittorrent", "downloader"],
        intents: "browser browse web internet website files folders find download zip",
    },
    Category {
        name: "Office & Media",
        keys: &["word", "excel", "powerpoint", "acrobat", "pdf", "libreoffice", "wps", "spotify", "vlc",
            "media player", "itunes", "music", "movies", "netflix", "prime video", "youtube", "clock"],
        intents: "document documents spreadsheet slides presentation pdf music listen video watch movie",
    },
    Category {
        name: "Utilities",
        keys: &["settings", "control panel", "task manager", "calculator", "snipping", "powertoys", "device manager",
            "registry", "defender", "security", "notepad", "weather", "recorder", "cleanup", "disk", "nvidia",
            "amd", "intel", "logitech", "razer", "msi", "asus", "bluetooth", "feedback", "tips", "get help",
            "remote desktop", "character map", "magnifier", "narrator", "on screen keyboard"],
        intents: "settings system tools utility calculate calculator screenshot capture clean",
    },
];

/// Shown last, for apps no rule recognises. Users can move apps out of it.
pub const FALLBACK: &str = "More";

fn normalise(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push(' ');
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else {
            out.push(' ');
        }
    }
    out.push(' ');
    // collapse runs of spaces so multi-word keys match
    let mut collapsed = String::with_capacity(out.len());
    let mut last_space = false;
    for c in out.chars() {
        if c == ' ' {
            if !last_space {
                collapsed.push(c);
            }
            last_space = true;
        } else {
            collapsed.push(c);
            last_space = false;
        }
    }
    collapsed
}

/// Index into `all_names()`.
pub fn categorise(name: &str, overrides: &std::collections::HashMap<String, String>) -> usize {
    let names = all_names();
    if let Some(cat) = overrides.get(name) {
        if let Some(i) = names.iter().position(|n| n == cat) {
            return i;
        }
    }
    let n = normalise(name);
    for (i, c) in CATEGORIES.iter().enumerate() {
        if c.keys.iter().any(|k| n.contains(&normalise(k))) {
            return i;
        }
    }
    CATEGORIES.len()
}

pub fn all_names() -> Vec<String> {
    CATEGORIES.iter().map(|c| c.name.to_string()).chain(std::iter::once(FALLBACK.to_string())).collect()
}

pub fn intents(cat: usize) -> &'static str {
    CATEGORIES.get(cat).map(|c| c.intents).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_words_only() {
        let o = Default::default();
        assert_eq!(all_names()[categorise("Microsoft Word", &o)], "Office & Media");
        assert_eq!(all_names()[categorise("WordPad", &o)], "More");
        assert_eq!(all_names()[categorise("Visual Studio Code", &o)], "Development");
        assert_eq!(all_names()[categorise("Adobe Photoshop 2026", &o)], "Creative");
    }
}
