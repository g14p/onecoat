// SPDX-License-Identifier: GPL-3.0-or-later
//! Pencil. The xnotes app has no pencil, so OneCoat's pencil writes ordinary pen strokes that look
//! like graphite, and any pen stroke that looks like graphite is drawn as pencil:
//!
//! * greyish: HSL saturation under 30 %, and the three channels of similar weight (none more than a
//!   quarter away from their mean),
//! * 70 % ± 20 % opaque (alpha 50 %–90 %),
//! * 1 to 8 content px wide.
//!
//! Such a stroke is drawn as its coverage image (like any translucent stroke) thinned by a paper
//! grain. The grain is a tileable noise kept as a mip-map: every level the average of 2 × 2 texels
//! of the one before, so zoomed out the grain is sampled from a level whose texels are about a pixel
//! across and the stroke turns one even tone instead of flickering noise.

use crate::ink::Coverage;
use crate::note::Stroke;
use std::sync::OnceLock;

/// Texels on a side of the finest grain level (a power of two).
const SIZE: usize = 256;
/// Content px per texel of the finest level (150 dpi: about 0.1 mm, a paper's tooth).
const TEXEL: f32 = 0.6;
/// Content px after which the grain repeats.
pub const PERIOD: f32 = SIZE as f32 * TEXEL;

/// Whether [s] is drawn as pencil (see the module notes).
pub fn is_pencil(s: &Stroke) -> bool {
    if s.tool != "pen" || s.highlighter_alpha.is_some() {
        return false;
    }
    let [r, g, b, a] = s.rgba.map(|c| c as f32);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0 / 255.0;
    let sat = if max == min { 0.0 } else { (max - min) / 255.0 / (1.0 - (2.0 * l - 1.0).abs()) };
    let mean = (r + g + b) / 3.0;
    let similar = max - min <= 0.25 * mean.max(16.0);
    // Opacity in whole percent, as it is stated (alpha 230 is 90 %).
    let percent = (a / 255.0 * 100.0).round();
    sat < 0.30 && similar && (50.0..=90.0).contains(&percent) && (1.0..=8.0).contains(&s.base_width)
}

/// The paper grain, as a mip-map of a tileable noise; values 0..1, how much graphite stays.
pub struct Grain {
    /// Level 0 is SIZE × SIZE; each next level halves the side, down to 1 × 1.
    levels: Vec<Vec<f32>>,
}

impl Default for Grain {
    fn default() -> Self {
        Grain::new()
    }
}

impl Grain {
    pub fn new() -> Grain {
        // White noise, smoothed once with its neighbours (wrapping, so it tiles), stretched a little
        // along x like the drag marks of graphite, then mapped to 0.3..1.
        let hash = |x: usize, y: usize| {
            let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ 0x2545_F491;
            h ^= h >> 15;
            h = h.wrapping_mul(0x2C1B_3C6D);
            h ^= h >> 12;
            h = h.wrapping_mul(0x297A_2D39);
            h ^= h >> 15;
            (h & 0xFFFF) as f32 / 65535.0
        };
        let n = SIZE;
        let raw: Vec<f32> = (0..n * n).map(|i| hash(i % n, i / n)).collect();
        let at = |x: isize, y: isize| raw[(y.rem_euclid(n as isize) as usize) * n + x.rem_euclid(n as isize) as usize];
        let mut base = vec![0.0f32; n * n];
        for y in 0..n as isize {
            for x in 0..n as isize {
                let v = 0.3 * at(x, y) + 0.2 * (at(x - 1, y) + at(x + 1, y)) + 0.1 * (at(x, y - 1) + at(x, y + 1)) + 0.05 * (at(x - 2, y) + at(x + 2, y));
                base[y as usize * n + x as usize] = v;
            }
        }
        // Spread to the full range, then to how much graphite a texel holds.
        let (lo, hi) = base.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        for v in &mut base {
            let t = (*v - lo) / (hi - lo).max(1e-6);
            *v = 0.3 + 0.7 * t.powf(0.8);
        }
        let mut levels = vec![base];
        while levels.last().map_or(0, |l| l.len()) > 1 {
            let prev = levels.last().expect("a level");
            let side = (prev.len() as f64).sqrt() as usize;
            let half = side / 2;
            let mut next = vec![0.0; half * half];
            for y in 0..half {
                for x in 0..half {
                    let p = |dx: usize, dy: usize| prev[(2 * y + dy) * side + 2 * x + dx];
                    next[y * half + x] = (p(0, 0) + p(1, 0) + p(0, 1) + p(1, 1)) / 4.0;
                }
            }
            levels.push(next);
        }
        Grain { levels }
    }

    /// The one grain all strokes share.
    pub fn shared() -> &'static Grain {
        static G: OnceLock<Grain> = OnceLock::new();
        G.get_or_init(Grain::new)
    }

    /// The grain at content point ([x], [y]) seen through a pixel [footprint] content px across:
    /// bilinear within a level, blended between the two levels around the footprint (trilinear).
    pub fn sample(&self, x: f32, y: f32, footprint: f32) -> f32 {
        let lod = (footprint.max(1e-6) / TEXEL).log2().clamp(0.0, (self.levels.len() - 1) as f32);
        let l0 = lod.floor() as usize;
        let l1 = (l0 + 1).min(self.levels.len() - 1);
        let t = lod - l0 as f32;
        let a = self.bilinear(l0, x, y);
        if t <= 0.0 || l0 == l1 {
            return a;
        }
        a + (self.bilinear(l1, x, y) - a) * t
    }

    fn bilinear(&self, level: usize, x: f32, y: f32) -> f32 {
        let lv = &self.levels[level];
        let side = SIZE >> level;
        let texel = TEXEL * (1 << level) as f32;
        let (u, v) = (x / texel - 0.5, y / texel - 0.5);
        let (u0, v0) = (u.floor(), v.floor());
        let (fu, fv) = (u - u0, v - v0);
        let get = |i: f32, j: f32| {
            let s = side as i64;
            lv[((j as i64).rem_euclid(s) * s + (i as i64).rem_euclid(s)) as usize]
        };
        let top = get(u0, v0) * (1.0 - fu) + get(u0 + 1.0, v0) * fu;
        let bottom = get(u0, v0 + 1.0) * (1.0 - fu) + get(u0 + 1.0, v0 + 1.0) * fu;
        top * (1.0 - fv) + bottom * fv
    }
}

/// Thin the coverage image [c] by the grain, each pixel by the grain under its centre at the image's
/// own scale.
pub fn grain_on(c: &mut Coverage) {
    let g = Grain::shared();
    for j in 0..c.height {
        let y = c.y0 + (j as f32 + 0.5) * c.px;
        for i in 0..c.width {
            let a = &mut c.alpha[j * c.width + i];
            if *a == 0 {
                continue;
            }
            let x = c.x0 + (i as f32 + 0.5) * c.px;
            *a = (*a as f32 * g.sample(x, y, c.px)).round() as u8;
        }
    }
}
