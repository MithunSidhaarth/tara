//! Baked glass-pane stops + a WCAG contrast guard, so retuning the phase colours
//! can never silently drop the muted fg2 text below 4.5:1.
//!
//! BAKED ONLY (v1 decision, 2026-12-31): Tara ships baked glass panes for every
//! widget — no real backdrop-blur mode is exposed to users. So a pane's background
//! IS these stops (wallpaper-independent), not a composite of live content behind
//! it. That means contrast is fully determined by the baked stops + the muted text
//! alpha, with no blur term to model. A later real-blur mode on bright wallpapers
//! would need tint ≈ .75 or a scrim to pass AA — out of scope here until it exists.
//!
//! Dark stops are the per-phase table below (the host picks one by hour). The light
//! (bone-paper) gradient is baked into GlassPane in widgets.slint; its two stops are
//! mirrored here only so the test can guard them too.
//!
//! Values: Designer's final kit (docs/upgrade/design/tara/v3/kit.css, 2026-12-31).

/// (top/lighter stop, bottom stop) per phase, 0xRRGGBB. `pane_stops()` in main.rs
/// maps bg/hour to one of these.
pub const PANE_DAWN: (u32, u32) = (0x493e44, 0x3d343a);
pub const PANE_DAY: (u32, u32) = (0x2e4254, 0x263849);
pub const PANE_DUSK: (u32, u32) = (0x4f332d, 0x412b25);
pub const PANE_NIGHT: (u32, u32) = (0x223040, 0x18222f);
/// Wallpaper / live desktop ("busy"): a neutral dark that stays legible over any image.
pub const PANE_BUSY: (u32, u32) = (0x34312c, 0x2a2824);

/// Light (bone-paper) pane gradient (future light theme): (top lighter, bottom darker).
pub const PANE_LIGHT: (u32, u32) = (0xf4efe3, 0xe8e1d0);

/// FrostPane scrim tints (0xRRGGBB), drawn at .56 over the ×0.5 wallpaper patch. The
/// shared frosted material (widgets.slint FrostPane) uses one of these per phase; Rust
/// (`pane_scrim`) maps bg/hour to one. Wallpaper / live desktop use the night tint.
pub const TINT_DAWN: u32 = 0x2b2026;
pub const TINT_DAY: u32 = 0x16222f;
pub const TINT_DUSK: u32 = 0x2d1a16;
pub const TINT_NIGHT: u32 = 0x0c1420;

/// FrostPane recipe: patch ×0.50, scrim at .56, top-light white .10 at the peak.
const FROST_PATCH_MULT: f64 = 0.50;
const FROST_SCRIM_ALPHA: f64 = 0.56;
const FROST_TOPLIGHT_ALPHA: f64 = 0.10;

/// The muted fg2 label: white @ .80 on dark, ink @ .80 on light (kit.css 2026-12-31).
const FG2_DARK_ALPHA: f64 = 0.80;
const FG2_LIGHT_ALPHA: f64 = 0.80;
/// Light ink colour for muted text on the bone-paper pane.
const INK: u32 = 0x14161b;
/// The specular highlight peak over the pane (Designer: .10 dark, .16 light).
const SPECULAR_DARK_ALPHA: f64 = 0.10;

pub(crate) fn rgb(hex: u32) -> (f64, f64, f64) {
    (
        ((hex >> 16) & 0xff) as f64,
        ((hex >> 8) & 0xff) as f64,
        (hex & 0xff) as f64,
    )
}

/// Straight-alpha composite of `fg` over `bg`.
pub(crate) fn over(bg: (f64, f64, f64), fg: (f64, f64, f64), a: f64) -> (f64, f64, f64) {
    (
        bg.0 * (1.0 - a) + fg.0 * a,
        bg.1 * (1.0 - a) + fg.1 * a,
        bg.2 * (1.0 - a) + fg.2 * a,
    )
}

/// sRGB → relative luminance (WCAG 2.x).
fn luminance(c: (f64, f64, f64)) -> f64 {
    let lin = |v: f64| {
        let v = v / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
}

/// WCAG contrast ratio between two opaque colours.
pub(crate) fn contrast(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Worst-case contrast of the muted fg2 text over the dark pane whose lighter (top)
/// stop is `bk1`: the brightest pane pixel is the top stop under the .10 specular
/// peak; the fg2 label sits over that. Including the specular makes this the lowest
/// contrast the text ever sees, so a pass here covers the whole gradient.
pub fn fg2_contrast_dark(bk1: u32) -> f64 {
    const WHITE: (f64, f64, f64) = (255.0, 255.0, 255.0);
    let peak = over(rgb(bk1), WHITE, SPECULAR_DARK_ALPHA);
    let fg2 = over(peak, WHITE, FG2_DARK_ALPHA);
    contrast(fg2, peak)
}

/// Worst-case contrast of the muted fg2 ink over the light bone-paper pane whose
/// darker (bottom) stop is `bk2`. The specular is white, which only *lightens* the
/// backdrop and so *raises* dark-ink contrast — the worst case is the darkest pane
/// pixel (the bottom stop) with no specular.
pub fn fg2_contrast_light(bk2: u32) -> f64 {
    let bg = rgb(bk2);
    let fg2 = over(bg, rgb(INK), FG2_LIGHT_ALPHA);
    contrast(fg2, bg)
}

/// Worst-case fg2 (white @ .80) contrast over the shared frosted pane under one phase
/// tint, taken across adversarial wallpaper pixels. The pane is `(patch×0.5)` then the
/// tint scrim at .56 then the white .10 top-light at its peak; the fg2 label sits over
/// that. The brightest composite gives white text its lowest contrast, so the worst of
/// these patches is the worst the text ever sees on that phase — a pass here covers any
/// wallpaper. Proves AA on ANY wallpaper, not just ours (Designer material.html gate).
pub fn fg2_contrast_frost(tint: u32) -> f64 {
    const WHITE: (f64, f64, f64) = (255.0, 255.0, 255.0);
    // black, white, saturated red/blue, and a bright sky-glow — the extremes a real
    // wallpaper patch can land on.
    const PATCHES: [u32; 5] = [0x000000, 0xffffff, 0xff0000, 0x2b6fff, 0xb8e0ff];
    let mut worst = f64::INFINITY;
    for p in PATCHES {
        let dimmed = {
            let (r, g, b) = rgb(p);
            (r * FROST_PATCH_MULT, g * FROST_PATCH_MULT, b * FROST_PATCH_MULT)
        };
        let scrimmed = over(dimmed, rgb(tint), FROST_SCRIM_ALPHA);
        let peak = over(scrimmed, WHITE, FROST_TOPLIGHT_ALPHA);
        let fg2 = over(peak, WHITE, FG2_DARK_ALPHA);
        let c = contrast(fg2, peak);
        if c < worst {
            worst = c;
        }
    }
    worst
}

/// The frosted pane over a white wallpaper (the brightest case) with the top light at `light`.
#[cfg(test)]
pub(crate) fn frost_on_white(tint: u32, light: f64) -> (f64, f64, f64) {
    const WHITE: (f64, f64, f64) = (255.0, 255.0, 255.0);
    let v = 255.0 * FROST_PATCH_MULT;
    over(over((v, v, v), rgb(tint), FROST_SCRIM_ALPHA), WHITE, light)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every dark phase keeps the muted fg2 label at the AA body minimum (4.5:1),
    /// specular peak included. At white @ .80 the worst (dawn) clears ~5.3:1.
    #[test]
    fn every_pane_phase_keeps_fg2_readable() {
        for (name, (bk1, _bk2)) in [
            ("dawn", PANE_DAWN),
            ("day", PANE_DAY),
            ("dusk", PANE_DUSK),
            ("night", PANE_NIGHT),
            ("busy", PANE_BUSY),
        ] {
            let c = fg2_contrast_dark(bk1);
            assert!(c >= 4.5, "{name} fg2 contrast {c:.2} is below 4.5:1");
        }
    }

    /// The light bone-paper pane keeps muted ink readable too (L1). Ink @ .80 on the
    /// darker stop clears ~8:1 — well past 4.5.
    #[test]
    fn light_pane_keeps_fg2_readable() {
        let c = fg2_contrast_light(PANE_LIGHT.1);
        assert!(c >= 4.5, "light fg2 contrast {c:.2} is below 4.5:1");
    }

    /// The shared frosted pane keeps the muted fg2 label readable on ANY wallpaper, in
    /// every phase (Designer gate). Worst is a pure-white wallpaper at the top-light
    /// peak (~4.9:1 — still past 4.5), which is exactly why the patch is halved first.
    #[test]
    fn frosted_pane_keeps_fg2_readable_on_any_wallpaper() {
        for (name, tint) in [
            ("dawn", TINT_DAWN),
            ("day", TINT_DAY),
            ("dusk", TINT_DUSK),
            ("night", TINT_NIGHT),
        ] {
            let c = fg2_contrast_frost(tint);
            assert!(c >= 4.5, "{name} frosted fg2 contrast {c:.2} is below 4.5:1");
        }
    }

    #[test]
    fn contrast_math_matches_known_pairs() {
        // Black on white is the textbook 21:1.
        assert!((contrast((0.0, 0.0, 0.0), (255.0, 255.0, 255.0)) - 21.0).abs() < 0.01);
        // Same colour is 1:1.
        assert!((contrast((80.0, 80.0, 80.0), (80.0, 80.0, 80.0)) - 1.0).abs() < 0.001);
    }
}
