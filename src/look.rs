//! Fixed "looks" — Dawn (default), Ember and Terminal — the token sets behind the
//! later-version Look picker (docs/upgrade/design/tara/v3/slint-tokens.md §1–2, the
//! mocks Reviewer 1 passed).
//!
//! FOUNDATION ONLY (CEO call, 2027-01-01): this module is the token DATA plus an AA
//! contrast proof. It is NOT wired into the render path yet — the picker and the Slint
//! `Look` global come next, once the data is trusted. A fixed look replaces the
//! clock-following frosted material with a flat glass gradient (g1→g2→g3) and a fixed
//! backdrop, so a look's worst-case contrast is a plain text colour over its lightest
//! glass stop — exactly what the Designer's own tool (_tools/tara-looks-contrast.mjs)
//! computes, and what the test below re-checks in Rust.
//!
//! Every colour is 0xRRGGBB. Alpha-bearing tokens (rim, edge, bloom, track, chip) are
//! (rgb, alpha) so the eventual Slint layer can build the brush. `inactive` is exempt
//! from AA by design (spec line 119). Don't change a colour here without re-running the
//! test — the Designer's numbers and these must agree.

// The full token set is the deliverable; most fields have no consumer until the picker
// is wired, so silence dead-code until then (removed when the Slint Look global lands).
#![allow(dead_code)]

/// One look's tokens. Mirrors the Slint `Look` struct in spec §1 (kept in step when the
/// Slint global is added). Lengths are logical px; fonts are family-name strings.
#[derive(Clone, Debug)]
pub struct Look {
    pub name: &'static str,
    pub light: bool, // light panes with ink text (Paper); false = dark glass
    // panel glass gradient (160°): g1 at 0% (lightest), g2 at 55%, g3 at 100% (darkest)
    pub g1: u32,
    pub g2: u32,
    pub g3: u32,
    pub rim: (u32, f64),   // 1.5px inside border
    pub edge: (u32, f64),  // 1px top highlight
    pub bloom: (u32, f64), // outer glow (drop-shadow, blur 34, no offset)
    pub text: u32,
    pub text_2: u32,
    pub dim: u32,
    pub inactive: u32, // exempt from AA
    pub accent: u32,       // graphics, numerals ≥24px, bars, caret
    pub accent_small: u32, // small text on glass
    pub on_accent: u32,    // text on an accent fill
    pub track: (u32, f64), // empty bar / pill track
    pub chip: (u32, f64),  // calendar cells, nav keys, rows
    // Month ticket (the little tear-off card). `paper` is the card, `paper2` its peeking
    // pad edge, `ink` the text on it. In Dawn it's a bone card with dark ink; Terminal
    // inverts it (dark card, phosphor ink). ink-on-paper is AA-checked.
    pub paper: u32,
    pub paper2: u32,
    pub ink: u32,
    pub panel_radius: f32,
    pub cell_radius: f32,
    pub glow: bool, // accent glow on numerals / today / keys
    pub ui_font: &'static str,
    pub display_font: &'static str,
    pub mono_font: &'static str,
}

/// The display family name of the baked condensed Bricolage face Tara ships (see
/// ui/widgets.slint). Geist Mono is NOT bundled yet — Terminal needs it added before it
/// can render; the string is recorded here so the picker wiring + font import are a
/// single follow-up.
const BRICOLAGE: &str = "Bricolage Grotesque 96pt ExtraBold";
const GEIST: &str = "Geist";
const GEIST_MONO: &str = "Geist Mono";

/// "Running low" red for the battery, disk and limit bars. It carries meaning, so it is
/// the same in every look and never the accent (polish-spec 6.4).
pub const WARN_DARK: u32 = 0xff3d12;
pub const WARN_LIGHT: u32 = 0xb3261e;

pub const DAWN: Look = Look {
    name: "Dawn",
    light: false,
    g1: 0x3b3040,
    g2: 0x2b2434,
    g3: 0x1f1a26,
    rim: (0xffd6c4, 0.42),
    edge: (0xffe6dc, 0.30),
    bloom: (0xff9e7a, 0.10),
    text: 0xfff4ee,
    text_2: 0xe9d6d2,
    dim: 0xcdb7b6,
    inactive: 0x9d8a92,
    accent: 0xff9e7a,
    accent_small: 0xffb396,
    on_accent: 0x1f1218,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0xece5d4,
    paper2: 0xd6cdb8,
    ink: 0x14161b,
    panel_radius: 26.0,
    cell_radius: 12.0,
    glow: true,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
};

pub const EMBER: Look = Look {
    name: "Ember",
    light: false,
    g1: 0x47160f,
    g2: 0x2a0c09,
    g3: 0x1a0706,
    rim: (0xff4a2e, 0.55),
    edge: (0xffaa96, 0.35),
    bloom: (0xff3d12, 0.10),
    text: 0xffece6,
    text_2: 0xe4aea3,
    dim: 0xc48a80,
    inactive: 0xa56b60,
    accent: 0xff4a2e,
    accent_small: 0xff6a4d,
    on_accent: 0x1a0706,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0xf3ddd2,
    paper2: 0xe6c6b8,
    ink: 0x2a0c09,
    panel_radius: 26.0,
    cell_radius: 12.0,
    glow: true,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
};

pub const TERMINAL: Look = Look {
    name: "Terminal",
    light: false,
    g1: 0x0d1c12,
    g2: 0x08130c,
    g3: 0x050b07,
    rim: (0x7dff9a, 0.45),
    edge: (0xc8f5cf, 0.22),
    bloom: (0x7dff9a, 0.08),
    text: 0xc8f5cf,
    text_2: 0x8fcf9d,
    dim: 0x7bb88a,
    inactive: 0x4f8a5f,
    accent: 0x7dff9a,
    accent_small: 0x7dff9a,
    on_accent: 0x050b07,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0x0d1c12,
    paper2: 0x081409,
    ink: 0x7dff9a,
    panel_radius: 10.0,
    cell_radius: 3.0,
    glow: true,
    // Terminal is all mono; Geist Mono is not bundled yet (follow-up with the picker).
    ui_font: GEIST_MONO,
    display_font: GEIST_MONO,
    mono_font: GEIST_MONO,
};

// Two more looks, per the polish spec (§6.1 "Ten looks", values from
// docs/upgrade/design/tara/v3/looks-data.js). Now selectable: wired into by_name/name_of
// (picker slots 4 and 5) and the Theme Seg row. Both are dark (light:0), standard 26/12.
pub const MIDNIGHT: Look = Look {
    name: "Midnight",
    light: false,
    g1: 0x1f2b4a,
    g2: 0x151f38,
    g3: 0x0d1428,
    rim: (0x8cb4ff, 0.40),
    edge: (0xbed7ff, 0.28),
    bloom: (0x6ea8ff, 0.10),
    text: 0xeef3ff,
    text_2: 0xc3d0ee,
    dim: 0xa3b4d8,
    inactive: 0x7385ad,
    accent: 0x6ea8ff,
    accent_small: 0x8fbcff,
    on_accent: 0x0d1428,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0xe3eaf6,
    paper2: 0xcfdaee,
    ink: 0x0d1428,
    panel_radius: 26.0,
    cell_radius: 12.0,
    glow: true,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
};

pub const FOREST: Look = Look {
    name: "Forest",
    light: false,
    g1: 0x1d3a29,
    g2: 0x132a1d,
    g3: 0x0b1b12,
    rim: (0x78dca0, 0.38),
    edge: (0xbef5d2, 0.26),
    bloom: (0x5fd38d, 0.09),
    text: 0xecfbf1,
    text_2: 0xbfe0cb,
    dim: 0x9cc5ab,
    inactive: 0x6e957d,
    accent: 0x5fd38d,
    accent_small: 0x7be0a3,
    on_accent: 0x0b1b12,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0xe4f0e8,
    paper2: 0xd2e6d9,
    ink: 0x0b1b12,
    panel_radius: 26.0,
    cell_radius: 12.0,
    glow: true,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
};

/// The distinct token palettes this version ships, Dawn first (the default). "Dawn
/// Fixed" is NOT a separate entry here: it is the Dawn palette rendered as a flat glass
/// instead of the clock-following sky, so it shares DAWN's tokens and AA proof. Midnight
/// and Forest are the two extra fixed looks (picker slots 4 and 5).
pub const LOOKS: [&Look; 5] = [&DAWN, &EMBER, &TERMINAL, &MIDNIGHT, &FOREST];

/// Map a stored look name to (picker index, the Look, is-it-a-fixed-look).
/// Picker order: 0 Dawn (dynamic, clock-following — NOT fixed), 1 Dawn Fixed (Dawn's
/// palette as a flat glass), 2 Ember, 3 Terminal, 4 Midnight, 5 Forest. Every look but
/// dynamic Dawn is fixed. An unknown name falls back to dynamic Dawn.
pub fn by_name(name: &str) -> (i32, &'static Look, bool) {
    match name {
        "dawn-fixed" => (1, &DAWN, true),
        "ember" => (2, &EMBER, true),
        "terminal" => (3, &TERMINAL, true),
        "midnight" => (4, &MIDNIGHT, true),
        "forest" => (5, &FOREST, true),
        _ => (0, &DAWN, false),
    }
}

/// The stored name for a picker index (0 Dawn, 1 Dawn Fixed, 2 Ember, 3 Terminal,
/// 4 Midnight, 5 Forest).
pub fn name_of(index: i32) -> &'static str {
    match index {
        1 => "dawn-fixed",
        2 => "ember",
        3 => "terminal",
        4 => "midnight",
        5 => "forest",
        _ => "dawn",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{contrast, over, rgb};

    /// Contrast of opaque `fg` over glass stop `bg` (0xRRGGBB).
    fn ratio(fg: u32, bg: u32) -> f64 {
        contrast(rgb(fg), rgb(bg))
    }

    /// Contrast of opaque `fg` over (chip over glass stop) — the cell case.
    fn ratio_chip(fg: u32, bg: u32, chip: (u32, f64)) -> f64 {
        let cell = over(rgb(bg), rgb(chip.0), chip.1);
        contrast(rgb(fg), cell)
    }

    /// Every look (all dark, light text) keeps its text pairs at AA and graphics at 3:1,
    /// taken at the worst point — light text's lowest contrast is over the LIGHTEST glass
    /// stop (g1); the chip fill only darkens, so it can't make a passing pair fail. The
    /// `inactive` colour is exempt by design and not checked.
    #[test]
    fn every_look_meets_aa() {
        for look in LOOKS {
            // body text, over bare glass (headers/captions sit on the pane)
            for (label, fg) in [("text", look.text), ("text-2", look.text_2), ("dim", look.dim)] {
                let c = ratio(fg, look.g1);
                assert!(c >= 4.5, "{} {label} {c:.2} < 4.5:1 over g1", look.name);
                // and in a cell (chip over glass) — must also hold
                let cc = ratio_chip(fg, look.g1, look.chip);
                assert!(cc >= 4.5, "{} {label} {cc:.2} < 4.5:1 in a cell", look.name);
            }
            // small accent text: AA
            let cs = ratio(look.accent_small, look.g1);
            assert!(cs >= 4.5, "{} accent-small {cs:.2} < 4.5:1 over g1", look.name);
            // accent graphics / big numerals: 3:1
            let ca = ratio(look.accent, look.g1);
            assert!(ca >= 3.0, "{} accent graphic {ca:.2} < 3:1 over g1", look.name);
            // text on an accent fill (the "today" pill, key caps): AA
            let co = ratio(look.on_accent, look.accent);
            assert!(co >= 4.5, "{} on-accent {co:.2} < 4.5:1 on the accent fill", look.name);
            // Month ticket: ink on paper (Dawn bone-on-ink; Terminal's inverted phosphor): AA
            let cp = ratio(look.ink, look.paper);
            assert!(cp >= 4.5, "{} ink-on-paper {cp:.2} < 4.5:1", look.name);
        }
    }

    #[test]
    fn dawn_is_the_default_and_first() {
        assert_eq!(LOOKS[0].name, "Dawn");
        // Dawn, Ember, Terminal shipped + Midnight, Forest prepared (data only).
        assert_eq!(LOOKS.len(), 5);
    }

    #[test]
    fn picker_index_round_trips_and_only_dynamic_dawn_is_unfixed() {
        // name_of(i) -> by_name -> same index, for every picker slot (0..=5).
        for i in 0..6 {
            let (idx, _, _) = by_name(name_of(i));
            assert_eq!(idx, i, "index {i} did not round-trip");
        }
        // Dawn (0) is the only dynamic look; every other slot is a fixed look.
        assert!(!by_name("dawn").2, "dynamic Dawn must not be fixed");
        assert!(by_name("dawn-fixed").2, "Dawn Fixed must be fixed");
        assert!(by_name("ember").2 && by_name("terminal").2);
        assert!(by_name("midnight").2 && by_name("forest").2);
        // Midnight/Forest map to their own palettes.
        assert_eq!(by_name("midnight").1.name, "Midnight");
        assert_eq!(by_name("forest").1.name, "Forest");
        // Dawn Fixed shares Dawn's palette (same AA proof, no new tokens).
        assert_eq!(by_name("dawn-fixed").1.name, "Dawn");
        // An unknown name falls back to dynamic Dawn.
        let (idx, lk, fixed) = by_name("nope");
        assert_eq!((idx, lk.name, fixed), (0, "Dawn", false));
    }
}
