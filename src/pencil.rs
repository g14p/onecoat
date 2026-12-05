// SPDX-License-Identifier: GPL-3.0-or-later
//! Pencil. The xnotes app has no pencil, so OneCoat's pencil writes ordinary pen strokes that look
//! like graphite, and any pen stroke that looks like graphite is drawn as pencil:
//!
//! * greyish: HSL saturation under 30 %, and the three channels of similar weight (none more than a
//!   quarter away from their mean),
//! * 70 % ± 20 % opaque (alpha 50 %–90 %),
//! * 1 to 8 content px wide.
//!
//! Such a stroke is drawn as graphite ([pencil_coverage]): a coverage image worked out pixel by
//! pixel in the stroke's own frame, with grain copied from the owner's own photo of pencil on paper. Every
//! grain is mip-mapped or octave-limited, so zoomed out the stroke turns one even tone instead of
//! flickering noise.
//!
//! Speed: per stroke, everything that is the same for all its pixels is worked out once ([Shade]:
//! mip levels, octaves, the width and end fades along the stroke); Perlin noise reads its gradients
//! from a table; the image is worked on in bands of rows, each holding the stroke's frame only for
//! itself, shared out between threads when the stroke is large; and it is never built finer than
//! [FINEST].

use crate::ink::Coverage;
use crate::note::Stroke;
use std::sync::OnceLock;

/// Texels on a side of the finest grain level (a power of two).
const SIZE: usize = 256;
/// Content px per texel of the finest level (150 dpi: about 0.1 mm, a paper's tooth).
pub(crate) const TEXEL: f32 = 0.6;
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
    pub(crate) levels: Vec<Vec<f32>>,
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
        let (u0, v0) = (ffloor(u), ffloor(v));
        let (fu, fv) = (u - u0, v - v0);
        // The side is a power of two: wrapping is a mask.
        let mask = side as i64 - 1;
        let get = |i: f32, j: f32| lv[(((j as i64) & mask) * side as i64 + ((i as i64) & mask)) as usize];
        let top = get(u0, v0) * (1.0 - fu) + get(u0 + 1.0, v0) * fu;
        let bottom = get(u0, v0 + 1.0) * (1.0 - fu) + get(u0 + 1.0, v0 + 1.0) * fu;
        top * (1.0 - fv) + bottom * fv
    }
}

/// How strong a pencil stroke is drawn while it is still being drawn, before it gets its grain:
/// the graphite's average over a stroke's body at a mouse's pressure (0.5), measured.
pub const WET: f32 = 0.45;

/// The finest a pencil stroke is built, in content px per pixel (400 % zoom on a plain screen):
/// its finest grain is half a content px, so finer pixels show nothing new, only cost more. Zoomed
/// further in, the image is magnified.
pub const FINEST: f32 = 0.25;

/// The opacity a pencil stroke is stored with (70 %, so the phone shows a translucent grey line)
/// stands for full graphite in OneCoat: a pencil stroke is shown [shown_opacity] strong, and its
/// coverage image decides how much of that each spot gets, darkest specks included.
pub fn shown_opacity(stored_alpha: u8) -> f32 {
    (stored_alpha as f32 / crate::draw::PENCIL_ALPHA as f32).min(1.0)
}

/// The numbers of the graphite look ([pencil_coverage]); [Look::default] is what OneCoat draws.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    /// Streak noise wavelength along the stroke and across it, content px.
    pub streak_along: f32,
    pub streak_across: f32,
    /// Paper tooth wavelength, content px (fixed on the page).
    pub tooth: f32,
    /// How much of the noise is streak (the rest is tooth).
    pub streak_mix: f32,
    /// Octaves of each noise, and how much each next one weighs.
    pub octaves: u32,
    pub gain: f32,
    /// How hard the lead presses in the middle of the stroke (0..1).
    pub press: f32,
    /// How much of the paper graphite covers at full pressure.
    pub max: f32,
    /// How strongly the paper's grain shows; more where the lead presses lightly.
    pub grit: f32,
    /// Where the core starts thinning and where it ends, as fractions of the half width.
    pub core_from: f32,
    pub core_to: f32,
    /// How much the edge wanders, as a fraction of the half width.
    pub ragged: f32,
    /// How long the start and the end fade, in half widths.
    pub set: f32,
    pub lift: f32,
    /// How strongly the grain copied from a photo of graphite ([PhotoGrain]) shows.
    pub photo: f32,
    /// How strongly the paper's bumps show in the graphite, and their size (content px a texel).
    pub paper: f32,
    pub paper_texel: f32,
    /// The paper's broad unevenness: strength and wavelength (content px).
    pub uneven: f32,
    pub uneven_size: f32,
    /// How much narrower the stroke gets where the lead is lifted (0 none, 1 to a point).
    pub taper: f32,
    /// How dark the graphite is at no pressure and at full pressure (0.5, a mouse, halfway).
    pub dark_from: f32,
    pub dark_to: f32,
    /// The finest artefacts: pixel-sized flecks of clean paper and specks of graphite (strength),
    /// and their size (content px).
    pub fleck: f32,
    pub fleck_size: f32,
    /// Glints: how strongly the brightest flecks show clean paper (graphite reflecting light),
    /// and from how bright a fleck on (in the fleck noise's spread; lower is more glints).
    pub glint: f32,
    pub glint_from: f32,
    /// Content px a texel of the photo's grain is drawn (smaller is finer, crisper grain).
    pub photo_texel: f32,
    /// Where the stroke crosses itself: graphite on graphite darkens more than two layers would
    /// (added coverage, times the two layers' coverage).
    pub overlap: f32,
    /// The paper pressed down under the line: how deep (content px at full graphite) and how far
    /// the dent spreads beyond the line (in half widths).
    pub dent: f32,
    pub dent_spread: f32,
    /// Fibres at the edge: how far (in half widths) the paper's fine fibres pull the edge in or
    /// out, so it is hairy rather than smooth.
    pub fuzz: f32,
    /// From which coverage on graphite saturates softly instead of being cut off at full, so the
    /// grain still shows where the lead presses hard.
    pub knee: f32,
    /// The deposit model (tooth.rs) instead of the look model: graphite worn off the lead onto
    /// the paper's height field, from the load, the lead's direction and the passes laid.
    pub physical: bool,
    /// Deposit model: the load at no pressure and at full pressure (a share of the full load).
    pub load_from: f32,
    pub load_to: f32,
    /// How high (in the paper's height spread) the lead touches at no load, and at full load:
    /// above the first only the tallest peaks take graphite, at the second most valleys do too.
    pub reach_top: f32,
    pub reach_bottom: f32,
    /// How soft the lead's contact level is (height spread), from the tip's own roughness.
    pub reach_soft: f32,
    /// How much more the faces of the bumps that face the lead's motion take (0: as much as any).
    pub face: f32,
    /// Graphite laid per unit of load on a face the lead touches (thickness, in optical depths).
    pub deposit: f32,
    /// Graphite crumbs smeared into the valleys, growing with the square of the load (third body).
    pub smear: f32,
    /// Specular highlight: graphite pressed flat on the peaks under a heavy load, on their sides
    /// facing the light (top left), glints: how much lighter at most.
    pub sheen: f32,
    /// With [physical]: how much of the deposit model is shown, the rest the look model
    /// (1: the deposit model alone; 0.5: half each, weighted linearly).
    pub blend: f32,
    /// Deposit model: shadow in the paper's valleys under the line, lit from the top left (a
    /// share of black where a slope faces away from the light or a valley is deep).
    pub shadow: f32,
    /// Where the hand holds the pencil, seen from the tip: an angle in degrees on the page (0 to
    /// the right, 90 down; 225 is up-left, a left-hander's hold from the top left). The lead is
    /// tilted that way: on the side away from the hand its worn flat leaves a crisp edge, on the
    /// hand's side its rounded flank frays out.
    pub hand: f32,
    /// How much the tilt shows (0: both edges alike).
    pub lean: f32,
    /// How wide the line is (times its half width) at no pressure and at full pressure, and how
    /// it grows between: lightly only the tip of the lead touches; pressing sinks it into the
    /// soft paper so more of its cone touches (width ~ pressure^[width_power]).
    pub thin: f32,
    pub thick: f32,
    pub width_power: f32,
    /// Where a stroke crosses itself: how much of what the second pass adds over the darker
    /// pass alone is kept (1: all, as up to 0.18.0). The owner found crossings "too overkill
    /// dark" and asked for 30 % less: 0.48 leaves 70 % of the darkening seen against a single
    /// line (66 % in the deposit model), measured by the test of that name.
    pub cross: f32,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            streak_along: 8.0,
            streak_across: 1.6,
            tooth: 1.0,
            streak_mix: 0.6,
            octaves: 3,
            gain: 0.55,
            press: 1.0,
            max: 0.6,
            grit: 0.3,
            core_from: 0.6,
            core_to: 1.0,
            ragged: 0.1,
            set: 2.0,
            lift: 3.0,
            photo: 0.65,
            paper: 0.12,
            paper_texel: 0.8,
            uneven: 0.03,
            uneven_size: 30.0,
            taper: 0.4,
            dark_from: 0.45,
            dark_to: 1.6,
            fleck: 0.6,
            fleck_size: 0.4,
            glint: 0.7,
            glint_from: 1.0,
            photo_texel: 0.5,
            overlap: 0.7,
            dent: 0.6,
            dent_spread: 0.7,
            fuzz: 0.15,
            knee: 0.75,
            physical: false,
            load_from: 0.35,
            load_to: 1.2,
            reach_top: 1.8,
            reach_bottom: -1.8,
            reach_soft: 0.5,
            face: 1.0,
            deposit: 1.4,
            smear: 1.8,
            sheen: 0.4,
            blend: 1.0,
            shadow: 1.2,
            hand: 225.0,
            lean: 0.8,
            thin: 0.45,
            thick: 1.2,
            width_power: 0.7,
            cross: 0.48,
        }
    }
}

/// The grain of real graphite, copied from the owner's own photo of pencil strokes on recycled
/// paper (made by `tools/pencil_grain.py`): the cores of four strokes straightened into strips,
/// high-passed so only the speckle is left, smoothed a little along the stroke into drag streaks
/// (grey levels, about ±19 around 0). Laid along a stroke in its own frame, mirrored at the
/// strips' ends, and mip-mapped so zoomed out it averages to nothing.
pub struct PhotoGrain {
    /// Level 0 at 1 content px a texel; each next level halves both sides.
    pub(crate) levels: Vec<(usize, usize, Vec<f32>)>,
    /// Rows repeat (a stack of strips) instead of mirroring (a patch).
    pub(crate) wrap_rows: bool,
}

impl PhotoGrain {
    fn new() -> PhotoGrain {
        PhotoGrain::from(include_bytes!("pencil_grain.bin"), true, 2.0)
    }

    /// From [raw]: width and height (u16 little-endian), then one signed byte per texel, [per] a unit.
    fn from(raw: &[u8], wrap_rows: bool, per: f32) -> PhotoGrain {
        let w = u16::from_le_bytes([raw[0], raw[1]]) as usize;
        let h = u16::from_le_bytes([raw[2], raw[3]]) as usize;
        let base: Vec<f32> = raw[4..4 + w * h].iter().map(|&b| b as i8 as f32 / per).collect();
        let mut levels = vec![(w, h, base)];
        while levels.last().is_some_and(|l| l.0 > 1) {
            let (pw, ph, prev) = levels.last().expect("a level");
            let (nw, nh) = ((pw / 2).max(1), (ph / 2).max(1));
            let mut next = vec![0.0; nw * nh];
            for y in 0..nh {
                for x in 0..nw {
                    let mut sum = 0.0;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        sum += prev[(2 * y + dy).min(ph - 1) * pw + (2 * x + dx).min(pw - 1)];
                    }
                    next[y * nw + x] = sum / 4.0;
                }
            }
            levels.push((nw, nh, next));
        }
        PhotoGrain { levels, wrap_rows }
    }

    pub fn shared() -> &'static PhotoGrain {
        static G: OnceLock<PhotoGrain> = OnceLock::new();
        G.get_or_init(PhotoGrain::new)
    }

    /// The paper's surface, copied from the same photo of the owner's (recycled paper):
    /// a stroke-free patch high-passed to its bumps, about ±1. Fixed on the page, so every stroke
    /// crossing a bump shows it, the way graphite catches on real paper.
    pub fn paper() -> &'static PhotoGrain {
        static P: OnceLock<PhotoGrain> = OnceLock::new();
        P.get_or_init(|| PhotoGrain::from(include_bytes!("pencil_paper.bin"), false, 40.0))
    }

    /// The grain at arc length [s] and offset [off] from the centre line (content px), seen
    /// through a pixel [footprint] content px across.
    pub fn sample(&self, s: f32, off: f32, footprint: f32) -> f32 {
        self.sample_at(&self.lod(footprint), s, off)
    }

    /// Which levels a pixel [footprint] content px across reads, worked out once per stroke.
    fn lod(&self, footprint: f32) -> Lod {
        let top = (self.levels.len() - 1) as f32;
        let lod = footprint.max(1e-6).log2().clamp(0.0, top);
        let l0 = lod.floor() as usize;
        // Past the coarsest level the grain is gone: it averages to nothing.
        let fade = smoothstep(top - 0.5, top + 0.5, lod);
        Lod { l0, l1: (l0 + 1).min(self.levels.len() - 1), t: lod - l0 as f32, keep: 1.0 - fade }
    }

    fn sample_at(&self, lod: &Lod, s: f32, off: f32) -> f32 {
        if lod.keep <= 0.0 {
            return 0.0;
        }
        let a = self.bilinear(lod.l0, s, off);
        let v = if lod.l0 == lod.l1 || lod.t <= 0.0 { a } else { a + (self.bilinear(lod.l1, s, off) - a) * lod.t };
        v * lod.keep
    }

    fn bilinear(&self, level: usize, s: f32, off: f32) -> f32 {
        let (w, h, v) = &self.levels[level];
        let (w, h) = (*w as i32, *h as i32);
        let scale = 1.0 / (1 << level) as f32;
        let (u, r) = (s * scale - 0.5, off * scale + h as f32 / 2.0 - 0.5);
        let (u0, r0) = (ffloor(u), ffloor(r));
        let (fu, fr) = (u - u0, r - r0);
        // Mirrored at the ends along the stroke, so the strips repeat without a seam; across, the
        // stacked strips simply repeat (the stack is taller than any stroke).
        let mirror = |i: i32, n: i32| {
            let m = i.rem_euclid(2 * n);
            if m < n { m } else { 2 * n - 1 - m }
        };
        let (iu, ir) = (u0 as i32, r0 as i32);
        let (c0, c1) = (mirror(iu, w) as usize, mirror(iu + 1, w) as usize);
        let row = |j: i32| (if self.wrap_rows { j.rem_euclid(h) } else { mirror(j, h) }) as usize * w as usize;
        let (r0, r1) = (row(ir), row(ir + 1));
        let top = v[r0 + c0] + (v[r0 + c1] - v[r0 + c0]) * fu;
        let bottom = v[r1 + c0] + (v[r1 + c1] - v[r1 + c0]) * fu;
        top + (bottom - top) * fr
    }
}

/// The mip levels a sampling reads and how it blends them: level [l0] and [l1], [t] of the way.
pub(crate) struct Lod {
    pub(crate) l0: usize,
    pub(crate) l1: usize,
    pub(crate) t: f32,
    /// How much of the grain is left (none once the pixel is wider than the coarsest level).
    pub(crate) keep: f32,
}

impl Grain {
    fn lod(&self, footprint: f32) -> Lod {
        let lod = (footprint.max(1e-6) / TEXEL).log2().clamp(0.0, (self.levels.len() - 1) as f32);
        let l0 = lod.floor() as usize;
        Lod { l0, l1: (l0 + 1).min(self.levels.len() - 1), t: lod - l0 as f32, keep: 1.0 }
    }

    fn sample_at(&self, lod: &Lod, x: f32, y: f32) -> f32 {
        let a = self.bilinear(lod.l0, x, y);
        if lod.t <= 0.0 || lod.l0 == lod.l1 {
            return a;
        }
        a + (self.bilinear(lod.l1, x, y) - a) * lod.t
    }
}

/// Perlin's gradients: 256 directions round the circle.
pub(crate) fn gradients() -> &'static [[f32; 2]; 256] {
    static G: OnceLock<[[f32; 2]; 256]> = OnceLock::new();
    G.get_or_init(|| {
        let mut g = [[0.0; 2]; 256];
        for (k, v) in g.iter_mut().enumerate() {
            let a = (k as f32 + 0.5) / 256.0 * std::f32::consts::TAU;
            *v = [a.cos(), a.sin()];
        }
        g
    })
}

/// 2-D Perlin (gradient) noise, about -1..1, smooth, the same for the same point and [seed].
pub fn perlin(x: f32, y: f32, seed: u32) -> f32 {
    perlin_with(gradients(), x, y, seed)
}

#[inline]
fn perlin_with(g: &[[f32; 2]; 256], x: f32, y: f32, seed: u32) -> f32 {
    let sh = seed.wrapping_mul(0xCB1A_B31F);
    let hash = |i: i32, j: i32| {
        let mut h = (i as u32).wrapping_mul(0x8DA6_B343) ^ (j as u32).wrapping_mul(0xD816_3841) ^ sh;
        h ^= h >> 13;
        h = h.wrapping_mul(0x5BD1_E995);
        h ^= h >> 15;
        h
    };
    let grad = |i: i32, j: i32, dx: f32, dy: f32| {
        let v = g[((hash(i, j) >> 8) & 0xFF) as usize];
        v[0] * dx + v[1] * dy
    };
    let (xf, yf) = (ffloor(x), ffloor(y));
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
    (a + (b - a) * v) * 1.414
}

/// Octaves of [perlin] (fractal noise): each next octave twice as fine and [gain] as strong.
/// Octaves finer than [footprint] (the pixel, in the noise's units) are left out, since a pixel
/// shows only their average, which is nothing; so zoomed out the noise calms into a tone.
pub fn fbm(x: f32, y: f32, octaves: u32, gain: f32, footprint: f32, seed: u32) -> f32 {
    Octaves::new(octaves, gain, footprint, seed).at(gradients(), x, y)
}

/// The octaves of an [fbm] that a pixel can show, and how much each weighs, worked out once.
pub(crate) struct Octaves {
    /// (frequency, weight, seed) of each octave kept.
    pub(crate) kept: Vec<(f32, f32, u32)>,
}

impl Octaves {
    fn new(octaves: u32, gain: f32, footprint: f32, seed: u32) -> Octaves {
        let (mut amp, mut freq, mut norm) = (1.0f32, 1.0f32, 0.0f32);
        let mut kept = Vec::new();
        for o in 0..octaves {
            // Fade an octave out as its wavelength (1 / freq) shrinks from two pixels to one.
            let keep = smoothstep(1.0, 0.5, footprint * freq);
            if keep > 0.0 {
                kept.push((freq, amp * keep, seed.wrapping_add(o * 7919)));
            }
            norm += amp;
            amp *= gain;
            freq *= 2.0;
        }
        for k in &mut kept {
            k.1 /= norm;
        }
        Octaves { kept }
    }

    #[inline]
    fn at(&self, g: &[[f32; 2]; 256], x: f32, y: f32) -> f32 {
        self.kept.iter().map(|&(f, w, seed)| w * perlin_with(g, x * f, y * f, seed)).sum()
    }
}

/// An edge (where it starts falling, where it is gone) for side [fray] of a tilted lead: [crisp]
/// at 0, [even] at 0.5 (no tilt), [frayed] at 1.
fn tilted(fray: f32, crisp: (f32, f32), even: (f32, f32), frayed: (f32, f32)) -> (f32, f32) {
    let mix = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    if fray < 0.5 { mix(crisp, even, fray * 2.0) } else { mix(even, frayed, fray * 2.0 - 1.0) }
}

/// [f32::floor] without a call into the maths library (the default x86-64 target has no
/// rounding instruction, so `floor` is a slow function call); for |x| < 2^31.
#[inline]
pub fn ffloor(x: f32) -> f32 {
    let t = x as i32 as f32;
    if t > x { t - 1.0 } else { t }
}

/// e^x for x <= 0, to about 1e-4: 2^(x·log2 e) from its exponent bits and a cubic for the
/// fraction. Graphite's darkening and the soft knee need no more.
#[inline]
pub fn fexp_neg(x: f32) -> f32 {
    let y = (x * std::f32::consts::LOG2_E).max(-126.0);
    let i = ffloor(y);
    let f = y - i;
    let p = 1.0 + f * (0.695_976_1 + f * (0.224_940_2 + f * 0.079_440_24));
    f32::from_bits(((i as i32 + 127) as u32) << 23) * p
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A pencil stroke's coverage image at [px] content px per pixel, drawn as graphite: every pixel
/// is placed in the stroke's own frame (how far along it, how far off its centre line), so the
/// stroke has a dense core that thins to soft, ragged edges, the paper's grain runs in streaks
/// along the stroke whichever way it goes, and the ends fade where the lead is set down and
/// lifted. Every grain is mip-mapped or octave-limited, so zoomed out it evens into a tone.
pub fn pencil_coverage(r: &crate::ink::Ribbon, px: f32) -> Option<Coverage> {
    pencil_coverage_with(r, px, &Look::default())
}

/// Rows of the image worked on at a time: the stroke's frame is kept for one band only, and the
/// bands are shared out between threads.
const BAND: usize = 32;
/// Below this many pixels a stroke is drawn on the calling thread alone.
const ALONE: usize = 48_000;
/// No pixel's nearest segment yet.
const NONE: u32 = u32::MAX;

/// A centre-line segment, with what its pixels need.
pub(crate) struct Seg {
    pub(crate) a: [f32; 2],
    pub(crate) d: [f32; 2],
    pub(crate) len: f32,
    pub(crate) inv_len2: f32,
    /// Arc length at its start.
    pub(crate) arc: f32,
    pub(crate) half: [f32; 2],
    pub(crate) pressure: [f32; 2],
    /// Its pixel rectangle (end exclusive).
    pub(crate) i: [usize; 2],
    pub(crate) j: [usize; 2],
    /// How far from it graphite can reach (content px).
    pub(crate) reach: f32,
}

/// [pencil_coverage] with the numbers of [look].
pub fn pencil_coverage_with(r: &crate::ink::Ribbon, px: f32, look: &Look) -> Option<Coverage> {
    build(r, px, look, true, 0)
}

/// A pencil stroke still being drawn, as [pencil_coverage] will draw it once it is put down,
/// except that its end is not faded yet (the lead is still on the paper). When the image would
/// have more than [max_pixels] pixels (0: no limit) it is built that much coarser, so a huge
/// stroke stays quick to show while it grows.
pub fn pencil_coverage_wet(r: &crate::ink::Ribbon, px: f32, max_pixels: usize) -> Option<Coverage> {
    pencil_coverage_wet_with(r, px, &Look::default(), max_pixels)
}

/// [pencil_coverage_wet] in [look].
pub fn pencil_coverage_wet_with(r: &crate::ink::Ribbon, px: f32, look: &Look, max_pixels: usize) -> Option<Coverage> {
    build(r, px, look, false, max_pixels)
}

fn build(r: &crate::ink::Ribbon, px: f32, look: &Look, lifted: bool, max_pixels: usize) -> Option<Coverage> {
    plan(r, px, look, lifted, max_pixels).map(|p| p.raster())
}

/// A pencil stroke ready to be drawn: its image's place and size, its centre line's segments and
/// everything about its look that is the same for all its pixels, worked out once (quick). Its
/// pixels are drawn on the processor by [Plan::raster], or on the graphics card (gpupencil.rs).
pub struct Plan {
    pub(crate) segs: Vec<Seg>,
    pub(crate) x0: f32,
    pub(crate) y0: f32,
    pub(crate) px: f32,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) gap: f32,
    pub(crate) hmax: f32,
    /// Which segments reach into each band of [BAND] rows.
    in_band: Vec<Vec<u32>>,
    pub(crate) shade: Shade,
}

/// The [Plan] of [pencil_coverage].
pub fn pencil_plan(r: &crate::ink::Ribbon, px: f32) -> Option<Plan> {
    plan(r, px, &Look::default(), true, 0)
}

/// The [Plan] of [pencil_coverage_with].
pub fn pencil_plan_with(r: &crate::ink::Ribbon, px: f32, look: &Look) -> Option<Plan> {
    plan(r, px, look, true, 0)
}

/// The [Plan] of [pencil_coverage_wet].
pub fn pencil_plan_wet(r: &crate::ink::Ribbon, px: f32, max_pixels: usize) -> Option<Plan> {
    plan(r, px, &Look::default(), false, max_pixels)
}

fn plan(r: &crate::ink::Ribbon, px: f32, look: &Look, lifted: bool, max_pixels: usize) -> Option<Plan> {
    let n = r.centre.len();
    if n == 0 {
        return None;
    }
    let px = if px.is_finite() && px > 0.0 { px } else { 1.0 };
    // As far as graphite can reach from the centre line: the frayed edge of a tilted lead, at
    // full pressure (1.75 × 1.2 half widths, see [Look::thick] and [tilted]).
    let reach = |h: f32| h * 2.15 + px;
    let hmax = r.half.iter().cloned().fold(0.0f32, f32::max).max(0.3);
    // Room round the line for the dent's soft spread (two blurs of its radius).
    let pad = if look.dent > 0.0 { 2.0 * hmax * look.dent_spread + px } else { 0.0 };
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (c, &h) in r.centre.iter().zip(&r.half) {
        x0 = x0.min(c[0] - reach(h) - pad);
        y0 = y0.min(c[1] - reach(h) - pad);
        x1 = x1.max(c[0] + reach(h) + pad);
        y1 = y1.max(c[1] + reach(h) + pad);
    }
    let mut px = px.max((x1 - x0).max(y1 - y0) / 8188.0);
    if max_pixels > 0 {
        let area = (x1 - x0) * (y1 - y0);
        px = px.max((area / max_pixels as f32).sqrt() * 1.01);
    }
    // On whole pixels of px, so the images of overlapping strokes share one grid (layering.rs).
    let (x0, y0) = ((x0 / px).floor() * px, (y0 / px).floor() * px);
    let width = (((x1 - x0) / px).ceil() as usize).max(1);
    let height = (((y1 - y0) / px).ceil() as usize).max(1);
    let pr = |k: usize| r.pressure.get(k).copied().unwrap_or(0.5);
    // Fewer, longer segments: points that lie (within a fraction of a pixel) on the line between
    // their neighbours, with width and pressure changing evenly, are left out. A pixel then
    // measures against a few segments instead of a dozen short ones; the line is the same.
    let keep = simplified(r, (px * 0.2).max(0.01), 12.0 * hmax);
    let mut segs = Vec::with_capacity(keep.len());
    let mut arc = 0.0f32;
    for w in 0..if keep.len() == 1 { 1 } else { keep.len() - 1 } {
        let (k, k1) = (keep[w], keep[(w + 1).min(keep.len() - 1)]);
        let (a, b) = (r.centre[k], r.centre[k1]);
        let (ha, hb) = (r.half[k], r.half[k1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let m = reach(ha.max(hb));
        let i0 = (((a[0].min(b[0]) - m - x0) / px).floor().max(0.0)) as usize;
        let i1 = (((a[0].max(b[0]) + m - x0) / px).ceil() as usize).min(width);
        let j0 = (((a[1].min(b[1]) - m - y0) / px).floor().max(0.0)) as usize;
        let j1 = (((a[1].max(b[1]) + m - y0) / px).ceil() as usize).min(height);
        let inv_len2 = if len > 1e-6 { 1.0 / (len * len) } else { 0.0 };
        segs.push(Seg { a, d, len, inv_len2, arc, half: [ha, hb], pressure: [pr(k), pr(k1)], i: [i0, i1], j: [j0, j1], reach: m });
        arc += len;
    }
    // Which segments reach into each band of rows.
    let bands = height.div_ceil(BAND);
    let mut in_band: Vec<Vec<u32>> = vec![Vec::new(); bands];
    for (k, sg) in segs.iter().enumerate() {
        if sg.j[0] >= sg.j[1] {
            continue;
        }
        let (b0, b1) = (sg.j[0] / BAND, ((sg.j[1] - 1) / BAND).min(bands - 1));
        for band in &mut in_band[b0..=b1] {
            band.push(k as u32);
        }
    }
    let shade = Shade::new(r, px, look, arc, lifted);
    Some(Plan { segs, x0, y0, px, width, height, gap: 3.0 * (hmax * 1.3 + px), hmax, in_band, shade })
}

impl Plan {
    /// The image's size in pixels.
    pub fn size(&self) -> [usize; 2] {
        [self.width, self.height]
    }

    /// Where the image lies: its top left corner in content px, and content px a pixel.
    pub fn place(&self) -> (f32, f32, f32) {
        (self.x0, self.y0, self.px)
    }

    /// The stroke's coverage image, drawn on the processor.
    pub fn raster(&self) -> Coverage {
        let Plan { segs, x0, y0, px, width, height, gap, hmax, in_band, shade } = self;
        let (x0, y0, px, width, height, hmax) = (*x0, *y0, *px, *width, *height, *hmax);
        let mut alpha = vec![0u8; width * height];
        let frame = Frame { segs, x0, y0, px, width, gap: *gap };
        let work = |b: usize, rows: &mut [u8], buf: &mut Buf| frame.band(b, &in_band[b], rows, buf, shade);
        let threads = if width * height < ALONE { 1 } else { std::thread::available_parallelism().map_or(1, |t| t.get()).min(in_band.len()) };
        if threads <= 1 {
            let mut buf = Buf::default();
            for (b, rows) in alpha.chunks_mut(width * BAND).enumerate() {
                work(b, rows, &mut buf);
            }
        } else {
            let queue = std::sync::Mutex::new(alpha.chunks_mut(width * BAND).enumerate());
            std::thread::scope(|sc| {
                for _ in 0..threads {
                    sc.spawn(|| {
                        let mut buf = Buf::default();
                        loop {
                            let next = queue.lock().map(|mut q| q.next());
                            let Ok(Some((b, rows))) = next else { break };
                            work(b, rows, &mut buf);
                        }
                    });
                }
            });
        }
        let relief = relief(&alpha, width, height, px, hmax, &shade.look);
        Coverage { x0, y0, px, width, height, alpha, relief }
    }
}

/// The points of [r] to keep as segment ends: from each kept point, the furthest next point
/// (at most [longest] content px on) such that every point between lies within [tol] content px
/// of the straight line, its half width within [tol] and its pressure within 0.02 of a straight
/// change.
fn simplified(r: &crate::ink::Ribbon, tol: f32, longest: f32) -> Vec<usize> {
    let n = r.centre.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let pr = |k: usize| r.pressure.get(k).copied().unwrap_or(0.5);
    let fits = |i: usize, j: usize| {
        let (a, b) = (r.centre[i], r.centre[j]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len > longest {
            return false;
        }
        (i + 1..j).all(|k| {
            let c = r.centre[k];
            let e = [c[0] - a[0], c[1] - a[1]];
            let t = if len > 1e-6 { ((e[0] * d[0] + e[1] * d[1]) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
            let off = ((e[0] - d[0] * t).powi(2) + (e[1] - d[1] * t).powi(2)).sqrt();
            // Along the chord, the point's share of the way, for width and pressure.
            let u = (k - i) as f32 / (j - i) as f32;
            let u = if len > 1e-6 { t } else { u };
            off <= tol
                && (r.half[k] - (r.half[i] + (r.half[j] - r.half[i]) * u)).abs() <= tol
                && (pr(k) - (pr(i) + (pr(j) - pr(i)) * u)).abs() <= 0.02
        })
    };
    let mut keep = vec![0];
    let mut i = 0;
    while i < n - 1 {
        let mut j = i + 1;
        while j + 1 < n && j - i < 48 && fits(i, j + 1) {
            j += 1;
        }
        keep.push(j);
        i = j;
    }
    keep
}

/// One band's stroke frame: per pixel, the squared distance to the nearest segment, which one,
/// and how far along it.
#[derive(Default)]
struct Buf {
    /// Per pixel, the nearest point of each of two passes of the lead (a stroke crossing itself
    /// passes over the same spot twice): squared distance, segment, how far along it, and the
    /// arc length there.
    pass: [Pass; 2],
}

#[derive(Default)]
struct Pass {
    d2: Vec<f32>,
    seg: Vec<u32>,
    t: Vec<f32>,
    s: Vec<f32>,
}

impl Pass {
    fn reset(&mut self, n: usize) {
        self.d2.clear();
        self.d2.resize(n, f32::MAX);
        self.seg.clear();
        self.seg.resize(n, NONE);
        self.t.resize(n, 0.0);
        self.s.resize(n, 0.0);
    }

    fn set(&mut self, at: usize, d2: f32, seg: u32, t: f32, s: f32) {
        self.d2[at] = d2;
        self.seg[at] = seg;
        self.t[at] = t;
        self.s[at] = s;
    }
}

struct Frame<'a> {
    segs: &'a [Seg],
    x0: f32,
    y0: f32,
    px: f32,
    width: usize,
    /// Points of the stroke further apart than this along it (content px) are different passes
    /// of the lead: where both cover a pixel, it gets graphite twice. Nearer, they are the same
    /// pass (as round a turn).
    gap: f32,
}

impl Frame<'_> {
    /// Band [b] (its pixels [rows]), from the segments [near] that reach into it.
    fn band(&self, b: usize, near: &[u32], rows: &mut [u8], buf: &mut Buf, shade: &Shade) {
        if near.is_empty() {
            return;
        }
        let (w, px) = (self.width, self.px);
        let h = rows.len() / w;
        let jb = b * BAND;
        for p in &mut buf.pass {
            p.reset(w * h);
        }
        let [one, two] = &mut buf.pass;
        let gap = self.gap;
        // Each pixel keeps the nearest point of the pass that reaches it first, and of a second
        // pass (further along the stroke by more than [gap]); with three, the nearest two.
        let (mut lo, mut hi) = (w, 0);
        for &k in near {
            let sg = &self.segs[k as usize];
            let (j0, j1) = (sg.j[0].max(jb), sg.j[1].min(jb + h));
            lo = lo.min(sg.i[0]);
            hi = hi.max(sg.i[1]);
            for j in j0..j1 {
                let y = self.y0 + (j as f32 + 0.5) * px;
                let py = y - sg.a[1];
                let row = (j - jb) * w;
                // Only the pixels of this row near the segment: within its reach of the line
                // through it (a band across a slanting segment, narrower than its box).
                let (mut i0, mut i1) = (sg.i[0], sg.i[1]);
                if sg.d[1].abs() > 1e-6 {
                    let (c, wd) = (sg.a[0] + sg.d[0] * py / sg.d[1], (sg.reach * sg.len / sg.d[1]).abs());
                    let lo = ffloor((c - wd - self.x0) / px).max(0.0) as usize;
                    let hi = ffloor((c + wd - self.x0) / px).max(0.0) as usize + 2;
                    i0 = i0.max(lo);
                    i1 = i1.min(hi);
                }
                for i in i0..i1 {
                    let px_ = self.x0 + (i as f32 + 0.5) * px - sg.a[0];
                    let t = ((px_ * sg.d[0] + py * sg.d[1]) * sg.inv_len2).clamp(0.0, 1.0);
                    let (ex, ey) = (px_ - sg.d[0] * t, py - sg.d[1] * t);
                    let d2 = ex * ex + ey * ey;
                    let at = row + i;
                    let s = sg.arc + t * sg.len;
                    if one.seg[at] == NONE || (s - one.s[at]).abs() < gap {
                        if d2 < one.d2[at] {
                            one.set(at, d2, k, t, s);
                        }
                    } else if two.seg[at] == NONE || (s - two.s[at]).abs() < gap {
                        if d2 < two.d2[at] {
                            two.set(at, d2, k, t, s);
                        }
                    } else if d2 < one.d2[at].max(two.d2[at]) {
                        if one.d2[at] > two.d2[at] {
                            one.set(at, d2, k, t, s);
                        } else {
                            two.set(at, d2, k, t, s);
                        }
                    }
                }
            }
        }
        for jj in 0..h {
            let y = self.y0 + ((jb + jj) as f32 + 0.5) * px;
            let row = jj * w;
            for i in lo..hi {
                let at = row + i;
                if buf.pass[0].seg[at] == NONE {
                    continue;
                }
                let x = self.x0 + (i as f32 + 0.5) * px;
                // Graphite laid twice where the stroke crosses itself: one layer over the other.
                let (mut clear, mut both) = (1.0f32, 0.0f32);
                let (mut laid, mut sheen, mut shadow) = (0.0f32, 0.0f32, 0.0f32);
                // The darkest single pass, to keep only [Look::cross] of what a crossing adds.
                let (mut most, mut thickest) = (0.0f32, 0.0f32);
                for pass in &buf.pass {
                    let k = pass.seg[at];
                    if k == NONE {
                        continue;
                    }
                    let sg = &self.segs[k as usize];
                    let t = pass.t[at];
                    let d = pass.d2[at].sqrt();
                    // Which side of the line, for the across-the-stroke grain.
                    let off = if sg.len > 1e-6 { (sg.d[0] * (y - sg.a[1]) - sg.d[1] * (x - sg.a[0])) / sg.len } else { d };
                    let half = sg.half[0] + (sg.half[1] - sg.half[0]) * t;
                    let p = sg.pressure[0] + (sg.pressure[1] - sg.pressure[0]) * t;
                    // The side of the line this pixel is on, against where the hand tilts the lead.
                    let fray = if sg.len > 1e-6 {
                        let toward = (-sg.d[1] * shade.hand[0] + sg.d[0] * shade.hand[1]) / sg.len;
                        0.5 + 0.5 * shade.look.lean * (off.signum() * toward).clamp(-1.0, 1.0)
                    } else {
                        0.5
                    };
                    let spot = Spot { x, y, s: pass.s[at], off, d, half, p, fray };
                    if shade.look.physical {
                        // Each pass lays its graphite; layers add up, and seen through, graphite
                        // darkens as 1 - e^-thickness. A pass in a new direction meets faces the
                        // first left bare, so it darkens more than a second pass the same way.
                        let dir = if sg.len > 1e-6 { [sg.d[0] / sg.len, sg.d[1] / sg.len] } else { [1.0, 0.0] };
                        let (t, sh, dark) = shade.deposit(spot, dir);
                        laid += t;
                        thickest = thickest.max(t);
                        sheen = sheen.max(sh);
                        shadow = shadow.max(dark);
                        if shade.look.blend >= 1.0 {
                            continue;
                        }
                    }
                    let a = shade.pixel(spot);
                    most = most.max(a);
                    both = if clear < 1.0 { (1.0 - clear) * a } else { 0.0 };
                    clear *= 1.0 - a;
                }
                let cross = shade.look.cross;
                let looks = 1.0 - clear + shade.look.overlap * both;
                let looks = most + cross * (looks - most);
                let a = if shade.look.physical {
                    let w = shade.look.blend.clamp(0.0, 1.0);
                    // Graphite, and the shadowed paper showing between it.
                    let one = 1.0 - fexp_neg(-thickest);
                    let c = (one + cross * (1.0 - fexp_neg(-laid) - one)) * (1.0 - sheen);
                    w * (c + (1.0 - c) * shadow) + (1.0 - w) * looks.clamp(0.0, 1.0)
                } else {
                    looks
                };
                rows[at] = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
}

/// A pixel in the stroke's frame: at content point ([x], [y]), [s] along the stroke and [off] off
/// its centre line ([d] away), where the stroke is [half] wide and pressed [p] hard.
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    s: f32,
    off: f32,
    d: f32,
    half: f32,
    p: f32,
    /// Which edge of the tilted lead this side of the line gets: 0 its crisp edge, 1 its frayed
    /// flank, 0.5 neither (as with no tilt).
    fray: f32,
}

/// Everything about a stroke's look that is the same for all its pixels, worked out once.
pub(crate) struct Shade {
    pub(crate) look: Look,
    /// Unit vector from the tip towards the hand.
    pub(crate) hand: [f32; 2],
    pub(crate) g: &'static [[f32; 2]; 256],
    pub(crate) streak: Octaves,
    pub(crate) tooth: Octaves,
    pub(crate) photo: (&'static PhotoGrain, Lod),
    pub(crate) paper: (&'static PhotoGrain, Lod),
    pub(crate) grain: (&'static Grain, Lod),
    /// The paper's height field, for the deposit model (only built for it).
    pub(crate) height: Option<(&'static crate::tooth::Tooth, crate::tooth::ToothLod)>,
    /// The line's width factor at pressures 0, 1/32, … 1 ([Look::thin] to [Look::thick]).
    pub(crate) widths: [f32; 33],
    /// Where along the photo's strips this stroke starts: a different place for every stroke.
    pub(crate) seed: f32,
    /// Along the stroke, every [step] content px: how wide it is drawn (taper and ragged edge,
    /// times the half width) and how dark its ends are.
    pub(crate) step: f32,
    pub(crate) along: Vec<[f32; 2]>,
}

impl Shade {
    fn new(r: &crate::ink::Ribbon, px: f32, look: &Look, total: f32, lifted: bool) -> Shade {
        let l = *look;
        let g = gradients();
        let hmax = r.half.iter().cloned().fold(0.0f32, f32::max).max(0.3);
        // The ends: where the lead is set down it comes in quickly; where it is lifted it trails off.
        let set = (hmax * l.set).min(total * 0.2).max(1e-3);
        let lift = (hmax * l.lift).min(total * 0.35).max(1e-3);
        // Fine enough for the finest of these (the ragged edge's short wander).
        let step = (hmax * 0.07).max(0.02);
        // Where the lead leaves the paper: the stroke's end once it is lifted; while it is still
        // being drawn, nowhere yet.
        let gone = if lifted { total } else { total + 1e6 };
        let along = (0..=((total / step).ceil() as usize + 1))
            .map(|k| {
                let s = k as f32 * step;
                let narrow = 1.0 - l.taper * (1.0 - smoothstep(0.0, lift * 1.5, gone - s));
                // A ragged edge: the half width wanders along the stroke.
                let ragged = 1.0 + l.ragged * (0.7 * perlin_with(g, s / (hmax * 2.5), 0.5, 11) + 0.3 * perlin_with(g, s / (hmax * 0.7), 0.5, 12));
                let ends = (0.55 + 0.45 * smoothstep(0.0, set, s)) * (0.3 + 0.7 * smoothstep(0.0, lift, gone - s));
                [narrow * ragged, ends]
            })
            .collect();
        let seed = ((r.centre[0][0] * 12.9898 + r.centre[0][1] * 78.233).sin() * 43758.547).fract().abs() * 4000.0;
        let fz = l.fleck_size / TEXEL;
        let (photo, paper, grain) = (PhotoGrain::shared(), PhotoGrain::paper(), Grain::shared());
        Shade {
            look: l,
            hand: [l.hand.to_radians().cos(), l.hand.to_radians().sin()],
            g,
            streak: Octaves::new(l.octaves, l.gain, px / l.streak_across, 21),
            tooth: Octaves::new(l.octaves, l.gain, px / l.tooth, 22),
            photo: (photo, photo.lod(px / l.photo_texel)),
            paper: (paper, paper.lod(px / l.paper_texel)),
            grain: (grain, grain.lod(px / fz)),
            height: l.physical.then(|| {
                let t = crate::tooth::Tooth::shared();
                (t, t.lod(px))
            }),
            widths: std::array::from_fn(|k| l.thin + (l.thick - l.thin) * (k as f32 / 32.0).powf(l.width_power)),
            seed,
            step,
            along,
        }
    }

    /// The line's width factor at pressure [p] (0..1), from [widths].
    #[inline]
    fn widen(&self, p: f32) -> f32 {
        let u = p.clamp(0.0, 1.0) * 32.0;
        let k = (u as usize).min(31);
        let f = u - k as f32;
        self.widths[k] + (self.widths[k + 1] - self.widths[k]) * f
    }

    /// The deposit model: graphite laid at one pixel by one pass of the lead moving along [dir]
    /// (a unit vector), as (thickness in optical depths, sheen 0..1).
    ///
    /// The paper is a height field (tooth.rs), the lead a soft plane pressed into it. Its load
    /// sets how deep it reaches: lightly only the tallest peaks and fibres touch it, hard it
    /// reaches into the valleys too. Where it touches, it wears graphite off in proportion to the
    /// load (Archard's law of wear), more on the faces of the bumps that face its motion. Crumbs
    /// it drags along smear into the valleys, more the harder it presses.
    #[inline]
    fn deposit(&self, at: Spot, dir: [f32; 2]) -> (f32, f32, f32) {
        let Spot { x, y, s, off, d, half, p, fray } = at;
        let l = &self.look;
        let u = s / self.step;
        let k = (u as usize).min(self.along.len() - 2);
        let f = u - k as f32;
        let (a0, a1) = (self.along[k], self.along[k + 1]);
        let (wide, ends) = (a0[0] + (a1[0] - a0[0]) * f, a0[1] + (a1[1] - a0[1]) * f);
        let p = p.clamp(0.0, 1.0);
        let h = half.max(0.3) * self.widen(p) * wide;
        let r = d / h;
        // The load across the lead's face: full in its flat middle, falling off at its edge (and a
        // little beyond, where it only brushes the tallest fibres): sharply on the crisp side,
        // slowly on the frayed one.
        let (e0, e1) = tilted(fray, (0.88, 1.02), (l.core_from, 1.4), (0.3, 1.75));
        if r >= e1 {
            return (0.0, 0.0, 0.0);
        }
        let face_load = 1.0 - smoothstep(e0, e1, r);
        // The tip's own ridges drag streaks along the stroke.
        let ridges = 1.0 + 0.35 * self.streak.at(self.g, s / l.streak_along, off / l.streak_across);
        let load = face_load * ends * l.press * (l.load_from + (l.load_to - l.load_from) * p) * ridges;
        if load <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        // The paper under the pixel: its height and the slope against the lead's motion.
        let Some((tooth, lod)) = &self.height else { return (0.0, 0.0, 0.0) };
        let [hgt, gx, gy] = tooth.at(lod, x, y);
        let spread = lod.spread;
        let facing = -(gx * dir[0] + gy * dir[1]);
        // How deep the lead reaches at this load. Zoomed out a pixel sees many bumps averaged: the
        // height spread lost to averaging softens the contact, so the share touched stays right.
        let level = l.reach_top + (l.reach_bottom - l.reach_top) * load.min(1.2);
        let soft = (l.reach_soft * l.reach_soft + (1.0 - spread * spread).max(0.0)).sqrt();
        let touched = smoothstep(level - soft, level + soft, hgt + l.face * 0.5 * facing * spread);
        // The graphite's own flakes (from the photo of the owner's strokes).
        let flakes = 1.0 - self.photo.0.sample_at(&self.photo.1, (s + self.seed) / l.photo_texel, off / l.photo_texel) / 186.0 * l.photo * 2.0;
        let broad = 1.0 + l.uneven * perlin_with(self.g, x / l.uneven_size, y / l.uneven_size, 23);
        let laid = (l.deposit * load * touched * (1.0 + l.face * 0.5 * facing.clamp(-1.0, 1.0)).max(0.0) + l.smear * load * smoothstep(0.55, 1.2, load)) * flakes.max(0.0) * broad;
        // Specular: graphite pressed flat on a peak is a tiny mirror. Lit from the top left, the
        // peaks' sides turned towards the light glint, only under a heavy load.
        let toward = ((gx + gy) * std::f32::consts::FRAC_1_SQRT_2 * spread).clamp(0.0, 2.0);
        let sheen = l.sheen * smoothstep(0.6, 1.1, load) * smoothstep(0.3, 1.6, hgt) * smoothstep(0.4, 1.4, toward);
        // Shadow: light falls from the top left, low over the paper; slopes turned away from
        // it (down and to the right) and deep valleys lie in shade. Only under the line, where
        // the lead pressed the paper and its valleys show between the graphite.
        let away = (-(gx + gy) * std::f32::consts::FRAC_1_SQRT_2 * spread).clamp(0.0, 1.0);
        let deep = smoothstep(-0.5, 1.2, -hgt) * spread;
        let shadow = l.shadow * face_load * ends * (0.6 * away + 0.4 * deep).min(1.0);
        (laid.max(0.0), sheen, shadow)
    }

    /// One pixel's coverage, 0..1.
    #[inline]
    fn pixel(&self, at: Spot) -> f32 {
        let Spot { x, y, s, off, d, half, p, fray } = at;
        let l = &self.look;
        let u = s / self.step;
        let k = (u as usize).min(self.along.len() - 2);
        let f = u - k as f32;
        let (a0, a1) = (self.along[k], self.along[k + 1]);
        let (wide, ends) = (a0[0] + (a1[0] - a0[0]) * f, a0[1] + (a1[1] - a0[1]) * f);
        // Pressing harder sinks the lead into the paper: wider, and much darker.
        let p = p.clamp(0.0, 1.0);
        let h = half.max(0.3) * self.widen(p) * wide;
        let mut r = d / h;
        let fz = l.fleck_size / TEXEL;
        if l.fuzz > 0.0 && r > 0.5 && r < 1.6 + l.fuzz {
            // Fibres: the edge pulled in and out by the paper's finest grain, fixed on the page;
            // most on the frayed side of the tilted lead.
            let fibre = self.grain.0.sample_at(&self.grain.1, x / fz + 13.0, y / fz + 29.0);
            r -= l.fuzz * 2.0 * fray * ((fibre - 0.65) / 0.09).clamp(-2.0, 2.0) * 0.5 * smoothstep(0.5, 1.0, r);
        }
        let (e0, e1) = tilted(fray, (0.88, 0.98), (l.core_from, l.core_to), (0.32, 1.3));
        if r >= e1.max(1.35) {
            return 0.0;
        }
        let core = 1.0 - smoothstep(e0, e1, r);
        let press = core * ends * l.press * (l.dark_from + (l.dark_to - l.dark_from) * p);
        if press <= 0.0 {
            return 0.0;
        }
        // The drag streaks, in the stroke's own frame, and the paper's tooth, fixed on the page.
        let streak = self.streak.at(self.g, s / l.streak_along, off / l.streak_across);
        let tooth = self.tooth.at(self.g, x / l.tooth, y / l.tooth);
        let noise = l.streak_mix * streak + (1.0 - l.streak_mix) * tooth;
        // Graphite fills the paper's tooth the harder the lead presses: an even tone where it
        // presses hard, only the tooth's peaks taking graphite where it presses lightly.
        let grain = l.grit * (0.35 + 0.65 * (1.0 - press)) * smoothstep(0.0, 0.25, press);
        let light = smoothstep(0.0, 0.2, press);
        // The photo's grain: grey levels on paper, as coverage (darker is more graphite). It shows
        // more where the lead presses lightly, as the paper's tooth does.
        let photo = -self.photo.0.sample_at(&self.photo.1, (s + self.seed) / l.photo_texel, off / l.photo_texel) / 186.0;
        let photo = photo * l.photo * (1.0 + 1.5 * (1.0 - press)) * light;
        // The paper is never even: its bumps (fixed on the page, shared by every stroke) take more
        // graphite or less, most where the lead presses lightly; and broad patches take a little
        // more or less all over.
        let bump = self.paper.0.sample_at(&self.paper.1, x / l.paper_texel, y / l.paper_texel);
        let paper = l.paper * bump * (0.5 + 0.5 * (1.0 - press)) * light;
        let broad = 1.0 + l.uneven * perlin_with(self.g, x / l.uneven_size, y / l.uneven_size, 23);
        // The finest artefacts: a single fibre's peak left clean, a crumb of graphite caught in a
        // pit. Half round and fixed on the page (where the paper's fibres are), half drawn out
        // along the stroke (crumbs dragged by the lead). Mip-mapped, so far out they average away.
        let round = self.grain.0.sample_at(&self.grain.1, x / fz, y / fz);
        let dragged = self.grain.0.sample_at(&self.grain.1, s / (fz * 2.5) + 51.0, off / fz + 77.0);
        let fine = (0.5 * round + 0.5 * dragged - 0.65) / 0.09;
        let glints = l.glint * smoothstep(l.glint_from, l.glint_from + 0.9, fine);
        let flecks = l.fleck * (0.25 * fine - glints + 0.5 * smoothstep(0.9, 1.8, -fine)) * light;
        let a = (l.max * press + grain * noise + photo + paper + flecks) * broad;
        // Graphite saturates softly: past the knee it nears full coverage without reaching it.
        let k = l.knee;
        let a = if a > k && k < 1.0 { k + (1.0 - k) * (1.0 - fexp_neg(-(a - k) / (1.0 - k))) } else { a };
        a.clamp(0.0, 1.0)
    }
}

/// How strongly the pressed-down paper shades at most: the share of black (shadow) or white
/// (light) laid over the paper where [Coverage::relief] is ±127.
pub const RELIEF: f32 = 0.25;

/// The paper under a pencil line, pressed down: a soft dent following the graphite (its coverage
/// blurred over [Look::dent_spread] half widths, [Look::dent] content px deep), lit from the top
/// left, so the dent's upper-left wall is in shadow and its lower-right wall catches the light.
pub(crate) fn relief(alpha: &[u8], w: usize, h: usize, px: f32, hmax: f32, look: &Look) -> Vec<i8> {
    if look.dent <= 0.0 || w < 3 || h < 3 {
        return Vec::new();
    }
    let mut z: Vec<f32> = alpha.iter().map(|&a| a as f32 / 255.0).collect();
    // Two box blurs each way: close to a Gaussian, linear in the pixels however wide.
    let r = ((hmax * look.dent_spread / px).round() as usize).clamp(1, 64);
    let mut tmp = vec![0.0f32; w.max(h)];
    for _ in 0..2 {
        for row in z.chunks_mut(w) {
            box_blur(row, r, &mut tmp);
        }
        let mut col = vec![0.0f32; h];
        for i in 0..w {
            for j in 0..h {
                col[j] = z[j * w + i];
            }
            box_blur(&mut col, r, &mut tmp);
            for j in 0..h {
                z[j * w + i] = col[j];
            }
        }
    }
    // Slope of the paper (content px down per content px across), and the light from the top
    // left, raised 45°: a wall facing it is lit, one facing away is in shadow.
    let k = look.dent / (2.0 * px);
    let mut out = vec![0i8; w * h];
    for j in 1..h - 1 {
        for i in 1..w - 1 {
            let at = j * w + i;
            let gx = (z[at + 1] - z[at - 1]) * k;
            let gy = (z[at + w] - z[at - w]) * k;
            // The surface is -dent·z: its normal leans along (gx, gy). Light from (-1, -1).
            let lit = -(gx + gy) * std::f32::consts::FRAC_1_SQRT_2;
            // Gone by the image's edges, so no edge of it ever shows.
            let edge = (i.min(w - 1 - i).min(j).min(h - 1 - j)) as f32 / 3.0;
            out[at] = (lit.min(edge.min(1.0) * RELIEF).max(-edge.min(1.0) * RELIEF) / RELIEF * 127.0).round() as i8;
        }
    }
    out
}

/// A running-mean blur of [v] over 2·[r] + 1 values, the ends held.
fn box_blur(v: &mut [f32], r: usize, tmp: &mut [f32]) {
    let n = v.len();
    let tmp = &mut tmp[..n];
    tmp.copy_from_slice(v);
    let at = |i: isize| tmp[i.clamp(0, n as isize - 1) as usize];
    let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
    let norm = 1.0 / (2 * r + 1) as f32;
    for (i, out) in v.iter_mut().enumerate() {
        *out = sum * norm;
        sum += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
    }
}

/// A pencil stroke's image ready to draw: premultiplied RGBA, the graphite ([rgb] at [opacity]
/// times the coverage) over the pressed-down paper's light and shadow.
pub fn pencil_rgba(c: &Coverage, rgb: [u8; 3], opacity: f32) -> Vec<[u8; 4]> {
    c.alpha
        .iter()
        .enumerate()
        .map(|(k, &a)| {
            let a = a as f32 / 255.0 * opacity;
            let v = c.relief.get(k).map_or(0.0, |&r| r as f32 / 127.0 * RELIEF);
            // The paper's shading: white for light, black for shadow, v strong.
            let (sr, sa) = if v >= 0.0 { (v, v) } else { (0.0, -v) };
            let px = |g: u8| ((g as f32 / 255.0 * a + sr * (1.0 - a)) * 255.0 + 0.5) as u8;
            [px(rgb[0]), px(rgb[1]), px(rgb[2]), ((a + sa * (1.0 - a)) * 255.0 + 0.5) as u8]
        })
        .collect()
}
