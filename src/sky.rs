//! The Sky background: colours that follow the clock, a sun and moon on an arc,
//! stars at night, and two layers of soft clouds that drift sideways.
//!
//! The sky itself is drawn as gradients by the UI, so it is sharp at any resolution
//! (4K included). Clouds are generated once at start-up as seamless strips that the
//! UI slides along; they are moved ten times a second, which looks smooth at their
//! slow speed and keeps the GPU almost idle.

use slint::{Color, Rgba8Pixel, SharedPixelBuffer};

#[derive(Clone, Copy)]
pub struct SkyState {
    pub top: [f32; 3],
    pub mid: [f32; 3],
    pub bottom: [f32; 3],
    pub cloud: [f32; 3],
    pub cloud_shade: [f32; 3],
    /// 0 = full day, 1 = full night
    pub night: f32,
    /// position along the sky arc, 0..1 left to right; None when below the horizon
    pub sun: Option<(f32, f32)>,
    pub moon: Option<(f32, f32)>,
}

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32]
}

// hour, top, mid, bottom, cloud light, cloud shade, night
const KEYS: &[(f32, u32, u32, u32, u32, u32, f32)] = &[
    (0.0, 0x03050f, 0x0a1030, 0x1a1f4a, 0x3a4570, 0x141a38, 1.0),
    (4.8, 0x060a24, 0x18184a, 0x3b2a5e, 0x5a4d80, 0x221c44, 0.9),
    (6.0, 0x1b2f6e, 0x7a5a9e, 0xf4a07a, 0xffd2bd, 0x8a6a9a, 0.35),
    (7.2, 0x2f62c4, 0x79aee8, 0xf6d3b0, 0xffffff, 0xb9c6e0, 0.05),
    (10.0, 0x1f5fd6, 0x5aa2f0, 0xb8e0ff, 0xffffff, 0xc8d8ee, 0.0),
    (14.0, 0x1d5ad2, 0x58a0ee, 0xbfe3ff, 0xffffff, 0xc6d6ec, 0.0),
    (16.8, 0x2a5cc0, 0x76a6e0, 0xf3d6b4, 0xfff6ea, 0xc4b8c8, 0.05),
    (18.2, 0x283a86, 0xb4628a, 0xffa064, 0xffc8a0, 0x8a5a7a, 0.3),
    (19.3, 0x0e1542, 0x3e2a68, 0x8a4a6a, 0x9a7aa0, 0x2e2450, 0.75),
    (21.0, 0x050a22, 0x0e1438, 0x232a58, 0x3e4874, 0x161c3c, 1.0),
    (24.0, 0x03050f, 0x0a1030, 0x1a1f4a, 0x3a4570, 0x141a38, 1.0),
];

/// Hours the sun and moon are above the horizon, as (rise, set). Single source for
/// both `at()` here and any widget (e.g. the Day arc) that plots the same arc.
pub const SUN_UP: (f32, f32) = (5.8, 18.6);
pub const MOON_UP: (f32, f32) = (18.4, 6.2);

pub fn at(hour: f32) -> SkyState {
    let h = hour.rem_euclid(24.0);
    let i = KEYS.iter().rposition(|k| k.0 <= h).unwrap_or(0).min(KEYS.len() - 2);
    let (a, b) = (KEYS[i], KEYS[i + 1]);
    let t = ((h - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let mix = |x: u32, y: u32| {
        let (x, y) = (hex(x), hex(y));
        [x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t]
    };
    let arc = |start: f32, end: f32, h: f32| -> Option<(f32, f32)> {
        let len = (end - start).rem_euclid(24.0);
        let p = (h - start).rem_euclid(24.0) / len;
        if p > 1.0 {
            return None;
        }
        // x across the sky, y height (0 horizon .. 1 zenith)
        Some((0.08 + 0.84 * p, (p * std::f32::consts::PI).sin()))
    };
    SkyState {
        top: mix(a.1, b.1),
        mid: mix(a.2, b.2),
        bottom: mix(a.3, b.3),
        cloud: mix(a.4, b.4),
        cloud_shade: mix(a.5, b.5),
        night: a.6 + (b.6 - a.6) * t,
        sun: arc(SUN_UP.0, SUN_UP.1, h),
        moon: arc(MOON_UP.0, MOON_UP.1, h),
    }
}

pub fn color(c: [f32; 3]) -> Color {
    Color::from_rgb_u8(c[0] as u8, c[1] as u8, c[2] as u8)
}

/// A small blurred picture of the sky for the frosted panels to show.
pub fn frost(s: &SkyState, w: u32, h: u32) -> SharedPixelBuffer<Rgba8Pixel> {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let px = buf.make_mut_slice();
    for y in 0..h {
        let t = y as f32 / (h - 1).max(1) as f32;
        let c = if t < 0.55 {
            let k = t / 0.55;
            [0, 1, 2].map(|i| s.top[i] + (s.mid[i] - s.top[i]) * k)
        } else {
            let k = (t - 0.55) / 0.45;
            [0, 1, 2].map(|i| s.mid[i] + (s.bottom[i] - s.mid[i]) * k)
        };
        // frosted glass reads lighter than what is behind it
        let c = c.map(|v| (v * 0.86 + 30.0).min(255.0) as u8);
        for x in 0..w {
            px[(y * w + x) as usize] = Rgba8Pixel { r: c[0], g: c[1], b: c[2], a: 255 };
        }
    }
    buf
}

// ---------------- clouds ----------------

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ seed.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Value noise that repeats every `period` cells horizontally, so strips tile seamlessly.
fn noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - xi as f32, y - yi as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let w = |i: i32| i.rem_euclid(period);
    let a = hash(w(xi), yi, seed);
    let b = hash(w(xi + 1), yi, seed);
    let c = hash(w(xi), yi + 1, seed);
    let d = hash(w(xi + 1), yi + 1, seed);
    let (u, v) = (s(xf), s(yf));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn fbm(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    for o in 0..6 {
        sum += amp * noise(x * f, y * f, period * f as i32, seed + o);
        f *= 2.0;
        amp *= 0.5;
    }
    sum
}

/// Two alpha masks for one cloud strip: the cloud body and its sunlit tops.
/// Both are drawn white and coloured by the UI to match the time of day.
pub struct CloudLayer {
    pub body: SharedPixelBuffer<Rgba8Pixel>,
    pub light: SharedPixelBuffer<Rgba8Pixel>,
}

pub fn clouds(w: u32, h: u32, cells: i32, cover: f32, seed: u32) -> CloudLayer {
    let mut dens = vec![0f32; (w * h) as usize];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        // clouds thin out towards the top and bottom of the strip
        let band = (fy * std::f32::consts::PI).sin().powf(0.8);
        for x in 0..w {
            let nx = x as f32 / w as f32 * cells as f32;
            let ny = fy * cells as f32 * (h as f32 / w as f32) * 2.2;
            let warp = fbm(nx * 0.5 + 7.3, ny * 0.5, (cells / 2).max(1), seed + 99) * 1.6;
            let n = fbm(nx + warp, ny + warp * 0.6, cells, seed);
            let d = ((n - (1.0 - cover)) / cover).clamp(0.0, 1.0) * band;
            dens[(y * w + x) as usize] = d.powf(0.85);
        }
    }
    let mut body = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    let mut light = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    {
        let (bp, lp) = (body.make_mut_slice(), light.make_mut_slice());
        let shift = (h / 40).max(2);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let d = dens[i];
                let below = if y + shift < h { dens[((y + shift) * w + x) as usize] } else { 0.0 };
                // light where the cloud is dense and the cloud above it is thin (lit from the sky)
                let above = if y >= shift { dens[((y - shift) * w + x) as usize] } else { 0.0 };
                let lit = (d - above * 0.85).clamp(0.0, 1.0) * 1.6 + (d - below).max(0.0) * 0.2;
                let a = (d * 255.0).min(255.0) as u8;
                let l = (lit.min(1.0) * d * 255.0) as u8;
                // premultiplied white
                bp[i] = Rgba8Pixel { r: a, g: a, b: a, a };
                lp[i] = Rgba8Pixel { r: l, g: l, b: l, a: l };
            }
        }
    }
    CloudLayer { body, light }
}

/// Fixed star positions (fractions of the screen) and sizes.
pub fn stars(count: usize) -> Vec<(f32, f32, f32, f32)> {
    (0..count)
        .map(|i| {
            let i = i as i32;
            let x = hash(i, 1, 7);
            let y = hash(i, 2, 7).powf(1.6) * 0.75;
            let s = 1.0 + hash(i, 3, 7) * 1.8;
            let phase = hash(i, 4, 7) * 6.28;
            (x, y, s, phase)
        })
        .collect()
}
