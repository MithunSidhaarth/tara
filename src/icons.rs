//! Makes app icons look consistent. Windows hands out icons with wildly different
//! amounts of empty space around them, so each one is trimmed to what is actually
//! drawn, scaled down once with a good filter, and, if it has its own square
//! background, given rounded corners. All of this happens once, off the UI thread.

use crate::platform::IconPixels;
use image::{imageops, imageops::FilterType, RgbaImage};

pub struct Prepared {
    pub w: u32,
    pub h: u32,
    pub rgba_premul: Vec<u8>,
    /// The icon fills its square and already has rounded corners: draw it without a plate.
    pub full: bool,
    pub tint: [u8; 3],
}

/// Largest icon kept in memory, in pixels. Enough for a 60px icon at 225% scaling.
const MAX_SIDE: u32 = 136;

pub fn prepare(icon: &IconPixels) -> Option<Prepared> {
    let (w, h) = (icon.w, icon.h);
    let src = &icon.rgba_premul;
    if w == 0 || h == 0 || src.len() != (w * h * 4) as usize {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0u32, 0u32);
    for y in 0..h {
        for x in 0..w {
            if src[((y * w + x) * 4 + 3) as usize] > 24 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (bw, bh) = (x1 - x0, y1 - y0);
    let side = bw.max(bh);
    let (ox, oy) = ((side - bw) / 2, (side - bh) / 2);
    let mut square = RgbaImage::new(side, side);
    let mut opaque = 0u32;
    for y in 0..bh {
        for x in 0..bw {
            let i = (((y0 + y) * w + x0 + x) * 4) as usize;
            let px = [src[i], src[i + 1], src[i + 2], src[i + 3]];
            if px[3] > 230 {
                opaque += 1;
            }
            square.put_pixel(ox + x, oy + y, image::Rgba(px));
        }
    }
    let ratio = bw as f32 / bh as f32;
    // A circle covers 79% of its box and a rounded square about 96%.
    let full = side >= 32 && (0.92..1.09).contains(&ratio) && opaque as f32 >= 0.90 * (bw * bh) as f32;
    let tint = tint_of(square.as_raw());
    let mut out = if side > MAX_SIDE {
        imageops::resize(&square, MAX_SIDE, MAX_SIDE, FilterType::Lanczos3)
    } else {
        square
    };
    // Lanczos can overshoot; premultiplied colour must never exceed its alpha.
    for p in out.pixels_mut() {
        let a = p.0[3];
        for c in 0..3 {
            p.0[c] = p.0[c].min(a);
        }
    }
    if full {
        round_corners(&mut out, 0.24);
    }
    Some(Prepared { w: out.width(), h: out.height(), rgba_premul: out.into_raw(), full, tint })
}

fn round_corners(img: &mut RgbaImage, fraction: f32) {
    let side = img.width() as f32;
    let r = side * fraction;
    let half = side / 2.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let dx = ((x as f32 + 0.5 - half).abs() - (half - r)).max(0.0);
        let dy = ((y as f32 + 0.5 - half).abs() - (half - r)).max(0.0);
        let cover = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
        if cover < 1.0 {
            for c in p.0.iter_mut() {
                *c = (*c as f32 * cover).round() as u8;
            }
        }
    }
}

/// The colour behind a glyph icon's plate: its most saturated common colour,
/// kept in a mid lightness range.
fn tint_of(rgba_premul: &[u8]) -> [u8; 3] {
    let mut acc = [0f32; 3];
    let mut wsum = 0f32;
    for p in rgba_premul.chunks_exact(4) {
        let a = p[3] as f32;
        if a < 180.0 {
            continue;
        }
        let (r, g, b) = (p[0] as f32 * 255.0 / a, p[1] as f32 * 255.0 / a, p[2] as f32 * 255.0 / a);
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let s = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        let wgt = s * s + 0.04;
        acc[0] += r * wgt;
        acc[1] += g * wgt;
        acc[2] += b * wgt;
        wsum += wgt;
    }
    if wsum == 0.0 {
        return [96, 40, 38];
    }
    normalise_tint([acc[0] / wsum, acc[1] / wsum, acc[2] / wsum])
}

pub fn tint_from_name(name: &str) -> [u8; 3] {
    let h = name.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    hsl_to_rgb((h % 360) as f32, 0.55, 0.40)
}

fn normalise_tint(c: [f32; 3]) -> [u8; 3] {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let hue = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    hsl_to_rgb(hue, s.clamp(0.0, 0.75), l.clamp(0.28, 0.46))
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(size: u32, inside: impl Fn(u32, u32) -> bool) -> IconPixels {
        let mut px = vec![0u8; (size * size * 4) as usize];
        for y in 0..size {
            for x in 0..size {
                if inside(x, y) {
                    let i = ((y * size + x) * 4) as usize;
                    px[i..i + 4].copy_from_slice(&[40, 90, 200, 255]);
                }
            }
        }
        IconPixels { w: size, h: size, rgba_premul: px }
    }

    #[test]
    fn trims_padding() {
        // a 48px square sitting in the middle of a 256px canvas
        let p = prepare(&icon(256, |x, y| (104..152).contains(&x) && (104..152).contains(&y))).unwrap();
        assert_eq!((p.w, p.h), (48, 48));
        assert!(p.full);
    }

    #[test]
    fn circles_keep_their_plate() {
        let p = prepare(&icon(256, |x, y| {
            let (dx, dy) = (x as i32 - 128, y as i32 - 128);
            dx * dx + dy * dy < 120 * 120
        }))
        .unwrap();
        assert!(!p.full);
        assert!(p.w <= MAX_SIDE);
    }

    #[test]
    fn full_icons_get_round_corners() {
        let p = prepare(&icon(128, |_, _| true)).unwrap();
        assert!(p.full);
        assert_eq!(p.rgba_premul[3], 0, "corner should be transparent");
    }

    #[test]
    fn empty_or_malformed_icons_are_skipped() {
        assert!(prepare(&icon(64, |_, _| false)).is_none());
        assert!(prepare(&IconPixels { w: 10, h: 10, rgba_premul: vec![0; 7] }).is_none());
    }
}
