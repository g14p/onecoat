// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! Ink: turns a stroke's samples into the variable-width ribbon xnotes draws. A port of the core of
//! `StrokeEngine.build` (docs/xnote-format/06-rendering.md): low-pass smoothing over arc length,
//! the logistic pressure curve, held ends for pen and highlighter, and the calligraphy direction
//! term, the taper pen and the speed pen. The calligraphy nib's head/reversal rules are not
//! ported yet. `tests/conformance.rs` holds the Android app's own StrokeEngine vectors.

use crate::note::Stroke;

/// Low-pass length in content px: REFERENCE_SPACING * (1 - ALPHA) / ALPHA (StrokeEngine.SMOOTH_LEN).
pub const SMOOTH_LEN: f64 = 1.5;
const PRESSURE_CURVE_K: f64 = 8.0;
const CAP_HOLD_SAMPLES: usize = 4;
const MIN_DIRECTION: f64 = 0.1;
const CAP_SEGMENTS: usize = 12;
/// Taper pen: strokes with less arc than this (at 100 % zoom) are not tapered.
const TAPER_MIN_LEN: f64 = 8.0;
const TAPER_TAIL: f64 = 0.01;
/// Speed pen: the default top speed in dp/ms, where the line is thinnest (StrokeEngine.SPEED_HI).
pub const SPEED_HI: f64 = 0.6;
/// Speed pen: half the moving time (ms) the nib's speed is measured over around each sample.
const SPEED_WINDOW_MS: f64 = 25.0;
/// Speed pen: a step crossed slower than this fraction of the top speed counts as holding still.
const SPEED_FLOOR: f64 = 0.1;
/// Speed pen: the default blur of the width along the path, in pen widths (the bell's sigma).
pub const DEFAULT_SPEED_SMOOTHING: f64 = 0.25;
/// Speed pen: how many sigmas the blur's bell reaches either side of a point.
const SPEED_BLUR_REACH: f64 = 3.0;

/// The smoothed centreline and the half width at each point, in content px.
#[derive(Debug, Clone, PartialEq)]
pub struct Ribbon {
    pub centre: Vec<[f32; 2]>,
    pub half: Vec<f32>,
    /// The smoothed pen pressure at each centre point, 0..1 (empty: not known, taken as 0.5).
    pub pressure: Vec<f32>,
}

/// The pressure response: an S-curve through (0,0), (0.5,0.5) and (1,1). `k <= 0` is linear.
pub fn logistic_ease(x: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return x;
    }
    let s = |t: f64| 1.0 / (1.0 + (-t).exp());
    let (lo, hi) = (s(-k / 2.0), s(k / 2.0));
    (s(k * (x - 0.5)) - lo) / (hi - lo)
}

/// The one-pole low-pass measured in travel (StrokeEngine.emaByArc): its lag is `lambda` px
/// whatever the sample spacing.
fn ema_by_arc(v: &[f64], steps: &[f64], lambda: f64) -> Vec<f64> {
    if v.is_empty() || lambda <= 0.0 {
        return v.to_vec();
    }
    let mut out = vec![v[0]; v.len()];
    for i in 1..v.len() {
        let d = steps[i];
        out[i] = if d <= 1e-9 {
            out[i - 1]
        } else {
            let decay = (-d / lambda).exp();
            let slope = (v[i] - v[i - 1]) * lambda * (1.0 - decay) / d;
            decay * out[i - 1] + v[i] - decay * v[i - 1] - slope
        };
    }
    out
}

/// Half width at a point (StrokeEngine.halfWidth): the pressure curve, the min factor [m], and the
/// calligraphy term `1 + ds·ty` floored at 0.1.
pub fn half_width(base: f64, pressure_enabled: bool, m: f64, ds: f64, pressure: f64, ty: f64) -> f64 {
    let p = if pressure_enabled { logistic_ease(pressure, PRESSURE_CURVE_K) } else { 1.0 };
    base * (m + (1.0 - m) * p) * (1.0 + ds * ty).max(MIN_DIRECTION) / 2.0
}

/// Hermite smoothstep: 0 below [lo], 1 above [hi], an S-curve between (StrokeEngine.smoothstep).
fn smoothstep(lo: f64, hi: f64, x: f64) -> f64 {
    if hi <= lo {
        return if x >= hi { 1.0 } else { 0.0 };
    }
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Raw arc at moving time [x], read linearly between the samples either side (StrokeEngine.arcAt).
fn arc_at(tau: &[f64], cum: &[f64], x: f64, cursor: &mut usize) -> f64 {
    let n = tau.len();
    let mut k = *cursor;
    while k < n - 1 && tau[k] < x {
        k += 1;
    }
    *cursor = k;
    if k == 0 || tau[k] < x {
        return cum[k];
    }
    let t0 = tau[k - 1];
    let span = tau[k] - t0;
    if span > 0.0 { cum[k - 1] + (cum[k] - cum[k - 1]) * (x - t0) / span } else { cum[k] }
}

/// The speed pen's width factor per sample (StrokeEngine.speedFactorsOver): raw travel per moving
/// ms in a centred window, made a factor by the speed curve, then blurred along [path] by [sigma].
#[allow(clippy::too_many_arguments)]
fn speed_factors_over(times: &[f64], steps: &[f64], path: &[f64], strength: f64, top: f64, sigma: f64, scale: f64) -> Vec<f64> {
    let n = steps.len();
    let mut out = vec![1.0; n];
    if strength <= 0.0 || n < 2 {
        return out;
    }
    let floor = if scale > 0.0 { SPEED_FLOOR * top / scale } else { 0.0 };
    let (mut tau, mut cum) = (vec![0.0; n], vec![0.0; n]);
    for i in 1..n {
        let dt = if times.len() == n { times[i] - times[i - 1] } else { 0.0 };
        let t = dt.max(0.0);
        tau[i] = tau[i - 1] + if floor > 0.0 { t.min(steps[i] / floor) } else { t };
        cum[i] = cum[i - 1] + steps[i];
    }
    let total = tau[n - 1];
    let (mut ca, mut cb) = (0usize, 0usize);
    let f: Vec<f64> = (0..n)
        .map(|i| {
            let v = if total <= 0.0 {
                0.0
            } else {
                let (mut a, mut b) = (tau[i] - SPEED_WINDOW_MS, tau[i] + SPEED_WINDOW_MS);
                if a < 0.0 {
                    b -= a;
                    a = 0.0;
                }
                if b > total {
                    a = (a - (b - total)).max(0.0);
                    b = total;
                }
                if b <= a { 0.0 } else { (arc_at(&tau, &cum, b, &mut cb) - arc_at(&tau, &cum, a, &mut ca)) / (b - a) }
            };
            1.0 - strength * smoothstep(0.0, top, v * scale)
        })
        .collect();
    if sigma <= 0.0 {
        return f;
    }
    // A triweight bell along the path, each sample weighted by the arc around it (StrokeEngine.blurAt).
    let reach = SPEED_BLUR_REACH * sigma;
    let mut lo = 0;
    for i in 0..n {
        let at = path[i];
        while lo < i && path[lo] < at - reach {
            lo += 1;
        }
        let (mut num, mut den) = (0.0, 0.0);
        let mut j = lo;
        while j < n {
            let d = path[j] - at;
            if d > reach {
                break;
            }
            let own = (if j > 0 { path[j] - path[j - 1] } else { 0.0 }) + (if j < n - 1 { path[j + 1] - path[j] } else { 0.0 });
            let u = d / reach;
            let q = 1.0 - u * u;
            let w = q * q * q * own;
            num += w * f[j];
            den += w;
            j += 1;
        }
        out[i] = if den > 0.0 { num / den } else { f[i] };
    }
    out
}

/// The speed pen's width factor per sample, worked out from [s]'s timing as xnotes keeps them at
/// pen-up (StrokeEngine.speedWidths).
pub fn speed_widths(s: &Stroke) -> Vec<f64> {
    let n = s.samples.len();
    let rx: Vec<f64> = s.samples.iter().map(|p| p[0]).collect();
    let ry: Vec<f64> = s.samples.iter().map(|p| p[1]).collect();
    let mut steps = vec![0.0; n];
    for i in 1..n {
        steps[i] = (rx[i] - rx[i - 1]).hypot(ry[i] - ry[i - 1]);
    }
    let lambda = SMOOTH_LEN * s.smooth_scale.max(0.0);
    let (sx, sy) = if s.straight { (rx, ry) } else { (ema_by_arc(&rx, &steps, lambda), ema_by_arc(&ry, &steps, lambda)) };
    let mut path = vec![0.0; n];
    for i in 1..n {
        path[i] = path[i - 1] + (sx[i] - sx[i - 1]).hypot(sy[i] - sy[i - 1]);
    }
    speed_factors_over(&s.times, &steps, &path, s.speed_strength, s.speed_top, s.speed_smoothing * s.base_width, s.speed_scale)
}

/// Taper pen width factors (StrokeEngine.taperFactors): full at the head, easing over the whole
/// stroke to [tip] of full at the end; all 1 for a stroke too short to taper.
fn taper_factors(cum: &[f64], tip: f64, smooth_scale: f64) -> Vec<f64> {
    let n = cum.len();
    let mut out = vec![1.0; n];
    let total = cum.last().copied().unwrap_or(0.0);
    if n < 2 || total < TAPER_MIN_LEN * smooth_scale.max(0.0) {
        return out;
    }
    let k = 2.0 * ((1.0 - TAPER_TAIL) / TAPER_TAIL).ln();
    for (o, c) in out.iter_mut().zip(cum) {
        *o = tip + (1.0 - tip) * logistic_ease((total - c) / total, k);
    }
    out
}

pub fn ribbon(s: &Stroke) -> Ribbon {
    let n = s.samples.len();
    if n == 0 {
        return Ribbon { centre: vec![], half: vec![], pressure: vec![] };
    }
    let rx: Vec<f64> = s.samples.iter().map(|p| p[0]).collect();
    let ry: Vec<f64> = s.samples.iter().map(|p| p[1]).collect();
    let rp: Vec<f64> = s.samples.iter().map(|p| p[2].clamp(0.0, 1.0)).collect();
    let mut steps = vec![0.0; n];
    for i in 1..n {
        steps[i] = (rx[i] - rx[i - 1]).hypot(ry[i] - ry[i - 1]);
    }
    let lambda = SMOOTH_LEN * s.smooth_scale.max(0.0);
    let (sx, sy) = if s.straight { (rx.clone(), ry.clone()) } else { (ema_by_arc(&rx, &steps, lambda), ema_by_arc(&ry, &steps, lambda)) };
    let mut sp = ema_by_arc(&rp, &steps, lambda);
    // Pen and highlighter land and lift light; hold the body width out to the ends.
    if (s.tool == "pen" || s.tool == "highlighter") && s.pressure_enabled {
        let w = CAP_HOLD_SAMPLES.min((n.saturating_sub(1)) / 2);
        if w >= 1 {
            let (head, tail) = (sp[w], sp[n - 1 - w]);
            for v in sp.iter_mut().take(w) {
                *v = v.max(head);
            }
            for v in sp.iter_mut().skip(n - w) {
                *v = v.max(tail);
            }
        }
    }
    let hw = |i: usize, ty: f64| -> f32 { half_width(s.base_width, s.pressure_enabled, s.pressure_min_factor, s.direction_strength, sp[i], ty) as f32 };
    if n == 1 {
        let ty = if s.direction_strength > 0.0 { 1.5 } else { 0.0 };
        return Ribbon { centre: vec![[sx[0] as f32, sy[0] as f32]], half: vec![hw(0, ty)], pressure: vec![sp[0] as f32] };
    }
    // Travel along the smoothed centreline: what the taper and the speed blur measure in.
    let mut cum = vec![0.0; n];
    for i in 1..n {
        cum[i] = cum[i - 1] + (sx[i] - sx[i - 1]).hypot(sy[i] - sy[i - 1]);
    }
    let taper = s.taper_enabled.then(|| taper_factors(&cum, s.taper_min_factor, s.smooth_scale));
    // Speed pen: the widths it kept at pen-up, or worked out from its timing.
    let speed = (s.speed_strength > 0.0 && (s.widths.len() == n || s.times.len() == n)).then(|| {
        if s.widths.len() == n {
            s.widths.clone()
        } else {
            speed_factors_over(&s.times, &steps, &cum, s.speed_strength, s.speed_top, s.speed_smoothing * s.base_width, s.speed_scale)
        }
    });
    let mut half = Vec::with_capacity(n);
    // The width depends on the tangent's y component; a degenerate tangent keeps the last one.
    let mut ty = 0.0;
    for i in 0..n {
        let (a, z) = (i.saturating_sub(1), (i + 1).min(n - 1));
        let (dx, dy) = (sx[z] - sx[a], sy[z] - sy[a]);
        let len = dx.hypot(dy);
        if len >= 1e-6 {
            ty = dy / len;
        }
        let mut h = hw(i, ty) as f64;
        if let Some(f) = &speed {
            h *= f[i];
        }
        if let Some(t) = &taper {
            h *= t[i];
        }
        half.push(h as f32);
    }
    Ribbon { centre: sx.iter().zip(&sy).map(|(x, y)| [*x as f32, *y as f32]).collect(), half, pressure: sp.iter().map(|&v| v as f32).collect() }
}

/// Triangles (three points each) that fill the ribbon: a quad per segment and a round cap at each end.
pub fn mesh(r: &Ribbon) -> Vec<[f32; 2]> {
    let n = r.centre.len();
    let mut out = Vec::new();
    let disc = |out: &mut Vec<[f32; 2]>, c: [f32; 2], h: f32| {
        for k in 0..CAP_SEGMENTS {
            let a0 = k as f32 / CAP_SEGMENTS as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / CAP_SEGMENTS as f32 * std::f32::consts::TAU;
            out.extend_from_slice(&[c, [c[0] + h * a0.cos(), c[1] + h * a0.sin()], [c[0] + h * a1.cos(), c[1] + h * a1.sin()]]);
        }
    };
    match n {
        0 => return out,
        1 => {
            disc(&mut out, r.centre[0], r.half[0]);
            return out;
        }
        _ => {}
    }
    // Offsets along each point's normal (central-difference tangent).
    let (mut lt, mut tangents, mut left, mut right) = ([1.0f32, 0.0], Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let (a, z) = (i.saturating_sub(1), (i + 1).min(n - 1));
        let (dx, dy) = (r.centre[z][0] - r.centre[a][0], r.centre[z][1] - r.centre[a][1]);
        let len = dx.hypot(dy);
        let t = if len < 1e-6 { lt } else { [dx / len, dy / len] };
        lt = t;
        tangents.push(t);
        let (c, h) = (r.centre[i], r.half[i]);
        left.push([c[0] - t[1] * h, c[1] + t[0] * h]);
        right.push([c[0] + t[1] * h, c[1] - t[0] * h]);
    }
    for i in 0..n - 1 {
        out.extend_from_slice(&[left[i], right[i], left[i + 1], right[i], right[i + 1], left[i + 1]]);
    }
    // Round ends as half discs outside the ribbon, so translucent ink is never covered twice.
    let half_disc = |out: &mut Vec<[f32; 2]>, c: [f32; 2], h: f32, t: [f32; 2], outward: f32| {
        let nrm = [-t[1], t[0]];
        let at = |a: f32| {
            let (cs, sn) = (a.cos(), a.sin());
            [c[0] + h * (nrm[0] * cs + outward * t[0] * sn), c[1] + h * (nrm[1] * cs + outward * t[1] * sn)]
        };
        for k in 0..CAP_SEGMENTS {
            let a0 = k as f32 / CAP_SEGMENTS as f32 * std::f32::consts::PI;
            let a1 = (k + 1) as f32 / CAP_SEGMENTS as f32 * std::f32::consts::PI;
            out.extend_from_slice(&[c, at(a0), at(a1)]);
        }
    };
    half_disc(&mut out, r.centre[0], r.half[0], tangents[0], -1.0);
    half_disc(&mut out, r.centre[n - 1], r.half[n - 1], tangents[n - 1], 1.0);
    out
}

/// Ink as an anti-aliased mesh: per vertex a position (content px) and a coverage 0..1 that
/// multiplies the ink's alpha. [px] is how many content px one screen pixel spans at the zoom it
/// is drawn at.
#[derive(Debug, Clone, Default)]
pub struct AaMesh {
    pub pos: Vec<[f32; 2]>,
    pub cov: Vec<f32>,
    pub idx: Vec<u32>,
}

impl AaMesh {
    fn vertex(&mut self, p: [f32; 2], c: f32) -> u32 {
        self.pos.push(p);
        self.cov.push(c);
        (self.pos.len() - 1) as u32
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.idx.extend_from_slice(&[a, b, c]);
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        // a-b on one side, c-d on the other, in matching order
        self.tri(a, b, c);
        self.tri(b, d, c);
    }
}

/// The solid core and the outer edge of the soft border at half width [h], and the coverage of the
/// core. The border is one screen pixel wide, centred on the true edge, so the ink keeps its width.
/// Ink thinner than a pixel is drawn one pixel wide at its true strength (coverage = width), the
/// way hairlines are drawn, so it fades rather than breaking into dots.
fn profile(h: f32, px: f32) -> (f32, f32, f32) {
    if h >= px / 2.0 {
        (h - px / 2.0, h + px / 2.0, 1.0)
    } else {
        (0.0, px, (2.0 * h / px).clamp(0.0, 1.0))
    }
}

/// A round end: an arc of [steps] from [from] radians to [to], around [c], with a core fan and a
/// soft ring. [axes] are the unit vectors the angle is measured against (cos → first, sin → second).
#[allow(clippy::too_many_arguments)]
fn round(m: &mut AaMesh, c: [f32; 2], axes: ([f32; 2], [f32; 2]), from: f32, to: f32, inner: f32, outer: f32, a: f32, px: f32) {
    let steps = ((outer / px) * 1.5).ceil().clamp(6.0, 48.0) as usize;
    let centre = m.vertex(c, a);
    let at = |th: f32, r: f32| {
        let (cs, sn) = (th.cos(), th.sin());
        [c[0] + r * (axes.0[0] * cs + axes.1[0] * sn), c[1] + r * (axes.0[1] * cs + axes.1[1] * sn)]
    };
    let (mut pi, mut po) = (m.vertex(at(from, inner), a), m.vertex(at(from, outer), 0.0));
    for k in 1..=steps {
        let th = from + (to - from) * k as f32 / steps as f32;
        let (ni, no) = (m.vertex(at(th, inner), a), m.vertex(at(th, outer), 0.0));
        m.tri(centre, pi, ni);
        m.quad(pi, po, ni, no);
        (pi, po) = (ni, no);
    }
}

/// [r] as an anti-aliased mesh for drawing where one screen pixel spans [px] content px.
pub fn aa_mesh(r: &Ribbon, px: f32) -> AaMesh {
    let n = r.centre.len();
    let px = if px.is_finite() && px > 0.0 { px } else { 1.0 };
    let mut m = AaMesh::default();
    if n == 0 {
        return m;
    }
    if n == 1 {
        let (inner, outer, a) = profile(r.half[0], px);
        round(&mut m, r.centre[0], ([1.0, 0.0], [0.0, 1.0]), 0.0, std::f32::consts::TAU, inner, outer, a, px);
        return m;
    }
    // Per point: the outer-left, inner-left, inner-right and outer-right vertices along the normal.
    let mut last = [1.0f32, 0.0];
    let mut tangents = Vec::with_capacity(n);
    let first = m.pos.len() as u32;
    for i in 0..n {
        let (a, z) = (i.saturating_sub(1), (i + 1).min(n - 1));
        let (dx, dy) = (r.centre[z][0] - r.centre[a][0], r.centre[z][1] - r.centre[a][1]);
        let len = dx.hypot(dy);
        let t = if len < 1e-6 { last } else { [dx / len, dy / len] };
        last = t;
        tangents.push(t);
        let nrm = [-t[1], t[0]];
        let c = r.centre[i];
        let (inner, outer, cov) = profile(r.half[i], px);
        let off = |d: f32| [c[0] + nrm[0] * d, c[1] + nrm[1] * d];
        m.vertex(off(outer), 0.0);
        m.vertex(off(inner), cov);
        m.vertex(off(-inner), cov);
        m.vertex(off(-outer), 0.0);
    }
    for i in 0..n as u32 - 1 {
        let (a, b) = (first + 4 * i, first + 4 * (i + 1));
        m.quad(a, a + 1, b, b + 1); // left soft edge
        m.quad(a + 1, a + 2, b + 1, b + 2); // solid core
        m.quad(a + 2, a + 3, b + 2, b + 3); // right soft edge
    }
    // Round ends, from the left rail round the back (start) or the front (end) to the right rail.
    for (i, outward) in [(0usize, -1.0f32), (n - 1, 1.0)] {
        let t = tangents[i];
        let nrm = [-t[1], t[0]];
        let (inner, outer, a) = profile(r.half[i], px);
        let back = [outward * t[0], outward * t[1]];
        round(&mut m, r.centre[i], (nrm, back), 0.0, std::f32::consts::PI, inner, outer, a, px);
    }
    m
}

/// The ink of one stroke as a coverage image: how much of each pixel the stroke covers, 0..255,
/// over a grid of [px]-sized pixels starting at content position ([x0], [y0]). Every place the
/// stroke covers is covered once, however often it crosses itself, so translucent ink (the
/// highlighter) blended with it is one even layer, as in the xnotes app.
#[derive(Debug, Clone)]
pub struct Coverage {
    pub x0: f32,
    pub y0: f32,
    pub px: f32,
    pub width: usize,
    pub height: usize,
    pub alpha: Vec<u8>,
    /// Pencil only (else empty): how the paper, pressed down under the line, catches the light
    /// at each pixel; negative is shadow, positive is light (-127..127 for -[pencil::RELIEF]..).
    pub relief: Vec<i8>,
}

/// Longest side of a coverage image; finer than that the pixels get coarser instead.
const MAX_COVERAGE_SIDE: f32 = 8192.0;

/// [r] rasterized, anti-aliased, at [px] content px per pixel. None for an empty stroke.
pub fn coverage(r: &Ribbon, px: f32) -> Option<Coverage> {
    let n = r.centre.len();
    if n == 0 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (c, h) in r.centre.iter().zip(&r.half) {
        x0 = x0.min(c[0] - h);
        y0 = y0.min(c[1] - h);
        x1 = x1.max(c[0] + h);
        y1 = y1.max(c[1] + h);
    }
    let px = if px.is_finite() && px > 0.0 { px } else { 1.0 };
    let px = px.max((x1 - x0).max(y1 - y0) / (MAX_COVERAGE_SIDE - 4.0));
    // One pixel of room around the ink for its soft edge.
    let (x0, y0) = (x0 - px, y0 - px);
    let width = (((x1 + px - x0) / px).ceil() as usize).max(1);
    let height = (((y1 + px - y0) / px).ceil() as usize).max(1);
    let mut pixmap = tiny_skia::Pixmap::new(width as u32, height as u32)?;
    let to_px = |p: [f32; 2]| ((p[0] - x0) / px, (p[1] - y0) / px);

    // The union of the swept brush: a quad per segment and a disc at every sample, each a separate
    // closed polygon wound the same way, so a non-zero fill covers every place exactly once.
    let mut pb = tiny_skia::PathBuilder::new();
    let mut poly = |pts: &[[f32; 2]]| {
        let area: f32 = pts.iter().zip(pts.iter().cycle().skip(1)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        let mut ordered: Vec<[f32; 2]> = pts.to_vec();
        if area < 0.0 {
            ordered.reverse();
        }
        let (x, y) = to_px(ordered[0]);
        pb.move_to(x, y);
        for p in &ordered[1..] {
            let (x, y) = to_px(*p);
            pb.line_to(x, y);
        }
        pb.close();
    };
    for (c, &h) in r.centre.iter().zip(&r.half) {
        if h <= 0.0 {
            continue;
        }
        let segs = ((h / px) * 2.0).ceil().clamp(8.0, 64.0) as usize;
        let disc: Vec<[f32; 2]> = (0..segs)
            .map(|k| {
                let a = k as f32 / segs as f32 * std::f32::consts::TAU;
                [c[0] + h * a.cos(), c[1] + h * a.sin()]
            })
            .collect();
        poly(&disc);
    }
    let mut last = [1.0f32, 0.0];
    let rails: Vec<([f32; 2], [f32; 2])> = (0..n)
        .map(|i| {
            let (a, z) = (i.saturating_sub(1), (i + 1).min(n - 1));
            let (dx, dy) = (r.centre[z][0] - r.centre[a][0], r.centre[z][1] - r.centre[a][1]);
            let len = dx.hypot(dy);
            let t = if len < 1e-6 { last } else { [dx / len, dy / len] };
            last = t;
            let (c, h) = (r.centre[i], r.half[i]);
            ([c[0] - t[1] * h, c[1] + t[0] * h], [c[0] + t[1] * h, c[1] - t[0] * h])
        })
        .collect();
    for i in 0..n.saturating_sub(1) {
        let (l0, r0) = rails[i];
        let (l1, r1) = rails[i + 1];
        poly(&[l0, l1, r1, r0]);
    }
    if let Some(path) = pb.finish() {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color_rgba8(255, 255, 255, 255);
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    let alpha = pixmap.data().chunks_exact(4).map(|p| p[3]).collect();
    Some(Coverage { x0, y0, px, width, height, alpha, relief: Vec::new() })
}
