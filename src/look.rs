//! The ten looks, from the Designer's sheet (docs/upgrade/design/tara/v3/looks-data.js in
//! the Aki repo). A look is colour only: shapes, sizes and fonts are the same in all of them.
//!
//! Ember is the 17 December design and stays exactly as it was: its glass is mixed from the
//! accent in ui/app.slint (`T.tinted`), and g1..g3 here are only what that mix gives.
//!
//! Colours are 0xRRGGBB. Don't change one without running the contrast tests below.

pub struct Look {
    pub name: &'static str,
    /// One line under the picker.
    pub blurb: &'static str,
    /// Light glass with dark text (Paper).
    pub light: bool,
    /// Picker preview: the wallpaper behind the glass, (colour, stop), top to bottom.
    pub sky: [(u32, f32); 3],
    // the glass, top to bottom
    pub g1: u32,
    pub g2: u32,
    pub g3: u32,
    pub rim: (u32, f32),
    pub text: u32,
    pub muted: u32,
    pub dim: u32,
    pub accent: u32,
    /// The accent as small text on the glass.
    pub accent_text: u32,
    /// Text on an accent fill.
    pub on_accent: u32,
    // the Month ticket: card, the pad edge behind it, and the text on it
    pub paper: u32,
    pub paper2: u32,
    pub ink: u32,
}

/// (name saved in config.json, look), in picker order. Saved names must never change.
/// Ember is first: it is the default, and what an unknown name falls back to.
pub const LOOKS: [(&str, Look); 10] = [
    (
        "ember",
        Look {
            name: "Ember",
            blurb: "Red glass on black.",
            light: false,
            sky: [(0x000000, 0.0), (0x000000, 0.5), (0x000000, 1.0)],
            g1: 0x381514,
            g2: 0x170808,
            g3: 0x0b0303,
            rim: (0xff3524, 0.55),
            text: 0xf3e9e0,
            muted: 0xbfb5ae,
            dim: 0x8a8079,
            accent: 0xff3524,
            accent_text: 0xff3524,
            on_accent: 0x0a0405,
            paper: 0xf3ddd2,
            paper2: 0xe6c6b8,
            ink: 0x2a0c09,
        },
    ),
    (
        "dawn",
        Look {
            name: "Dawn",
            blurb: "Soft morning glass that follows the clock.",
            light: false,
            sky: [(0x3d63b8, 0.0), (0x7da0d8, 0.55), (0xf1c7a6, 1.0)],
            g1: 0x3b3040,
            g2: 0x2b2434,
            g3: 0x1f1a26,
            rim: (0xffd6c4, 0.42),
            text: 0xfff4ee,
            muted: 0xe9d6d2,
            dim: 0xcdb7b6,
            accent: 0xff9e7a,
            accent_text: 0xffb396,
            on_accent: 0x1f1218,
            paper: 0xece5d4,
            paper2: 0xd6cdb8,
            ink: 0x14161b,
        },
    ),
    (
        "terminal",
        Look {
            name: "Terminal",
            blurb: "Green phosphor, for people who like it.",
            light: false,
            sky: [(0x000000, 0.0), (0x000000, 0.5), (0x000000, 1.0)],
            g1: 0x0d1c12,
            g2: 0x08130c,
            g3: 0x050b07,
            rim: (0x7dff9a, 0.45),
            text: 0xc8f5cf,
            muted: 0x8fcf9d,
            dim: 0x7bb88a,
            accent: 0x7dff9a,
            accent_text: 0x7dff9a,
            on_accent: 0x050b07,
            paper: 0x0d1c12,
            paper2: 0x081409,
            ink: 0x7dff9a,
        },
    ),
    (
        "midnight",
        Look {
            name: "Midnight",
            blurb: "Deep blue and calm. Easy at night.",
            light: false,
            sky: [(0x0b1430, 0.0), (0x1c2f63, 0.60), (0x33508f, 1.0)],
            g1: 0x1f2b4a,
            g2: 0x151f38,
            g3: 0x0d1428,
            rim: (0x8cb4ff, 0.40),
            text: 0xeef3ff,
            muted: 0xc3d0ee,
            dim: 0xa3b4d8,
            accent: 0x6ea8ff,
            accent_text: 0x8fbcff,
            on_accent: 0x0d1428,
            paper: 0xe3eaf6,
            paper2: 0xcfdaee,
            ink: 0x0d1428,
        },
    ),
    (
        "paper",
        Look {
            name: "Paper",
            blurb: "Clean and bright, like a notebook.",
            light: true,
            sky: [(0x9fb2c8, 0.0), (0xc9d2d8, 0.55), (0xe8dcc6, 1.0)],
            g1: 0xfbf7ee,
            g2: 0xf4ecdc,
            g3: 0xebe1ca,
            rim: (0x463214, 0.28),
            text: 0x1d1a14,
            muted: 0x453e33,
            dim: 0x5f5748,
            accent: 0xc2410c,
            accent_text: 0x9a3208,
            on_accent: 0xfff8f0,
            paper: 0xfffdf7,
            paper2: 0xe2d6bc,
            ink: 0x1d1a14,
        },
    ),
    (
        "forest",
        Look {
            name: "Forest",
            blurb: "Deep green and quiet.",
            light: false,
            sky: [(0x10261a, 0.0), (0x2a5a3e, 0.60), (0x6e9a6a, 1.0)],
            g1: 0x1d3a29,
            g2: 0x132a1d,
            g3: 0x0b1b12,
            rim: (0x78dca0, 0.38),
            text: 0xecfbf1,
            muted: 0xbfe0cb,
            dim: 0x9cc5ab,
            accent: 0x5fd38d,
            accent_text: 0x7be0a3,
            on_accent: 0x0b1b12,
            paper: 0xe4f0e8,
            paper2: 0xd2e6d9,
            ink: 0x0b1b12,
        },
    ),
    (
        "harbor",
        Look {
            name: "Harbor",
            blurb: "Sea blue with a warm gold touch.",
            light: false,
            sky: [(0x0a2234, 0.0), (0x1c5a7c, 0.55), (0xe9b97a, 1.0)],
            g1: 0x163e55,
            g2: 0x0f2c40,
            g3: 0x091d2c,
            rim: (0x96cdeb, 0.38),
            text: 0xeef8ff,
            muted: 0xc0dcec,
            dim: 0x9cc0d6,
            accent: 0xffc857,
            accent_text: 0xffd37a,
            on_accent: 0x091d2c,
            paper: 0xe2eef5,
            paper2: 0xcde0eb,
            ink: 0x091d2c,
        },
    ),
    (
        "sunset",
        Look {
            name: "Sunset",
            blurb: "Warm amber and brown.",
            light: false,
            sky: [(0x3a1f3a, 0.0), (0xb5563a, 0.55), (0xf4b070, 1.0)],
            g1: 0x4a2b1c,
            g2: 0x331d13,
            g3: 0x21120b,
            rim: (0xffbe78, 0.42),
            text: 0xfff1e4,
            muted: 0xecceb6,
            dim: 0xcfae95,
            accent: 0xffa63d,
            accent_text: 0xffb862,
            on_accent: 0x21120b,
            paper: 0xf6e7d8,
            paper2: 0xead3bd,
            ink: 0x21120b,
        },
    ),
    (
        "graphite",
        Look {
            name: "Graphite",
            blurb: "Neutral grey. Goes with anything.",
            light: false,
            sky: [(0x2a2c30, 0.0), (0x4a4d54, 0.60), (0x7a7e86, 1.0)],
            g1: 0x34363b,
            g2: 0x26282c,
            g3: 0x1a1b1e,
            rim: (0xffffff, 0.26),
            text: 0xf4f5f7,
            muted: 0xcfd2d8,
            dim: 0xaeb2ba,
            accent: 0xf2f3f5,
            accent_text: 0xffffff,
            on_accent: 0x1a1b1e,
            paper: 0xe8e9ec,
            paper2: 0xd5d7dc,
            ink: 0x1a1b1e,
        },
    ),
    (
        "contrast",
        Look {
            name: "High contrast",
            blurb: "Black and white with bright yellow. Easy to read.",
            light: false,
            sky: [(0x1a1a1a, 0.0), (0x2a2a2a, 0.5), (0x3a3a3a, 1.0)],
            g1: 0x000000,
            g2: 0x000000,
            g3: 0x000000,
            rim: (0xffffff, 0.95),
            text: 0xffffff,
            muted: 0xffffff,
            dim: 0xe6e6e6,
            accent: 0xffe600,
            accent_text: 0xffe600,
            on_accent: 0x000000,
            paper: 0xffffff,
            paper2: 0xd0d0d0,
            ink: 0x000000,
        },
    ),
];

/// Saved name -> index in LOOKS. "dawn-fixed" is what v0.1.1 called the Dawn that doesn't
/// follow the clock, which is the only Dawn here.
pub fn index_of(name: &str) -> usize {
    let name = if name == "dawn-fixed" { "dawn" } else { name };
    LOOKS.iter().position(|l| l.0 == name).unwrap_or(0)
}

pub fn by_name(name: &str) -> &'static Look {
    &LOOKS[index_of(name)].1
}

#[cfg(test)]
mod tests {
    use super::*;

    type Rgb = [f64; 3];

    fn rgb(v: u32) -> Rgb {
        [(v >> 16 & 255) as f64, (v >> 8 & 255) as f64, (v & 255) as f64]
    }

    /// `top` at opacity `a` over `under`.
    fn over(under: Rgb, top: Rgb, a: f64) -> Rgb {
        [0, 1, 2].map(|i| under[i] * (1.0 - a) + top[i] * a)
    }

    /// WCAG contrast ratio.
    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let lum = |c: Rgb| {
            let l = c.map(|v| {
                let v = v / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            });
            0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
        };
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Text reaches 4.5:1 and graphics 3:1 on every part of the glass, at the default 86%
    /// glass over the worst wallpaper there is (white behind dark glass, black behind light).
    ///
    /// KNOWN lists what misses, so it stays visible. Ember is kept as the CEO approved it;
    /// Paper's accent is only for graphics (small text uses `accent_text`).
    #[test]
    fn every_look_reads_on_its_glass() {
        const KNOWN: [(&str, &str); 4] =
            [("ember", "dim"), ("ember", "accent"), ("ember", "accent text"), ("paper", "accent")];
        let mut bad = Vec::new();
        for (id, l) in &LOOKS {
            let wall = rgb(if l.light { 0x000000 } else { 0xffffff });
            for g in [l.g1, l.g2, l.g3] {
                let glass = over(wall, rgb(g), 0.86);
                for (what, c, min) in [
                    ("text", l.text, 4.5),
                    ("muted", l.muted, 4.5),
                    ("dim", l.dim, 3.0),
                    ("accent text", l.accent_text, 3.0),
                    ("accent", l.accent, 3.0),
                ] {
                    // a known miss may not get worse
                    let known = KNOWN.contains(&(*id, what));
                    let min = if known { 2.75 } else { min };
                    let r = contrast(rgb(c), glass);
                    if r < min {
                        bad.push(format!("{id} {what} {r:.2} < {min} on {g:06x} over the wallpaper"));
                    }
                    let solid = contrast(rgb(c), rgb(g));
                    let min = if what == "accent" { 3.0 } else if known { 4.2 } else { 4.5 };
                    if solid < min {
                        bad.push(format!("{id} {what} {solid:.2} < {min} on solid {g:06x}"));
                    }
                }
            }
            // the selected row: T.sel over the drawer, in ui/app.slint
            let base = if l.light { l.g1 } else { l.g3 };
            let sel = over(rgb(l.g2), over(rgb(base), rgb(l.accent), 0.22), 0.88);
            for (what, a, b) in [
                ("on accent", l.on_accent, rgb(l.accent)),
                ("ticket", l.ink, rgb(l.paper)),
                ("selected row", l.text, sel),
            ] {
                let r = contrast(rgb(a), b);
                if r < 4.5 {
                    bad.push(format!("{id} {what} {r:.2} < 4.5"));
                }
            }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }

    /// The CEO approved these on the real December app.
    #[test]
    fn ember_is_the_december_design() {
        let l = by_name("ember");
        assert_eq!((l.accent, l.accent_text, l.text, l.on_accent), (0xff3524, 0xff3524, 0xf3e9e0, 0x0a0405));
        assert!(!l.light);
    }

    #[test]
    fn names_load() {
        for (i, (id, _)) in LOOKS.iter().enumerate() {
            assert_eq!(index_of(id), i);
        }
        assert_eq!(by_name("dawn-fixed").name, "Dawn");
        for unknown in ["", "nope", "Paper"] {
            assert_eq!(by_name(unknown).name, "Ember");
        }
    }
}
