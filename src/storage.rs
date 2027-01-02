//! Tara's own files: config.json and screentime.json in %APPDATA%\Tara
//! (or ~/.config/Tara elsewhere). TARA_CONFIG_DIR puts them in another folder, for tests.

use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Files that hold something we could not read or back up. They are never written over.
static KEEP: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub fn file(name: &str) -> PathBuf {
    if let Some(dir) = std::env::var_os("TARA_CONFIG_DIR") {
        return PathBuf::from(dir).join(name);
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Tara").join(name)
}

/// Copies `p` to its ".bad.json" (or other) neighbour. If that fails, `p` is left alone from now on.
pub fn back_up(p: &Path, ext: impl AsRef<std::ffi::OsStr>) {
    if std::fs::copy(p, p.with_extension(ext)).is_err() {
        KEEP.lock().unwrap().push(p.into());
    }
}

/// The names for copies of a file that could not be read: ".bad.json", ".bad-2.json" and so on.
fn bad_copies(p: &Path) -> Vec<PathBuf> {
    (1..=5).map(|i| p.with_extension(if i == 1 { "bad.json".into() } else { format!("bad-{i}.json") })).collect()
}

/// Keeps a copy of a file that could not be read. The first copies always stay, because they
/// hold what the user really had. Once all five names are taken, only the last one is replaced.
fn keep_bad(p: &Path) {
    let now = std::fs::read(p).ok();
    let copies = bad_copies(p);
    // the same file again, for example when nothing was saved since the last start
    if now.is_some() && copies.iter().any(|c| std::fs::read(c).ok() == now) {
        return;
    }
    let free = copies.iter().position(|c| !c.exists()).unwrap_or(copies.len() - 1);
    back_up(p, if free == 0 { "bad.json".into() } else { format!("bad-{}.json", free + 1) });
}

/// Reads a file. No file means defaults. A value that makes no sense falls back to its own
/// default and the rest is kept; a copy of the file as it was stays beside it (see `keep_bad`).
pub fn read<T: DeserializeOwned + Default>(p: &Path) -> T {
    let bytes = match std::fs::read(p) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return T::default(),
        Err(_) => {
            keep_bad(p);
            return T::default();
        }
    };
    // Notepad may put a byte order mark in front.
    let json = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    if let Ok(v) = serde_json::from_slice(json) {
        return v;
    }
    keep_bad(p);
    let Ok(mut map) = serde_json::from_slice::<Map<String, Value>>(json) else { return T::default() };
    let fits = |k: &str, v: Value| serde_json::from_value::<T>(Value::Object(Map::from_iter([(k.to_string(), v)]))).is_ok();
    map.retain(|k, v| {
        if fits(k, v.clone()) {
            return true;
        }
        // a list of things by name, such as the days of screen time: drop only the bad ones
        let Some(inside) = v.as_object_mut() else { return false };
        inside.retain(|name, one| fits(k, Value::Object(Map::from_iter([(name.clone(), one.clone())]))));
        fits(k, v.clone())
    });
    serde_json::from_value(Value::Object(map)).unwrap_or_default()
}

/// Deletes a file and the copies Tara made of it, because the user asked for it to be gone.
/// What another program keeps open is emptied instead. False if something is still there.
#[must_use]
pub fn remove(p: &Path) -> bool {
    let mut gone = true;
    for f in bad_copies(p).into_iter().chain([p.with_extension("json.tmp"), p.into()]) {
        let ok = match std::fs::remove_file(&f) {
            Ok(()) => true,
            Err(e) if e.kind() == ErrorKind::NotFound => true,
            Err(_) => std::fs::write(&f, "{}").is_ok(),
        };
        gone &= ok;
    }
    if gone {
        KEEP.lock().unwrap().retain(|k| k != p);
    }
    gone
}

/// Writes beside the file, then swaps, so a crash can't leave half a file. It waits until the new
/// file is really on the disk first; otherwise a power cut after the swap could leave it empty.
pub fn write<T: Serialize>(p: &Path, value: &T) {
    if KEEP.lock().unwrap().iter().any(|k| k == p) {
        return;
    }
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string_pretty(value) {
        let tmp = p.with_extension("json.tmp");
        let on_disk = std::fs::File::create(&tmp).and_then(|mut f| {
            f.write_all(s.as_bytes())?;
            f.sync_all()
        });
        if on_disk.is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    /// A file with this content in its own empty folder.
    fn sample(name: &str, content: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tara-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        std::fs::write(&p, content).unwrap();
        p
    }

    #[test]
    fn unknown_fields_survive_a_save() {
        let p = sample("unknown", br#"{"favorites":["Notes"],"look":"forest","clock_offset":330,"widgets_list":[{"kind":"month","size":2}]}"#);
        let mut cfg: Config = read(&p);
        cfg.hidden.push("Setup".into());
        write(&p, &cfg);
        let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!(v["favorites"][0], "Notes");
        assert_eq!(v["hidden"][0], "Setup");
        assert_eq!(v["look"], "forest");
        assert_eq!(v["clock_offset"], 330);
        assert_eq!(v["widgets_list"][0]["kind"], "month");
        assert!(!p.with_extension("bad.json").exists());
    }

    #[test]
    fn a_broken_file_is_kept_beside_the_new_one() {
        let broken = br#"{"favorites":["Notes"], "hid"#;
        let p = sample("broken", broken);
        let cfg: Config = read(&p);
        write(&p, &cfg);
        assert!(cfg.favorites.is_empty());
        assert_eq!(std::fs::read(p.with_extension("bad.json")).unwrap(), broken);
    }

    #[test]
    fn one_bad_value_does_not_reset_the_rest() {
        let p = sample("value", br#"{"favorites":["Notes"],"motion":"fast","usage":{"Notes":[3,1700000000]}}"#);
        let cfg: Config = read(&p);
        assert_eq!(cfg.favorites, ["Notes"]);
        assert_eq!(cfg.usage["Notes"], (3, 1_700_000_000));
        assert_eq!(cfg.motion, 0);
        assert!(p.with_extension("bad.json").exists());
    }

    #[test]
    fn a_second_accident_keeps_the_first_copy() {
        let p = sample("twice", b"");
        for i in 1..=8 {
            std::fs::write(&p, format!("broken {i}")).unwrap();
            // reading the same broken file twice makes one copy
            let _: Config = read(&p);
            let _: Config = read(&p);
        }
        let kept: Vec<String> = bad_copies(&p).iter().map(|c| std::fs::read_to_string(c).unwrap()).collect();
        assert_eq!(kept, ["broken 1", "broken 2", "broken 3", "broken 4", "broken 8"]);
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 6);
    }

    #[test]
    fn a_save_replaces_the_file_and_leaves_no_temporary_one() {
        let p = sample("save", b"{}");
        write(&p, &Config { note: "buy tape".into(), ..Config::default() });
        assert_eq!(read::<Config>(&p).note, "buy tape");
        assert!(!p.with_extension("json.tmp").exists());
    }

    #[test]
    fn a_byte_order_mark_is_fine() {
        let cfg: Config = read(&sample("bom", b"\xef\xbb\xbf{\"favorites\":[\"Notes\"]}"));
        assert_eq!(cfg.favorites, ["Notes"]);
    }

    #[test]
    fn removing_takes_the_copies_along() {
        let p = sample("remove", b"not json");
        let _: Config = read(&p);
        std::fs::write(p.with_extension("bad-2.json"), "older").unwrap();
        assert!(remove(&p));
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 0);
    }

    #[test]
    fn what_cannot_be_backed_up_is_not_overwritten() {
        let p = sample("locked", b"not json");
        // folders in the way make the copy fail
        for c in bad_copies(&p) {
            std::fs::create_dir_all(c).unwrap();
        }
        let cfg: Config = read(&p);
        write(&p, &cfg);
        assert_eq!(std::fs::read(&p).unwrap(), b"not json");
    }
}
