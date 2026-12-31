//! Browser hand-off. When Enter hits the search box and no app matched, the typed
//! text leaves Tara for a browser — but only ever as DATA, never as a command line.
//!
//! Security bar (docs/research/tara-handoff-api-notes.md + tara-aki-handoff-tests.md):
//!   * No shell, ever: `std::process::Command` with the browser's verified absolute
//!     `.exe` and ONE `.arg()` per argument (no `cmd`/`start`/`powershell`, no
//!     `format!` into a single string, no `raw_arg`). With no shell a URL is data;
//!     the only parser left is the browser's own, so the input must never be able to
//!     start with `-` and be read as a flag.
//!   * Only `http`/`https` is opened. Every other scheme, and every local/UNC path,
//!     is refused outright — not opened and not even web-searched.
//!   * Nothing typed is logged or stored.
//!
//! `decide()` is a pure function so the hostile cases are unit-tested without ever
//! spawning a process; `perform()` is the thin impure shell that spawns.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Cap on any typed input we act on (matches the research note's suggestion).
const MAX_LEN: usize = 2048;

/// Privacy-respecting default engine for the "no browser configured yet" fallback.
const SEARCH_URL_PREFIX: &str = "https://duckduckgo.com/?q=";

/// Extensions we never treat as a search term: a bare "calc.exe" must not look like
/// something to run, so it is refused rather than searched. (".com" is deliberately
/// absent — it collides with domains like "example.com", and the hand-off never runs
/// a path anyway, so the only effect would be wrongly refusing common domains.)
const EXE_EXTS: [&str; 7] = [".exe", ".bat", ".cmd", ".scr", ".msi", ".ps1", ".lnk"];

/// What Tara decided to do with an Enter on the search box. Pure and testable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Handoff {
    /// A clean http/https URL, to open as a URL.
    OpenUrl(String),
    /// A cleaned search term, to hand to the browser's search.
    Search(String),
    /// Nothing safe to do — no process is started.
    Refuse,
}

/// Decide what (if anything) to do with typed text. Order matters: a real URL wins,
/// then anything scheme- or path-shaped is refused, then a bare executable name is
/// refused, and only plain text becomes a search.
pub fn decide(input: &str) -> Handoff {
    let s = input.trim();
    if s.is_empty() {
        return Handoff::Refuse;
    }
    if let Some(url) = safe_http_url(s) {
        return Handoff::OpenUrl(url);
    }
    // A non-http(s) URI (javascript:, data:, file:, about:, chrome:, ms-settings: …)
    // or a Windows/UNC path is refused: never opened, never searched.
    if looks_like_uri(s) || looks_like_path(s) {
        return Handoff::Refuse;
    }
    // A bare "something.exe" is a would-be launch, not a search.
    if looks_like_executable(s) {
        return Handoff::Refuse;
    }
    match safe_search_term(s) {
        Some(term) => Handoff::Search(term),
        None => Handoff::Refuse,
    }
}

/// Accept only a clean http/https URL and return it unchanged, so it still begins
/// with 'h' and can never be read by the browser as a flag. Everything else -> None.
pub fn safe_http_url(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.len() > MAX_LEN {
        return None;
    }
    // A space, quote, backslash or control char could split the command line or hide
    // a second argument; reject rather than try to escape it.
    if s.chars().any(|c| c.is_control() || c == '"' || c == '\\' || c == ' ') {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    // Need a host; reject userinfo ("user:pass@" / "host@evil") so the visible host
    // is always the real host.
    if host.is_empty() || host.contains('@') {
        return None;
    }
    Some(s.to_string())
}

/// A search term for the browser's `-search`. Spaces and symbols are fine (one argv
/// entry, no shell), but it must carry no control chars, must not be read as a flag
/// (leading '-' stripped), and must hold at least one alphanumeric char so a lone
/// quote or stray punctuation doesn't launch a browser. -> None if nothing usable.
pub fn safe_search_term(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || s.len() > MAX_LEN {
        return None;
    }
    if s.chars().any(|c| c.is_control()) {
        return None;
    }
    // Strip leading dashes so Aki can't read the term as a flag, then re-trim.
    let term = s.trim_start_matches('-').trim();
    if term.is_empty() || !term.chars().any(|c| c.is_alphanumeric()) {
        return None;
    }
    Some(term.to_string())
}

/// Resolve a configured browser path to an absolute, existing `.exe`. Rejects a
/// missing file, a folder, and any non-`.exe` (so a `.bat`/`.cmd`/`.lnk` can never
/// be launched). None on any failure.
pub fn verified_exe(p: &Path) -> Option<PathBuf> {
    let p = p.canonicalize().ok()?;
    (p.is_file()
        && p.extension()
            .map_or(false, |e| e.eq_ignore_ascii_case("exe")))
    .then_some(p)
}

/// True if the input is shaped like a URI with a scheme (`scheme:` where the scheme
/// is ALPHA *(ALPHA / DIGIT / "+" / "-" / ".") and the part after ':' does not start
/// with a space). "javascript:alert", "file:///x", "C:\\x", "ms-settings:" match;
/// "rust: the book" (space after colon) does not.
fn looks_like_uri(s: &str) -> bool {
    let b = s.as_bytes();
    if b.first().map_or(true, |c| !c.is_ascii_alphabetic()) {
        return false;
    }
    for (i, &c) in b.iter().enumerate() {
        if c == b':' {
            return i >= 1 && b.get(i + 1).map_or(true, |&n| n != b' ');
        }
        if !(c.is_ascii_alphanumeric() || c == b'+' || c == b'-' || c == b'.') {
            return false;
        }
    }
    false
}

/// True for a UNC path (`\\server` or `//server`): never a thing to open or search.
fn looks_like_path(s: &str) -> bool {
    s.starts_with("\\\\") || s.starts_with("//")
}

/// True for a bare single-token executable/script name ("calc.exe"). A phrase with
/// spaces ("edit an exe") is a search, not an executable.
fn looks_like_executable(s: &str) -> bool {
    if s.chars().any(char::is_whitespace) {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    EXE_EXTS.iter().any(|e| lower.ends_with(e))
}

/// Percent-encode a search term for the fallback search URL (RFC 3986 unreserved set
/// passes through; everything else as %XX of its UTF-8 bytes).
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The fallback search URL (DuckDuckGo). Always https. Used when no browser is
/// configured, and as the search argument for non-Firefox browsers (which have no
/// portable `-search` flag).
pub fn search_url(term: &str) -> String {
    format!("{SEARCH_URL_PREFIX}{}", percent_encode(term))
}

/// True if the browser exe is a Firefox-family browser (Aki included). Only these
/// understand the Mozilla CLI flags `-new-tab` and `-search`; Chrome/Edge and others
/// would mishandle them, so they get a plain URL instead. Matched on the exe's file
/// stem (lowercased), e.g. `firefox.exe` -> `firefox`.
fn is_gecko_family(exe: &Path) -> bool {
    const GECKO: [&str; 9] = [
        "aki", "firefox", "librewolf", "waterfox", "floorp", "zen", "palemoon",
        "basilisk", "icecat",
    ];
    exe.file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|s| GECKO.contains(&s.as_str()))
}

/// Act on typed text. `browser` is the user's chosen browser exe (set by the
/// first-use chooser); when it is absent or invalid, fall back to the OS default
/// browser via the platform layer — still only ever with a validated https URL.
pub fn perform(input: &str, browser: Option<&Path>) {
    match decide(input) {
        Handoff::OpenUrl(url) => open_url(browser, &url),
        Handoff::Search(term) => open_search(browser, &term),
        Handoff::Refuse => {}
    }
}

fn open_url(browser: Option<&Path>, url: &str) {
    match browser.and_then(verified_exe) {
        // One .arg() each: the URL is a single argument, never part of a flag.
        Some(exe) => {
            let mut cmd = Command::new(&exe);
            // Firefox-family opens the URL in a new tab with `-new-tab`; Chrome/Edge
            // and others don't take that flag, so they get just the URL (which they
            // open in a new tab anyway).
            if is_gecko_family(&exe) {
                cmd.arg("-new-tab");
            }
            let _ = cmd.arg(url).spawn();
        }
        None => crate::platform::open_url_default(url),
    }
}

fn open_search(browser: Option<&Path>, term: &str) {
    match browser.and_then(verified_exe) {
        // Firefox-family understands `-search TERM` (uses the user's default engine).
        Some(exe) if is_gecko_family(&exe) => {
            let _ = Command::new(exe).arg("-search").arg(term).spawn();
        }
        // No portable search flag elsewhere: hand the browser a DuckDuckGo search URL
        // as a single data argument.
        Some(exe) => {
            let _ = Command::new(exe).arg(search_url(term)).spawn();
        }
        None => crate::platform::open_url_default(&search_url(term)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Allow cases ------------------------------------------------------------
    #[test]
    fn plain_https_and_http_open() {
        assert_eq!(
            decide("https://example.com/a?b=1&c=2"),
            Handoff::OpenUrl("https://example.com/a?b=1&c=2".into())
        ); // case 1: '&' stays in one argument
        assert_eq!(
            decide("http://example.com"),
            Handoff::OpenUrl("http://example.com".into())
        ); // case 2
    }

    #[test]
    fn percent_encoded_url_opens_untouched() {
        // case 6: already-encoded quote/space is just a URL; nothing extra opens.
        assert_eq!(
            decide("https://example.com/%22%20-new-window"),
            Handoff::OpenUrl("https://example.com/%22%20-new-window".into())
        );
    }

    #[test]
    fn unicode_url_and_search_survive() {
        // case 16: Unicode path stays in the URL; a Unicode search is a search.
        assert_eq!(
            decide("https://example.com/\u{0C95}\u{0CA8}\u{0CCD}\u{0CA8}\u{0CA1}"),
            Handoff::OpenUrl("https://example.com/\u{0C95}\u{0CA8}\u{0CCD}\u{0CA8}\u{0CA1}".into())
        );
        assert_eq!(
            decide("\u{0C95}\u{0CA8}\u{0CCD}\u{0CA8}\u{0CA1} \u{1F600}"),
            Handoff::Search("\u{0C95}\u{0CA8}\u{0CCD}\u{0CA8}\u{0CA1} \u{1F600}".into())
        );
    }

    #[test]
    fn shell_metacharacters_are_just_search_text() {
        // case 17: these reach the browser as literal text (one argv entry).
        match decide("cost $5 & up <v2> ;|^") {
            Handoff::Search(t) => assert!(t.contains('$') && t.contains('&') && t.contains('|')),
            other => panic!("expected Search, got {other:?}"),
        }
    }

    // Refusal cases (the blockers: 3,4,5,7,9,10,11,12) -----------------------
    #[test]
    fn leading_dash_never_becomes_a_flag() {
        // cases 3 & 4: text starting with '-' is stripped to a search term, never a flag.
        assert_eq!(
            decide("-new-window https://example.com"),
            Handoff::Search("new-window https://example.com".into())
        );
        assert_eq!(
            decide("--url https://evil.example"),
            Handoff::Search("url https://evil.example".into())
        );
        // A lone flag is stripped to its text, never kept as a flag: "-P" -> search
        // "P" (harmless; never launches a profile chooser). Pure dashes refuse.
        assert_eq!(decide("-P"), Handoff::Search("P".into()));
        assert_eq!(decide("---"), Handoff::Refuse);
    }

    #[test]
    fn embedded_quote_and_space_refused() {
        // case 5: the second URL must not open; a quote+space URL is refused.
        assert_eq!(
            decide("https://example.com\" -new-window \"https://evil.example"),
            Handoff::Refuse
        );
    }

    #[test]
    fn dangerous_schemes_refused() {
        // cases 7, 8, 10
        for s in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            " javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "about:config",
            "chrome://browser/content/",
            "view-source:https://x",
            "vbscript:msgbox",
        ] {
            assert_eq!(decide(s), Handoff::Refuse, "should refuse {s:?}");
        }
    }

    #[test]
    fn file_os_protocol_and_paths_refused() {
        // cases 9, 11, 12
        for s in [
            "file:///C:/Windows/System32/calc.exe",
            "file://server/share/x.exe",
            "ms-settings:",
            "ms-msdt:/id",
            "shell:AppsFolder\\x",
            "calc.exe",
            "C:\\Windows\\notepad.exe",
            "\\\\attacker\\share\\x",
            "//attacker/x",
        ] {
            assert_eq!(decide(s), Handoff::Refuse, "should refuse {s:?}");
        }
    }

    #[test]
    fn userinfo_url_refused() {
        // case 13: never open/show a URL carrying a password.
        assert_eq!(decide("https://user:pass@example.com"), Handoff::Refuse);
        assert_eq!(decide("https://example.com@evil.example"), Handoff::Refuse);
    }

    #[test]
    fn oversize_and_empty_and_control_refused() {
        // cases 14 & 15
        let huge = "a".repeat(100_000);
        assert_eq!(decide(&huge), Handoff::Refuse);
        assert_eq!(decide(&format!("https://example.com/{huge}")), Handoff::Refuse);
        assert_eq!(decide(""), Handoff::Refuse);
        assert_eq!(decide("   "), Handoff::Refuse);
        assert_eq!(decide("\""), Handoff::Refuse); // lone quote: no alphanumeric
        assert_eq!(decide("ab\0cd"), Handoff::Refuse); // embedded NUL
        assert_eq!(decide("line1\r\nline2"), Handoff::Refuse); // CR/LF
    }

    #[test]
    fn colon_in_a_phrase_is_still_a_search() {
        // "rust: the book" has a space after the colon, so it is NOT a URI scheme.
        assert_eq!(
            decide("rust: the book"),
            Handoff::Search("rust: the book".into())
        );
    }

    // Helpers ----------------------------------------------------------------
    #[test]
    fn search_url_is_https_and_encoded() {
        let u = search_url("a b&c");
        assert!(u.starts_with("https://"));
        assert_eq!(u, "https://duckduckgo.com/?q=a%20b%26c");
    }

    #[test]
    fn gecko_family_detection() {
        // Firefox-family (incl. Aki) -> Mozilla flags; others -> plain URL.
        for p in [
            r"C:\Program Files\Aki\aki.exe",
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            r"D:\LibreWolf\librewolf.exe",
            "/opt/firefox/firefox",
        ] {
            assert!(is_gecko_family(Path::new(p)), "{p} should be Gecko-family");
        }
        for p in [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\BraveSoftware\brave.exe",
        ] {
            assert!(!is_gecko_family(Path::new(p)), "{p} should NOT be Gecko-family");
        }
    }

    #[test]
    fn verified_exe_rejects_non_exe() {
        // A path that doesn't resolve returns None (no panic).
        assert!(verified_exe(Path::new("Z:\\no\\such\\browser.bat")).is_none());
    }
}
