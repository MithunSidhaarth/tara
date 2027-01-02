//! The ten looks, from the Designer's sheet (docs/upgrade/design/tara/v3/looks-data.js in
//! the Aki repo). Fonts and sizes are the same in all of them. How they map onto
//! this app: v7-december/looks-on-T.md, same place.
//!
//! The glass in ui/kit.slint is mixed from the look's tint and its anchors. Most looks have no
//! tint of their own and use the accent, so the user's own accent colours their glass too. Ember is the 17 December design and must stay exactly so,
//! apart from `dim`, which was 0x88 and too faint to read.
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
    // picker preview: the glass, and its edge
    pub g1: u32,
    pub g2: u32,
    pub g3: u32,
    pub rim: (u32, f32),
    /// What the glass is made of before `tint` is mixed in.
    pub base: u32,
    /// The hue mixed into the glass. None is the accent, also one the user picked.
    pub tint: Option<u32>,
    /// How dark the middle and bottom of the glass get: shares of `base`.
    pub steps: (f32, f32),
    /// The same for the drawer.
    pub panel: f32,
    pub text: u32,
    /// Opacity of `text` for quieter and for tiny text, 0..0xff.
    pub muted: u8,
    pub dim: u8,
    pub accent: u32,
    /// The accent as small text on the glass.
    pub accent_text: u32,
    /// Text on an accent fill.
    pub on_accent: u32,
    // Picking the look sets these three; the user can then change them in Settings.
    pub glass: f32,
    pub corners: f32,
    pub glow: bool,
    // the Month ticket: card, the pad edge behind it, and the text on it
    pub paper: u32,
    pub paper2: u32,
    pub ink: u32,
}

/// What `T` mixes a little of the tint into, for each kind of surface.
pub struct Anchors {
    /// Widget glass, top to bottom.
    pub body: [u32; 3],
    pub card: u32,
    pub panel: u32,
    pub menu: u32,
    /// Selected row.
    pub sel: u32,
}

impl Look {
    pub fn anchors(&self) -> Anchors {
        // December's own numbers. Scaling the base would land 1/255 off in places.
        if self.name == "Ember" {
            return Anchors {
                body: [0x1a1012, 0x0a0506, 0x030102],
                card: 0x070506,
                panel: 0x070304,
                menu: 0x070304,
                sel: 0x0b0405,
            };
        }
        if self.light {
            return Anchors {
                body: [self.base, 0xf8f1e2, 0xefe5d0],
                card: 0xfffdf8,
                panel: 0xf8f1e2,
                menu: 0xfffdf8,
                sel: 0xefe2c8,
            };
        }
        let scaled = |k: f32| {
            [16, 8, 0].iter().fold(0, |v, shift| {
                v | (((self.base >> shift & 255) as f32 * k).round() as u32) << shift
            })
        };
        Anchors {
            body: [self.base, scaled(self.steps.0), scaled(self.steps.1)],
            card: scaled(0.27),
            panel: scaled(self.panel),
            menu: scaled(0.22),
            sel: scaled(0.42),
        }
    }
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
            base: 0x1a1012,
            tint: None,
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0xf3e9e0,
            muted: 0xc4,
            dim: 0xa8,
            accent: 0xff3524,
            accent_text: 0xff3524,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 20.0,
            glow: true,
            paper: 0xf3ddd2,
            paper2: 0xe6c6b8,
            ink: 0x2a0c09,
        },
    ),
    (
        "dawn",
        Look {
            name: "Dawn",
            blurb: "Soft morning glass with a peach glow.",
            light: false,
            sky: [(0x3d63b8, 0.0), (0x7da0d8, 0.55), (0xf1c7a6, 1.0)],
            g1: 0x3b3040,
            g2: 0x2b2434,
            g3: 0x1f1a26,
            rim: (0xffd6c4, 0.42),
            base: 0x2b2434,
            tint: None,
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0xfff4ee,
            muted: 0xc4,
            dim: 0xb7,
            accent: 0xff9e7a,
            accent_text: 0xffb99e,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 26.0,
            glow: true,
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
            base: 0x0d1c12,
            tint: None,
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0xc8f5cf,
            muted: 0xc8,
            dim: 0xc8,
            accent: 0x7dff9a,
            accent_text: 0x7dff9a,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 10.0,
            glow: true,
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
            base: 0x151f38,
            tint: None,
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0xeef3ff,
            muted: 0xc4,
            dim: 0xae,
            accent: 0x6ea8ff,
            accent_text: 0x97c1ff,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 26.0,
            glow: true,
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
            base: 0xfdfaf2,
            tint: None,
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0x1d1a14,
            muted: 0xc4,
            dim: 0xaf,
            accent: 0xa8370a,
            accent_text: 0x953008,
            on_accent: 0xfff8f0,
            glass: 0.93,
            corners: 22.0,
            glow: false,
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
            g1: 0x2f4025,
            g2: 0x182113,
            g3: 0x0a0e08,
            rim: (0xa9c97a, 0.38),
            base: 0x243320,
            tint: Some(0x7a9a4a),
            steps: (0.5, 0.2),
            panel: 0.2,
            text: 0xeef5e4,
            muted: 0xc4,
            dim: 0xc0,
            accent: 0xa9c97a,
            accent_text: 0xbdd599,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 26.0,
            glow: true,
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
            g1: 0x165379,
            g2: 0x0d3148,
            g3: 0x061a26,
            rim: (0x96cdeb, 0.38),
            base: 0x12486b,
            tint: Some(0x2f9ad8),
            steps: (0.6, 0.3),
            panel: 0.35,
            text: 0xeef8ff,
            muted: 0xde,
            dim: 0xde,
            accent: 0xffc857,
            accent_text: 0xffe1a4,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 26.0,
            glow: true,
            paper: 0xe2eef5,
            paper2: 0xcde0eb,
            ink: 0x091d2c,
        },
    ),
    (
        "sunset",
        Look {
            name: "Sunset",
            blurb: "Rose glass on deep plum.",
            light: false,
            sky: [(0x3a1f3a, 0.0), (0xb5563a, 0.55), (0xf4b070, 1.0)],
            g1: 0x461a2f,
            g2: 0x230d18,
            g3: 0x10060b,
            rim: (0xff6f91, 0.42),
            base: 0x341526,
            tint: Some(0xc23a6b),
            steps: (0.5, 0.2),
            panel: 0.2,
            text: 0xfff0ee,
            muted: 0xc4,
            dim: 0xa1,
            accent: 0xff6f91,
            accent_text: 0xff94ae,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 26.0,
            glow: true,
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
            base: 0x26282c,
            tint: None,
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0xf4f5f7,
            muted: 0xca,
            dim: 0xca,
            accent: 0xf2f3f5,
            accent_text: 0xffffff,
            on_accent: 0x0a0405,
            glass: 0.86,
            corners: 18.0,
            glow: false,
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
            base: 0x000000,
            tint: Some(0x000000),
            steps: (0.4, 0.12),
            panel: 0.2,
            text: 0xffffff,
            muted: 0xc4,
            dim: 0x88,
            accent: 0xffe600,
            accent_text: 0xffe600,
            on_accent: 0x0a0405,
            glass: 1.0,
            corners: 14.0,
            glow: false,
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

    /// Every surface `T` makes for a look at its own accent and glass, over `wall`.
    /// The shares of tint and the opacities are the ones in ui/kit.slint.
    fn surfaces(l: &Look, wall: Rgb) -> Vec<Rgb> {
        let a = l.anchors();
        let glass = l.glass as f64;
        let tint = rgb(l.tint.unwrap_or(l.accent));
        let mix = |anchor: u32, share: f64, alpha: f64| {
            over(wall, over(rgb(anchor), tint, share), alpha)
        };
        let panel = mix(a.panel, 0.03, 0.95);
        let sel = over(panel, over(rgb(a.sel), tint, 0.22), 0.88);
        vec![
            mix(a.body[0], 0.13, glass),
            mix(a.body[1], 0.055, glass),
            mix(a.body[2], 0.03, (glass + 0.04).min(1.0)),
            mix(a.card, 0.045, glass),
            panel,
            mix(a.menu, 0.04, 0.975),
            sel,
        ]
    }

    /// Text reaches 4.5:1 and graphics 3:1 on every surface, over black and white wallpaper.
    /// KNOWN lists what misses and how far, so it stays visible and can't get worse.
    #[test]
    fn every_look_reads_on_its_glass() {
        const KNOWN: [(&str, &str, f64); 4] = [
            // Ember's red is the approved December colour; 2.97 only over a white wallpaper
            ("ember", "accent", 2.95),
            ("ember", "accent text", 2.95),
            // December's own, kept as they were: its fainter weekend letters, and no change on hover
            ("ember", "weekend", 2.21),
            ("ember", "hovered row", 4.38),
        ];
        let mut bad = Vec::new();
        for (id, l) in &LOOKS {
            let mut check = |what: &str, r: f64, min: f64| {
                let min = KNOWN.iter().find(|k| (k.0, k.1) == (*id, what)).map_or(min, |k| k.2);
                if r < min {
                    bad.push(format!("{id} {what} {r:.2} < {min}"));
                }
            };
            let all: Vec<Rgb> =
                [0x000000, 0xffffff].into_iter().flat_map(|w| surfaces(l, rgb(w))).collect();
            // colour at an opacity, at its worst over all the surfaces
            let worst = |c: u32, alpha: u8| {
                all.iter()
                    .map(|&s| contrast(over(s, rgb(c), alpha as f64 / 255.0), s))
                    .fold(f64::INFINITY, f64::min)
            };
            check("text", worst(l.text, 0xff), 4.5);
            check("muted", worst(l.text, l.muted), 4.5);
            check("dim", worst(l.text, l.dim), 4.5);
            check("accent text", worst(l.accent_text, 0xff), 4.5);
            check("accent", worst(l.accent, 0xff), 3.0);
            // `weekend` and `quiet` in ui/kit.slint
            let december = *id == "ember";
            check("weekend", worst(l.accent_text, if december { 0xbf } else { 0xff }), 4.5);
            let lit = if l.light { l.text } else { 0xffffff };
            let hovered = all
                .iter()
                .map(|&s| {
                    let row = over(s, rgb(lit), 13.0 / 255.0);
                    contrast(over(row, rgb(l.text), if december { l.dim as f64 / 255.0 } else { 1.0 }), row)
                })
                .fold(f64::INFINITY, f64::min);
            check("hovered row", hovered, 4.5);
            // `warn` in ui/kit.slint, on a Claude card row, which is T.deep(48 / 255)
            let (warn, deep, part) = if l.light { (0x7a4200, l.text, 0.3) } else { (0xffc24d, 0x000000, 1.0) };
            assert!(include_str!("../ui/kit.slint").contains(&format!("#{warn:06x}")));
            let warned = [0x000000, 0xffffff]
                .into_iter()
                .flat_map(|w| surfaces(l, rgb(w)).into_iter().take(3)) // the widget glass
                .map(|s| contrast(rgb(warn), over(s, rgb(deep), part * 48.0 / 255.0)))
                .fold(f64::INFINITY, f64::min);
            check("warning", warned, 4.5);
            check("on accent", contrast(rgb(l.on_accent), rgb(l.accent)), 4.5);
            check("ticket", contrast(rgb(l.ink), rgb(l.paper)), 4.5);
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
        // fading accent text anywhere else would slip past the checks above
        let ui = concat!(include_str!("../ui/app.slint"), include_str!("../ui/settings.slint"));
        assert!(!ui.contains("accent-text.with-alpha"));
    }

    /// The CEO approved these on the real December app.
    #[test]
    fn ember_is_the_december_design() {
        let l = by_name("ember");
        assert_eq!((l.accent, l.accent_text, l.text, l.on_accent), (0xff3524, 0xff3524, 0xf3e9e0, 0x0a0405));
        assert_eq!((l.glass, l.corners, l.glow, l.light), (0.86, 20.0, true, false));
        assert_eq!((l.muted, l.dim), (0xc4, 0xa8)); // dim was 0x88
        assert!(l.tint.is_none());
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
