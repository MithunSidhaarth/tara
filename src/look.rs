//! The looks: token sets behind the Theme picker, from the Designer's "Ten looks"
//! (docs/upgrade/design/tara/v3/looks-data.js and slint-tokens.md in the Aki repo).
//!
//! A fixed look replaces the clock-following frosted material with a flat glass gradient
//! (g1 -> g2 -> g3), so its contrast does not depend on the wallpaper and the tests below
//! can prove it. Geometry is the same in every look: only colour, radius, font and glow
//! change. Not drawn yet: `glow` and the per-look fonts.
//!
//! Every colour is 0xRRGGBB. Alpha-bearing tokens (rim, edge, bloom, track, chip) are
//! (rgb, alpha) so the eventual Slint layer can build the brush. `inactive` is exempt
//! from AA by design (spec line 119). Don't change a colour here without re-running the
//! test — the Designer's numbers and these must agree.

// Some tokens (glow, fonts, dim, inactive, edge) have no consumer in the UI yet.
#![allow(dead_code)]

/// One look's tokens. Mirrors the Slint `Look` struct in spec §1 (kept in step when the
/// Slint global is added). Lengths are logical px; fonts are family-name strings.
#[derive(Clone, Debug)]
pub struct Look {
    pub name: &'static str,
    pub blurb: &'static str,     // one line under the picker
    pub sky: [(u32, f32); 3],    // picker preview: wallpaper gradient (colour, stop), top to bottom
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
    /// Settings panel headings, labels and buttons. Sentences and look names stay Geist.
    pub label_font: &'static str,
    /// Settings header drawn as a terminal prompt; empty = the plain "Settings" title.
    pub prompt: &'static str,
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
    blurb: "Soft morning glass that follows the clock.",
    sky: [(0x3d63b8, 0.0), (0x7da0d8, 0.55), (0xf1c7a6, 1.0)],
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
    label_font: GEIST,
    prompt: "",
};

pub const EMBER: Look = Look {
    name: "Ember",
    blurb: "Red glass on black.",
    sky: [(0x000000, 0.0), (0x000000, 0.5), (0x000000, 1.0)],
    light: false,
    g1: 0x47160f,
    g2: 0x2a0c09,
    g3: 0x1a0706,
    rim: (0xff3524, 0.55),
    edge: (0xffaa96, 0.35),
    bloom: (0xff3524, 0.12),
    text: 0xffece6,
    text_2: 0xe4aea3,
    dim: 0xc48a80,
    inactive: 0xa56b60,
    accent: 0xff3524,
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
    label_font: GEIST_MONO,
    prompt: "tara@os ~ %",
};

pub const TERMINAL: Look = Look {
    name: "Terminal",
    blurb: "Green phosphor, for people who like it.",
    sky: [(0x000000, 0.0), (0x000000, 0.5), (0x000000, 1.0)],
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
    label_font: GEIST_MONO,
    prompt: "",
};

// Two more looks, per the polish spec (§6.1 "Ten looks", values from
// docs/upgrade/design/tara/v3/looks-data.js). Now selectable: wired into by_name/name_of
// (picker slots 4 and 5) and the Theme Seg row. Both are dark (light:0), standard 26/12.
pub const MIDNIGHT: Look = Look {
    name: "Midnight",
    blurb: "Deep blue and calm. Easy at night.",
    sky: [(0x0b1430, 0.0), (0x1c2f63, 0.60), (0x33508f, 1.0)],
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
    label_font: GEIST,
    prompt: "",
};

pub const FOREST: Look = Look {
    name: "Forest",
    blurb: "Deep green and quiet.",
    sky: [(0x10261a, 0.0), (0x2a5a3e, 0.60), (0x6e9a6a, 1.0)],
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
    label_font: GEIST,
    prompt: "",
};

// The last five of the Designer's ten. Values from looks-data.js, except the Month ticket
// (paper, paper2, ink), which that file does not define: those follow the same recipe as the
// earlier looks (a pale tint of the hue, with the darkest glass stop as ink).
pub const HARBOR: Look = Look {
    name: "Harbor",
    blurb: "Sea blue with a warm gold touch.",
    sky: [(0x0a2234, 0.0), (0x1c5a7c, 0.55), (0xe9b97a, 1.0)],
    light: false,
    g1: 0x163e55,
    g2: 0x0f2c40,
    g3: 0x091d2c,
    rim: (0x96cdeb, 0.38),
    edge: (0xc8e6f5, 0.26),
    bloom: (0xffc857, 0.08),
    text: 0xeef8ff,
    text_2: 0xc0dcec,
    dim: 0x9cc0d6,
    inactive: 0x6f93aa,
    accent: 0xffc857,
    accent_small: 0xffd37a,
    on_accent: 0x091d2c,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0xe2eef5,
    paper2: 0xcde0eb,
    ink: 0x091d2c,
    panel_radius: 26.0,
    cell_radius: 12.0,
    glow: true,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
    label_font: GEIST,
    prompt: "",
};

pub const SUNSET: Look = Look {
    name: "Sunset",
    blurb: "Warm amber and brown.",
    sky: [(0x3a1f3a, 0.0), (0xb5563a, 0.55), (0xf4b070, 1.0)],
    light: false,
    g1: 0x4a2b1c,
    g2: 0x331d13,
    g3: 0x21120b,
    rim: (0xffbe78, 0.42),
    edge: (0xffdcb4, 0.30),
    bloom: (0xffa63d, 0.10),
    text: 0xfff1e4,
    text_2: 0xecceb6,
    dim: 0xcfae95,
    inactive: 0xa08068,
    accent: 0xffa63d,
    accent_small: 0xffb862,
    on_accent: 0x21120b,
    track: (0x000000, 0.38),
    chip: (0x000000, 0.28),
    paper: 0xf6e7d8,
    paper2: 0xead3bd,
    ink: 0x21120b,
    panel_radius: 26.0,
    cell_radius: 12.0,
    glow: true,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
    label_font: GEIST,
    prompt: "",
};

pub const GRAPHITE: Look = Look {
    name: "Graphite",
    blurb: "Neutral grey. Goes with anything.",
    sky: [(0x2a2c30, 0.0), (0x4a4d54, 0.60), (0x7a7e86, 1.0)],
    light: false,
    g1: 0x34363b,
    g2: 0x26282c,
    g3: 0x1a1b1e,
    rim: (0xffffff, 0.26),
    edge: (0xffffff, 0.22),
    bloom: (0xffffff, 0.05),
    text: 0xf4f5f7,
    text_2: 0xcfd2d8,
    dim: 0xaeb2ba,
    inactive: 0x82868e,
    accent: 0xf2f3f5,
    accent_small: 0xffffff,
    on_accent: 0x1a1b1e,
    track: (0x000000, 0.40),
    chip: (0x000000, 0.28),
    paper: 0xe8e9ec,
    paper2: 0xd5d7dc,
    ink: 0x1a1b1e,
    panel_radius: 18.0,
    cell_radius: 10.0,
    glow: false,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
    label_font: GEIST,
    prompt: "",
};

pub const PAPER: Look = Look {
    name: "Paper",
    blurb: "Clean and bright, like a notebook.",
    sky: [(0x9fb2c8, 0.0), (0xc9d2d8, 0.55), (0xe8dcc6, 1.0)],
    light: true,
    g1: 0xfbf7ee,
    g2: 0xf4ecdc,
    g3: 0xebe1ca,
    rim: (0x463214, 0.28),
    edge: (0xffffff, 0.90),
    bloom: (0x000000, 0.10),
    text: 0x1d1a14,
    text_2: 0x453e33,
    dim: 0x5f5748,
    inactive: 0x8a8170,
    accent: 0xc2410c,
    accent_small: 0x9a3208,
    on_accent: 0xfff8f0,
    track: (0x3c280a, 0.16),
    chip: (0x3c280a, 0.07),
    paper: 0xfffdf7,
    paper2: 0xe2d6bc,
    ink: 0x1d1a14,
    panel_radius: 22.0,
    cell_radius: 12.0,
    glow: false,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
    label_font: GEIST,
    prompt: "",
};

pub const CONTRAST: Look = Look {
    name: "High contrast",
    blurb: "Black and white with bright yellow. Easy to read.",
    sky: [(0x1a1a1a, 0.0), (0x2a2a2a, 0.5), (0x3a3a3a, 1.0)],
    light: false,
    g1: 0x000000,
    g2: 0x000000,
    g3: 0x000000,
    rim: (0xffffff, 0.95),
    edge: (0xffffff, 0.00),
    bloom: (0x000000, 0.00),
    text: 0xffffff,
    text_2: 0xffffff,
    dim: 0xe6e6e6,
    inactive: 0xa8a8a8,
    accent: 0xffe600,
    accent_small: 0xffe600,
    on_accent: 0x000000,
    track: (0xffffff, 0.28),
    chip: (0xffffff, 0.10),
    paper: 0xffffff,
    paper2: 0xd0d0d0,
    ink: 0x000000,
    panel_radius: 14.0,
    cell_radius: 8.0,
    glow: false,
    ui_font: GEIST,
    display_font: BRICOLAGE,
    mono_font: GEIST_MONO,
    label_font: GEIST,
    prompt: "",
};

/// Every look that can be saved, in picker order: (name saved in config.json, palette,
/// fixed?). The first ten are the picker's cells. "dawn-fixed" (Dawn as flat glass instead
/// of the clock-following sky) is not a cell: the picker shows it as Dawn with
/// "Same colours all day" on (ui/look-picker.slint relies on Dawn being 1 and this being 10).
/// Only Dawn is not fixed: it follows the clock. Saved names must never change, or a user's
/// choice would fall back to Dawn.
pub const PICKER: [(&str, &Look, bool); 11] = [
    ("ember", &EMBER, true),
    ("dawn", &DAWN, false),
    ("terminal", &TERMINAL, true),
    ("midnight", &MIDNIGHT, true),
    ("paper", &PAPER, true),
    ("forest", &FOREST, true),
    ("harbor", &HARBOR, true),
    ("sunset", &SUNSET, true),
    ("graphite", &GRAPHITE, true),
    ("contrast", &CONTRAST, true),
    ("dawn-fixed", &DAWN, true),
];

/// Title and one-line blurb shown in the picker for a saved name.
pub fn title(name: &str) -> (&'static str, &'static str) {
    if name == "dawn-fixed" {
        return ("Dawn Fixed", "The Dawn colours, the same all day.");
    }
    let lk = by_name(name).1;
    (lk.name, lk.blurb)
}

impl Look {
    /// Weight of an unselected label: Geist Mono has no 500.
    pub fn label_weight(&self) -> i32 {
        if self.label_font == GEIST_MONO { 400 } else { 500 }
    }
    /// Settings tab text size: four mono labels only fit at 13.
    pub fn tab_size(&self) -> f32 {
        if self.label_font == GEIST_MONO { 13.0 } else { 14.0 }
    }
    /// Settings panel fills (v6 spec section 9), drawn over the glass: selected cell or
    /// segment, hover, and hairline.
    pub fn sel(&self) -> (u32, f64) {
        if self.light { (0xffffff, 0.75) } else { (0xffffff, 0.16) }
    }
    /// Selected look cell: darker than the pane, so the accent ring also shows on the frost
    /// of dynamic Dawn over a bright wallpaper (Designer).
    pub fn cell_sel(&self) -> (u32, f64) {
        if self.light { self.sel() } else { (0x000000, 0.22) }
    }
    pub fn hov(&self) -> (u32, f64) {
        if self.light { (0x3c280a, 0.08) } else { (0xffffff, 0.08) }
    }
    pub fn line(&self) -> (u32, f64) {
        if self.light { (0x3c280a, 0.22) } else { (0xffffff, 0.16) }
    }
}

/// Dawn's place in PICKER, used for anything unknown.
const FALLBACK: usize = 1;

/// Saved name -> (picker index, the look, fixed?). An unknown name is dynamic Dawn.
pub fn by_name(name: &str) -> (i32, &'static Look, bool) {
    let i = PICKER.iter().position(|p| p.0 == name).unwrap_or(FALLBACK);
    (i as i32, PICKER[i].1, PICKER[i].2)
}

/// Picker index -> the name to save. Out of range is dynamic Dawn.
pub fn name_of(index: i32) -> &'static str {
    usize::try_from(index).ok().and_then(|i| PICKER.get(i)).map_or(PICKER[FALLBACK].0, |p| p.0)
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

    /// Text pairs reach 4.5:1 and graphics 3:1 on every glass stop, bare and with the chip
    /// fill. All three stops are checked because the worst one differs: the lightest for
    /// light text, the darkest for Paper's ink. `inactive` is exempt by design.
    #[test]
    fn every_look_meets_aa() {
        for (_, look, _) in PICKER {
            for g in [look.g1, look.g2, look.g3] {
                for (label, fg, min) in [
                    ("text", look.text, 4.5),
                    ("text-2", look.text_2, 4.5),
                    ("dim", look.dim, 4.5),
                    ("accent-small", look.accent_small, 4.5),
                    ("accent", look.accent, 3.0),
                ] {
                    let c = ratio(fg, g).min(ratio_chip(fg, g, look.chip));
                    assert!(c >= min, "{} {label} {c:.2} < {min}:1 on {g:06x}", look.name);
                }
            }
            let co = ratio(look.on_accent, look.accent);
            assert!(co >= 4.5, "{} on-accent {co:.2} < 4.5:1", look.name);
            let cp = ratio(look.ink, look.paper);
            assert!(cp >= 4.5, "{} ink-on-paper {cp:.2} < 4.5:1", look.name);
        }
    }

    /// What the UI really draws on panes: Theme.text/muted also sit on the hover and
    /// selected washes (white, or ink on a light look), and the widgets use
    /// their own ink or white at .80 (src/contrast.rs).
    #[test]
    fn text_survives_washes_and_widget_ink() {
        for (_, look, _) in PICKER {
            let wash = if look.light { look.text } else { 0xffffff };
            for g in [look.g1, look.g2, look.g3] {
                // Selected segment (Seg, LookSeg): the wash fades .33 -> .13 down the button and
                // the label is centred, so its letters start 30% down, where the wash is .27.
                let sel = over(rgb(g), rgb(wash), (85.0 - 0.3 * 51.0) / 255.0);
                let c = contrast(rgb(look.text), sel);
                assert!(c >= 4.5, "{} text {c:.2} on the selected wash", look.name);
                // input and row fills, .08: muted text too
                let row = over(rgb(g), rgb(wash), 0x14 as f64 / 255.0);
                let c = contrast(rgb(look.text_2), row);
                assert!(c >= 4.5, "{} text-2 {c:.2} on the row wash", look.name);
            }
            let c = if look.light {
                crate::contrast::fg2_contrast_light(look.g3)
            } else {
                crate::contrast::fg2_contrast_dark(look.g1)
            };
            assert!(c >= 4.5, "{} widget muted text {c:.2}", look.name);
        }
    }

    /// Low-state red is visible on the bar it fills (caps from ui/widgets.slint).
    #[test]
    fn low_red_shows_on_the_bar() {
        assert!(ratio(WARN_DARK, 0x2a2724) >= 3.0);
        assert!(ratio(WARN_LIGHT, 0xd7cdba) >= 3.0);
    }

    /// The settings panel's fills and accents on glass (v6 spec section 8).
    #[test]
    fn settings_panel_tokens_meet_aa() {
        for (_, look, _) in PICKER {
            let on = |bg, t: (u32, f64)| over(bg, rgb(t.0), t.1);
            for g in [look.g1, look.g2, look.g3].map(rgb) {
                let track = on(g, look.chip);
                for (label, fg, bg, min) in [
                    ("name on selected cell", look.text, on(g, look.cell_sel()), 4.5),
                    ("name on hover cell", look.text, on(g, look.hov()), 4.5),
                    ("text on selected segment", look.text, on(track, look.sel()), 4.5),
                    ("text on hover segment", look.text, on(track, look.hov()), 4.5),
                    ("helper on hover row", look.text_2, on(track, look.sel()), 4.5),
                    ("ring on selected cell", look.accent_small, on(g, look.cell_sel()), 3.0),
                    ("bar on selected segment", look.accent_small, on(track, look.sel()), 3.0),
                    ("switch track on glass", look.accent, g, 3.0),
                ] {
                    let c = contrast(rgb(fg), bg);
                    assert!(c >= min, "{} {label} {c:.2} < {min}:1", look.name);
                }
            }
        }
    }

    /// Dynamic Dawn's pane is see-through frost, not flat glass, so check it over the worst
    /// wallpaper (white). Text there is white. The picker starts about 150px down a panel
    /// at most 704px tall, where the top light has faded from .10 to .045.
    #[test]
    fn settings_panel_reads_on_dynamic_dawn() {
        use crate::contrast::{frost_on_white, TINT_DAWN, TINT_DAY, TINT_DUSK, TINT_NIGHT};
        let white = rgb(0xffffff);
        for tint in [TINT_DAWN, TINT_DAY, TINT_DUSK, TINT_NIGHT] {
            let top = frost_on_white(tint, 0.10);
            let body = frost_on_white(tint, 0.045);
            let sel = over(body, rgb(DAWN.cell_sel().0), DAWN.cell_sel().1);
            for (label, c, min) in [
                ("tab bar", contrast(rgb(DAWN.accent_small), top), 3.0),
                ("ring", contrast(rgb(DAWN.accent_small), body), 3.0),
                ("ring on selected cell", contrast(rgb(DAWN.accent_small), sel), 3.0),
                ("switch track", contrast(rgb(DAWN.accent), body), 3.0),
                ("name on selected cell", contrast(white, sel), 4.5),
            ] {
                assert!(c >= min, "{label} {c:.2} < {min}:1 over tint {tint:06x}");
            }
        }
    }

    #[test]
    fn picker_has_the_ten_looks_and_names_round_trip() {
        for (i, p) in PICKER.iter().enumerate() {
            assert_eq!(name_of(i as i32), p.0);
            let (idx, lk, fixed) = by_name(p.0);
            assert_eq!((idx, lk.name, fixed), (i as i32, p.1.name, p.2));
        }
        let cells: Vec<_> = PICKER[..10].iter().map(|p| title(p.0).0).collect();
        assert_eq!(
            cells,
            ["Ember", "Dawn", "Terminal", "Midnight", "Paper",
             "Forest", "Harbor", "Sunset", "Graphite", "High contrast"]
        );
        assert_eq!((name_of(1), name_of(10)), ("dawn", "dawn-fixed")); // used in look-picker.slint
        assert_eq!(title("dawn-fixed").0, "Dawn Fixed");
        // Dawn is the only look that follows the clock; Paper is the only light one.
        assert_eq!(PICKER.iter().filter(|p| !p.2).count(), 1);
        assert!(PICKER.iter().all(|p| p.1.light == (p.0 == "paper")));
    }

    #[test]
    fn unknown_names_and_indexes_are_dynamic_dawn() {
        for bad in ["nope", "", "Paper"] {
            let (i, lk, fixed) = by_name(bad);
            assert_eq!((i, lk.name, fixed), (1, "Dawn", false));
        }
        assert_eq!(name_of(-1), "dawn");
        assert_eq!(name_of(99), "dawn");
    }
}
