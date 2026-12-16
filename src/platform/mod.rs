//! Everything that talks to the operating system lives here.
//! `windows.rs` is the real implementation; `other.rs` is a small stand-in so the
//! UI can be developed and checked on Linux/macOS with demo apps.

/// An icon as 32-bit RGBA with premultiplied alpha.
pub struct IconPixels {
    pub w: u32,
    pub h: u32,
    pub rgba_premul: Vec<u8>,
}

/// One launchable entry as the OS reports it.
pub struct RawApp {
    pub name: String,
    /// What we pass back to `launch` (AUMID or file path on Windows).
    pub id: String,
    pub icon: Option<IconPixels>,
}

/// What the user is doing right now, as far as screen time is concerned.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Activity {
    /// Locked, or no keyboard or mouse for a while.
    Away,
    /// At the computer. Holds the name of the app in front, when there is one.
    Active(Option<String>),
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;

/// Entries that are not really apps (uninstallers, readmes, web links).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_junk(name: &str, id: &str) -> bool {
    let n = name.to_lowercase();
    let i = id.to_lowercase();
    const BAD_WORDS: [&str; 12] = [
        "uninstall", "readme", "read me", "release notes", "documentation", "help",
        "website", "license", "manual", "changelog", "what's new", "support",
    ];
    const BAD_EXT: [&str; 8] = [".url", ".chm", ".txt", ".pdf", ".html", ".htm", ".rtf", ".ini"];
    BAD_WORDS.iter().any(|w| n.contains(w)) || BAD_EXT.iter().any(|e| i.ends_with(e))
}
