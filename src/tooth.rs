//! The paper's surface, as a height field: the "mountains" a pencil's lead slides over. Used by the
//! deposit model of pencil (pencil.rs, `Look::physical`).
//!
//! What it is made of, from what is known about paper:
//! - **Self-affine roughness.** Measured paper surfaces are self-affine (fractal): each octave of
//!   finer detail is smaller by 2^-H (H, the Hurst exponent, about 0.7). Bertin, "The physics of
//!   pencil drawing" (preprint, 2026), finds the same with a profilometer. Here: periodic Perlin
//!   octaves, gain 2^-0.7.
//! - **Fibres.** Paper is a felt of cellulose fibres, about 20–40 µm wide and 1–3 mm long, lying
//!   mostly flat, a little more along the machine direction. They stand out of the surface as
//!   ridges, and catch graphite first, even just beyond a line's edge: the hairy edge of a pencil
//!   line.
//!
//! One content px is taken as about 0.14 mm (an A4 page about 1500 px wide), so a fibre is about
//! 0.2 px wide and 7–20 px long, and the tooth's bumps are 1–3 px apart.
//!
//! The field tiles (it wraps at its edges), normalised to mean 0 and spread 1. Next to the height
//! it keeps its slope, normalised the same way, so a lead sliding one way can find the faces of
//! the bumps that face it. Mip-mapped: zoomed out a pixel sees the average of many bumps, and
//! [Tooth::spread] says how much of the bumps' height spread is left at that level.
use std::sync::OnceLock;

/// Texels a side; the field repeats every `SIZE * TEXEL` content px.
const SIZE: usize = 1024;
/// Content px a texel.
pub const TEXEL: f32 = 0.15;

pub struct Tooth {
    /// Per level: (side, texels of [height, slope x, slope y]).
    pub(crate) levels: Vec<(usize, Vec<[f32; 3]>)>,
    /// Per level: the spread (standard deviation) of the height left there, 1 at level 0.
    spreads: Vec<f32>,
}

/// Which levels a pixel reads, and how it blends them.
#[derive(Clone, Copy)]
pub struct ToothLod {
    pub(crate) l0: usize,
    pub(crate) l1: usize,
    pub(crate) t: f32,
    /// The spread of the height left at this footprint (1 at full detail, less zoomed out).
    pub spread: f32,
}

fn hash(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    h
}

fn unit(h: u32) -> f32 {
    (hash(h) >> 8) as f32 / (1u32 << 24) as f32
}

/// Perlin noise that repeats every [period] units.
fn periodic_perlin(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let grad = |i: i32, j: i32, dx: f32, dy: f32| {
        let (i, j) = (i.rem_euclid(period) as u32, j.rem_euclid(period) as u32);
        let a = unit(i.wrapping_mul(0x9E37_79B9) ^ j.wrapping_mul(0x85EB_CA6B) ^ seed) * std::f32::consts::TAU;
        a.cos() * dx + a.sin() * dy
    };
    let (xf, yf) = (x.floor(), y.floor());
    let (i, j) = (xf as i32, yf as i32);
    let (fx, fy) = (x - xf, y - yf);
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(fx), fade(fy));
    let n00 = grad(i, j, fx, fy);
    let n10 = grad(i + 1, j, fx - 1.0, fy);
    let n01 = grad(i, j + 1, fx, fy - 1.0);
    let n11 = grad(i + 1, j + 1, fx - 1.0, fy - 1.0);
    let a = n00 + (n10 - n00) * u;
    let b = n01 + (n11 - n01) * u;
    a + (b - a) * v
}

impl Tooth {
    pub fn shared() -> &'static Tooth {
        static T: OnceLock<Tooth> = OnceLock::new();
        T.get_or_init(Tooth::new)
    }

    fn new() -> Tooth {
        let n = SIZE;
        let mut h = vec![0.0f32; n * n];
        // Self-affine roughness: wavelengths from 16 texels (about 2.4 px, the tooth) down to 2.
        let hurst = 0.7f32;
        let mut amp = 1.0f32;
        let mut cells = 64i32; // across the whole tile: wavelengths from 16 texels (2.4 px) down
        while (n as i32) / cells >= 2 {
            let k = cells as f32 / n as f32;
            for y in 0..n {
                for x in 0..n {
                    h[y * n + x] += amp * periodic_perlin(x as f32 * k, y as f32 * k, cells, cells as u32 * 31);
                }
            }
            amp *= 2f32.powf(-hurst);
            cells *= 2;
        }
        normalise(&mut h);
        // Fibres: ridges with a rounded cross-section, slightly curved, lying mostly along x.
        let fibres = 3500;
        for f in 0..fibres {
            let r = |k: u32| unit(f * 8 + k + 1_000_003);
            let (cx, cy) = (r(0) * n as f32, r(1) * n as f32);
            let len = 45.0 + 90.0 * r(2);
            let angle = (r(3) - 0.5) * std::f32::consts::PI * if r(4) < 0.6 { 0.6 } else { 2.0 };
            let bend = (r(5) - 0.5) * 0.02;
            let width = 0.8 + 1.0 * r(6);
            let height = 0.25 + 0.4 * r(7);
            let steps = (len * 2.0) as usize;
            let (mut a, mut px, mut py) = (angle, cx - angle.cos() * len / 2.0, cy - angle.sin() * len / 2.0);
            for s in 0..steps {
                // How tall here: the fibre sinks into the felt towards its ends.
                let along = s as f32 / steps as f32;
                let tall = height * (1.0 - (2.0 * along - 1.0).powi(4));
                let reach = (width * 2.0).ceil() as i32;
                for dy in -reach..=reach {
                    for dx in -reach..=reach {
                        let (qx, qy) = ((px + dx as f32).round(), (py + dy as f32).round());
                        let d = ((qx - px).powi(2) + (qy - py).powi(2)).sqrt() / width;
                        if d < 2.0 {
                            let at = (qy as i32).rem_euclid(n as i32) as usize * n + (qx as i32).rem_euclid(n as i32) as usize;
                            let v = tall * (-d * d).exp();
                            // The fibre lies on the felt: its top follows the surface under it.
                            h[at] = h[at].max(v + 0.3 * h[at]);
                        }
                    }
                }
                px += a.cos() * 0.5;
                py += a.sin() * 0.5;
                a += bend;
            }
        }
        normalise(&mut h);
        // Slopes (central differences), normalised so their spread is 1.
        let at = |x: usize, y: usize| h[(y % n) * n + (x % n)];
        let mut base: Vec<[f32; 3]> = (0..n * n)
            .map(|k| {
                let (x, y) = (k % n, k / n);
                let gx = (at(x + 1, y) - at(x + n - 1, y)) * 0.5;
                let gy = (at(x, y + 1) - at(x, y + n - 1)) * 0.5;
                [h[k], gx, gy]
            })
            .collect();
        let rms = (base.iter().map(|v| v[1] * v[1] + v[2] * v[2]).sum::<f32>() / (n * n) as f32 / 2.0).sqrt().max(1e-6);
        for v in &mut base {
            v[1] /= rms;
            v[2] /= rms;
        }
        let mut levels = vec![(n, base)];
        let mut spreads = vec![1.0];
        while levels.last().is_some_and(|l| l.0 > 1) {
            let (pn, prev) = levels.last().expect("a level");
            let nn = pn / 2;
            let next: Vec<[f32; 3]> = (0..nn * nn)
                .map(|k| {
                    let (x, y) = (k % nn, k / nn);
                    let mut s = [0.0; 3];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let v = prev[(2 * y + dy) * pn + 2 * x + dx];
                        for c in 0..3 {
                            s[c] += v[c] / 4.0;
                        }
                    }
                    s
                })
                .collect();
            let var = next.iter().map(|v| v[0] * v[0]).sum::<f32>() / (nn * nn) as f32;
            spreads.push(var.sqrt());
            levels.push((nn, next));
        }
        Tooth { levels, spreads }
    }

    /// The levels a pixel [footprint] content px across reads.
    pub fn lod(&self, footprint: f32) -> ToothLod {
        let top = (self.levels.len() - 1) as f32;
        let lod = (footprint / TEXEL).max(1e-6).log2().clamp(0.0, top);
        let l0 = lod.floor() as usize;
        let l1 = (l0 + 1).min(self.levels.len() - 1);
        let t = lod - l0 as f32;
        let spread = self.spreads[l0] + (self.spreads[l1] - self.spreads[l0]) * t;
        ToothLod { l0, l1, t, spread }
    }

    /// [height, slope x, slope y] at content point ([x], [y]).
    #[inline]
    pub fn at(&self, lod: &ToothLod, x: f32, y: f32) -> [f32; 3] {
        let a = self.bilinear(lod.l0, x, y);
        if lod.l0 == lod.l1 || lod.t <= 0.0 {
            return a;
        }
        let b = self.bilinear(lod.l1, x, y);
        [a[0] + (b[0] - a[0]) * lod.t, a[1] + (b[1] - a[1]) * lod.t, a[2] + (b[2] - a[2]) * lod.t]
    }

    #[inline]
    fn bilinear(&self, level: usize, x: f32, y: f32) -> [f32; 3] {
        let (n, v) = (&self.levels[level].0, &self.levels[level].1);
        let n = *n as i32;
        let scale = 1.0 / (TEXEL * (1 << level) as f32);
        let (u, w) = (x * scale - 0.5, y * scale - 0.5);
        let (u0, w0) = (crate::pencil::ffloor(u), crate::pencil::ffloor(w));
        let (fu, fw) = (u - u0, w - w0);
        let (i, j) = (u0 as i32, w0 as i32);
        // Every level's side is a power of two: wrapping is a mask.
        let m = n - 1;
        let (c0, c1) = ((i & m) as usize, ((i + 1) & m) as usize);
        let (r0, r1) = ((j & m) as usize * n as usize, ((j + 1) & m) as usize * n as usize);
        let mut out = [0.0; 3];
        for (c, o) in out.iter_mut().enumerate() {
            let top = v[r0 + c0][c] + (v[r0 + c1][c] - v[r0 + c0][c]) * fu;
            let bottom = v[r1 + c0][c] + (v[r1 + c1][c] - v[r1 + c0][c]) * fu;
            *o = top + (bottom - top) * fw;
        }
        out
    }
}

fn normalise(h: &mut [f32]) {
    let n = h.len() as f32;
    let mean = h.iter().sum::<f32>() / n;
    let sd = (h.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n).sqrt().max(1e-6);
    for v in h {
        *v = (*v - mean) / sd;
    }
}
