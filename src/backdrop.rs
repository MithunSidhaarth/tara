//! The frosted look without any ongoing cost.
//!
//! At start-up the wallpaper is loaded once, scaled to the screen ("sharp"), and a
//! tiny, heavily blurred copy is made ("frost", about 1/10 of the screen). Every glass
//! panel draws the matching patch of the frost copy behind itself, so it looks like
//! real frosted glass over your wallpaper while the GPU only stretches a small image.

use crate::platform::IconPixels;
use image::{imageops, imageops::FilterType, RgbaImage};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::path::PathBuf;

pub struct Backdrop {
    pub sharp: SharedPixelBuffer<Rgba8Pixel>,
    pub frost: SharedPixelBuffer<Rgba8Pixel>,
    pub frost_w: u32,
}

const FROST_DIV: u32 = 10;

/// `screen` is the full monitor (the wallpaper fills it); `area` is the part Tara
/// covers (everything above the taskbar), so the two line up exactly.
pub fn build(path: Option<PathBuf>, screen: (u32, u32), area: (i32, i32, u32, u32)) -> Backdrop {
    let (sw, sh) = screen;
    let full = path
        .and_then(|p| image::open(p).ok())
        .map(|img| cover(&img.to_rgba8(), sw, sh))
        .unwrap_or_else(|| orbs(sw, sh));
    let (ax, ay) = (area.0.max(0) as u32, area.1.max(0) as u32);
    let (w, h) = (area.2.min(sw - ax.min(sw - 1)), area.3.min(sh - ay.min(sh - 1)));
    let sharp = imageops::crop_imm(&full, ax, ay, w, h).to_image();
    drop(full);
    let fw = (w / FROST_DIV).max(32);
    let fh = (h / FROST_DIV).max(18);
    let mut frost = imageops::resize(&sharp, fw, fh, FilterType::Triangle);
    for _ in 0..3 {
        box_blur(&mut frost, 3);
    }
    lift(&mut frost);
    Backdrop { sharp: to_buf(&sharp), frost: to_buf(&frost), frost_w: fw }
}

/// Scale-and-crop like a desktop "Fill" wallpaper.
fn cover(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    let scale = (w as f32 / sw as f32).max(h as f32 / sh as f32);
    let cw = ((w as f32 / scale).round() as u32).min(sw).max(1);
    let ch = ((h as f32 / scale).round() as u32).min(sh).max(1);
    let x = (sw - cw) / 2;
    let y = (sh - ch) / 2;
    let crop = imageops::crop_imm(src, x, y, cw, ch).to_image();
    imageops::resize(&crop, w, h, FilterType::Triangle)
}

/// Fallback wallpaper: deep navy with soft colour orbs (the mockup look).
fn orbs(w: u32, h: u32) -> RgbaImage {
    let (sw, sh) = ((w / 4).max(64), (h / 4).max(36));
    let blobs: [(f32, f32, f32, [f32; 3], f32); 5] = [
        (0.12, 0.10, 0.42, [61.0, 91.0, 255.0], 0.95),
        (0.72, 0.05, 0.28, [22.0, 194.0, 174.0], 0.55),
        (0.48, 0.78, 0.30, [255.0, 122.0, 69.0], 0.55),
        (0.88, 0.80, 0.45, [194.0, 59.0, 212.0], 0.85),
        (0.30, 0.55, 0.22, [120.0, 80.0, 255.0], 0.35),
    ];
    let mut img = RgbaImage::new(sw, sh);
    let diag = ((sw * sw + sh * sh) as f32).sqrt();
    for y in 0..sh {
        for x in 0..sw {
            let mut c = [5.0f32, 6.0, 13.0];
            for (bx, by, r, col, a) in blobs.iter() {
                let dx = x as f32 / sw as f32 - bx;
                let dy = (y as f32 / sh as f32 - by) * (sh as f32 / sw as f32);
                let d = (dx * dx + dy * dy).sqrt() * sw as f32 / diag * 1.6;
                let t = (1.0 - d / r).clamp(0.0, 1.0);
                let t = t * t * (3.0 - 2.0 * t) * a;
                for k in 0..3 {
                    c[k] = c[k] * (1.0 - t) + col[k] * t;
                }
            }
            img.put_pixel(x, y, image::Rgba([c[0] as u8, c[1] as u8, c[2] as u8, 255]));
        }
    }
    imageops::resize(&img, w, h, FilterType::Triangle)
}

fn box_blur(img: &mut RgbaImage, r: i32) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    for pass in 0..2 {
        let src = img.clone();
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 4];
                let mut n = 0u32;
                for k in -r..=r {
                    let (sx, sy) = if pass == 0 { ((x + k).clamp(0, w - 1), y) } else { (x, (y + k).clamp(0, h - 1)) };
                    let p = src.get_pixel(sx as u32, sy as u32).0;
                    for c in 0..4 {
                        acc[c] += p[c] as u32;
                    }
                    n += 1;
                }
                img.put_pixel(x as u32, y as u32, image::Rgba([
                    (acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8, 255,
                ]));
            }
        }
    }
}

/// Frosted glass reads lighter and a little more saturated than what is behind it.
fn lift(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let [r, g, b, _] = p.0;
        let (r, g, b) = (r as f32, g as f32, b as f32);
        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        let sat = |c: f32| (l + (c - l) * 1.25).clamp(0.0, 255.0);
        let lit = |c: f32| (c * 0.88 + 22.0).clamp(0.0, 255.0);
        p.0 = [lit(sat(r)) as u8, lit(sat(g)) as u8, lit(sat(b)) as u8, 255];
    }
}

fn to_buf(img: &RgbaImage) -> SharedPixelBuffer<Rgba8Pixel> {
    SharedPixelBuffer::clone_from_slice(img.as_raw(), img.width(), img.height())
}

/// A pleasant plate colour taken from an icon: its most saturated common colour,
/// kept in a mid lightness range so white glyphs and real icons both read on it.
pub fn tint_of(icon: &IconPixels) -> [u8; 3] {
    let mut acc = [0f32; 3];
    let mut wsum = 0f32;
    for p in icon.rgba_premul.chunks_exact(4) {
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
        return [70, 78, 98];
    }
    normalise_tint([acc[0] / wsum, acc[1] / wsum, acc[2] / wsum])
}

pub fn tint_from_name(name: &str) -> [u8; 3] {
    let h = name.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    let hue = (h % 360) as f32;
    hsl_to_rgb(hue, 0.55, 0.45)
}

fn normalise_tint(c: [f32; 3]) -> [u8; 3] {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let hue = if d == 0.0 {
        220.0
    } else if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    hsl_to_rgb(hue, s.clamp(0.0, 0.75).max(if s > 0.08 { 0.38 } else { 0.08 }), l.clamp(0.34, 0.52))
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
