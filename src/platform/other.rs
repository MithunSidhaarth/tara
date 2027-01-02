//! Stand-in for non-Windows systems so the UI can be run and checked anywhere.
//! Returns a fixed list of demo apps with simple generated icons.

use super::{IconPixels, RawApp};

pub fn init_process() {}

pub fn scan_apps() -> Vec<RawApp> {
    const DEMO: [(&str, [u8; 3]); 40] = [
        ("Visual Studio Code", [47, 127, 224]), ("Windows Terminal", [58, 64, 77]), ("GitHub Desktop", [113, 72, 214]),
        ("Python 3.13", [52, 110, 156]), ("Docker Desktop", [28, 139, 219]), ("Postman", [229, 101, 43]),
        ("PyCharm", [27, 170, 110]), ("Notion", [52, 53, 58]), ("Obsidian", [115, 80, 207]),
        ("Anki", [44, 116, 207]), ("Zotero", [191, 59, 53]), ("OneNote", [126, 54, 173]),
        ("Calculator", [74, 81, 99]), ("Adobe Acrobat", [188, 42, 36]), ("Adobe Photoshop", [34, 91, 176]),
        ("Figma", [184, 69, 111]), ("Photos", [39, 133, 196]), ("GIMP", [122, 100, 72]),
        ("Blender", [217, 116, 43]), ("Paint", [55, 143, 196]), ("Clipchamp", [116, 64, 203]),
        ("OBS Studio", [59, 63, 76]), ("Discord", [86, 98, 217]), ("WhatsApp", [31, 164, 87]),
        ("Microsoft Teams", [76, 85, 190]), ("Outlook", [30, 120, 212]), ("Zoom", [42, 132, 240]),
        ("Steam", [38, 57, 79]), ("Epic Games Launcher", [58, 58, 63]), ("Valorant", [204, 63, 73]),
        ("Minecraft Launcher", [90, 138, 60]), ("Google Chrome", [201, 149, 32]), ("Microsoft Edge", [19, 134, 127]),
        ("File Explorer", [214, 154, 50]), ("Everything", [190, 104, 43]), ("Settings", [85, 93, 112]),
        ("Snipping Tool", [191, 71, 120]), ("PowerToys", [61, 65, 163]), ("Spotify", [26, 163, 77]),
        ("Microsoft Word", [42, 91, 187]),
    ];
    DEMO.iter()
        .map(|(n, c)| RawApp { name: n.to_string(), id: n.to_string(), icon: Some(demo_icon(*c)) })
        .collect()
}

/// A soft disc in the app's colour, standing in for a real icon.
fn demo_icon(c: [u8; 3]) -> IconPixels {
    let s = 64u32;
    let mut px = vec![0u8; (s * s * 4) as usize];
    for y in 0..s {
        for x in 0..s {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let d = (dx * dx + dy * dy).sqrt();
            let a = ((26.0 - d).clamp(0.0, 1.0) * 255.0) as u32;
            let i = ((y * s + x) * 4) as usize;
            px[i] = (c[0] as u32 * a / 255) as u8;
            px[i + 1] = (c[1] as u32 * a / 255) as u8;
            px[i + 2] = (c[2] as u32 * a / 255) as u8;
            px[i + 3] = a as u8;
        }
    }
    IconPixels { w: s, h: s, rgba_premul: px }
}

pub fn work_area() -> (i32, i32, u32, u32) {
    (0, 0, 1440, 852)
}

pub fn usage_counts() -> std::collections::HashMap<String, u32> {
    ["visual studio code", "notion", "google chrome", "spotify", "discord", "anki", "file explorer",
     "figma", "windows terminal", "whatsapp", "steam", "photos", "obsidian", "settings"]
        .iter()
        .enumerate()
        .map(|(i, n)| (n.to_string(), 40 - i as u32 * 2))
        .collect()
}

pub fn launch(id: &str) {
    println!("Tara (demo): would launch {id}");
}

pub fn single_instance() -> bool {
    true
}
pub fn activity() -> super::Activity {
    super::Activity::Active(Some("Google Chrome".into()))
}
pub fn system_scale() -> f32 {
    1.0
}
pub fn keep_active<R>(f: impl FnOnce() -> R) -> R {
    f()
}

pub fn adopt(_raw: isize, _pinned: bool) {}
pub fn keep_on_desktop() {}
pub fn starts_with_windows() -> bool {
    false
}
pub fn set_starts_with_windows(_on: bool) {}
pub fn message(text: &str) {
    eprintln!("{text}");
}
pub fn start_drag(_raw: isize) -> bool {
    false
}
pub fn is_foreground(_raw: isize) -> bool {
    true
}
pub fn bring_front(_raw: isize) {}
pub fn spawn_hotkey<F, G>(_on_press: F, _on_ready: G)
where
    F: Fn() + Send + 'static,
    G: FnOnce(&'static str) + Send + 'static,
{
}
