//! Baked glass-pane stops + a WCAG contrast guard, so retuning the phase colours
//! can never silently drop the muted fg2 text below 4.5:1. The light (bone-paper)
//! pane is baked straight into GlassPane in widgets.slint and needs no table here;
//! these are the dark, wallpaper-independent stops the host picks per phase.
//!
//! Values: Designer's final table (docs/upgrade/design/tara/v3/kit.css, 2026-12-31).

/// (top/lighter stop, bottom stop) per phase, 0xRRGGBB. `pane_stops()` in main.rs
/// maps bg/hour to one of these.
pub const PANE_DAWN: (u32, u32) = (0x493e44, 0x3d343a);
pub const PANE_DAY: (u32, u32) = (0x2e4254, 0x263849);
pub const PANE_DUSK: (u32, u32) = (0x4f332d, 0x412b25);
pub const PANE_NIGHT: (u32, u32) = (0x223040, 0x18222f);
/// Wallpaper / live desktop ("busy"): a neutral dark that stays legible over any image.
pub const PANE_BUSY: (u32, u32) = (0x34312c, 0x2a2824);

/// The muted fg2 label is white at this alpha on the dark pane (ink @ .8 on light).
const FG2_DARK_ALPHA: f64 = 0.72;
/// The specular highlight peak over the pane (Designer: .10 dark, .16 light).
const SPECULAR_DARK_ALPHA: f64 = 0.10;

fn rgb(hex: u32) -> (f64, f64, f64) {
    (
        ((hex >> 16) & 0xff) as f64,
        ((hex >> 8) & 0xff) as f64,
        (hex & 0xff) as f64,
    )
}

/// Straight-alpha composite of `fg` over `bg`.
fn over(bg: (f64, f64, f64), fg: (f64, f64, f64), a: f64) -> (f64, f64, f64) {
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
fn contrast(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every dark phase keeps the muted fg2 label at the AA body minimum (4.5:1),
    /// specular peak included. Designer measured the worst (dawn) at ~4.87:1.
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

    #[test]
    fn contrast_math_matches_known_pairs() {
        // Black on white is the textbook 21:1.
        assert!((contrast((0.0, 0.0, 0.0), (255.0, 255.0, 255.0)) - 21.0).abs() < 0.01);
        // Same colour is 1:1.
        assert!((contrast((80.0, 80.0, 80.0), (80.0, 80.0, 80.0)) - 1.0).abs() < 0.001);
    }
}
