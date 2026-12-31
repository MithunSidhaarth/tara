//! "Start Tara when Windows starts" — a per-user autostart entry, no admin.
//!
//! Stored as an HKCU `…\CurrentVersion\Run` value holding ONLY the quoted absolute
//! path of tara.exe (no extra arguments, per the startup spec), so a path with
//! spaces stays one argument. Toggling off, and the uninstaller, remove the value.
//! The actual registry write lives in the platform layer; the quoting here is pure
//! and unit-tested.

use std::path::Path;

/// The Run value name under HKCU (also used by the installer and uninstaller so they
/// all agree on the same entry).
pub const RUN_VALUE_NAME: &str = "Tara";

/// The exact string to store in the Run value: the absolute exe path wrapped in
/// double quotes. No trailing arguments — the "start hidden vs show on start" choice
/// is a stored preference Tara reads on launch (the `overlay` mode), not a flag here,
/// so the value a reviewer greps is only ever the quoted path.
pub fn run_value(exe: &Path) -> String {
    // A real exe path on Windows can't contain a double quote, so wrapping is enough;
    // we never build a shell command line from this.
    format!("\"{}\"", exe.display())
}

/// Turn autostart on or off for the given exe. Returns whether the registry change
/// succeeded (false = left unchanged); the caller still persists the user's choice.
pub fn set_enabled(enabled: bool, exe: &Path) -> bool {
    crate::platform::set_run_at_startup(enabled, &run_value(exe))
}

/// The value to store and show after trying to apply a change: the requested value
/// when the OS write succeeded, otherwise the previous value (so a failed registry
/// write never leaves the toggle showing "on" with no Run entry behind it).
pub fn resolved_state(previous: bool, requested: bool, ok: bool) -> bool {
    if ok {
        requested
    } else {
        previous
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn quotes_a_path_with_spaces() {
        let v = run_value(Path::new(r"C:\Program Files\Tara\tara.exe"));
        assert_eq!(v, "\"C:\\Program Files\\Tara\\tara.exe\"");
        // The value is a single quoted token: exactly two quotes, both at the ends.
        assert!(v.starts_with('"') && v.ends_with('"'));
        assert_eq!(v.matches('"').count(), 2);
    }

    #[test]
    fn quotes_a_path_without_spaces_too() {
        // Always quoted, so the stored form is uniform and never re-split.
        let v = run_value(Path::new(r"C:\Tara\tara.exe"));
        assert_eq!(v, "\"C:\\Tara\\tara.exe\"");
    }

    #[test]
    fn resolved_state_keeps_previous_on_failure() {
        // Success: the requested value sticks.
        assert!(resolved_state(false, true, true));
        assert!(!resolved_state(true, false, true));
        // Failure: the toggle stays at the previous value, never the requested one.
        assert!(!resolved_state(false, true, false)); // asked on, write failed -> off
        assert!(resolved_state(true, false, false)); // asked off, write failed -> on
    }

    #[test]
    fn carries_no_extra_arguments() {
        // Guards the spec rule: the Run value is the path only, no flags appended.
        let v = run_value(Path::new(r"C:\x\tara.exe"));
        let inner = v.trim_matches('"');
        assert!(!inner.contains("--"));
        assert!(inner.to_ascii_lowercase().ends_with("tara.exe"));
    }
}
