// SPDX-License-Identifier: GPL-3.0-or-later
//! Ink: turns a stroke's samples into the variable-width ribbon xnotes draws. A port of the core of
//! `StrokeEngine.build` (docs/xnote-format/06-rendering.md): low-pass smoothing over arc length,
//! the logistic pressure curve, held ends for pen and highlighter, and the calligraphy direction
//! term, and the taper pen. The calligraphy nib's head/reversal rules and the speed pen are not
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

/// The smoothed centreline and the half width at each point, in content px.
#[derive(Debug, Clone, PartialEq)]
pub struct Ribbon {
    pub centre: Vec<[f32; 2]>,
    pub half: Vec<f32>,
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
        return Ribbon { centre: vec![], half: vec![] };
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
        return Ribbon { centre: vec![[sx[0] as f32, sy[0] as f32]], half: vec![hw(0, ty)] };
    }
    let taper = s.taper_enabled.then(|| {
        let mut cum = vec![0.0; n];
        for i in 1..n {
            cum[i] = cum[i - 1] + (sx[i] - sx[i - 1]).hypot(sy[i] - sy[i - 1]);
        }
        taper_factors(&cum, s.taper_min_factor, s.smooth_scale)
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
        half.push(hw(i, ty) * taper.as_ref().map_or(1.0, |t| t[i] as f32));
    }
    Ribbon { centre: sx.iter().zip(&sy).map(|(x, y)| [*x as f32, *y as f32]).collect(), half }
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
