// SPDX-License-Identifier: GPL-3.0-or-later
//! A low-pass filter for touchpad scrolling and zooming. Touchpads report movement in uneven
//! bursts (two events in one frame, none in the next, a jittery pinch scale); drawn as they come,
//! the page stutters. The view follows the input through this filter instead: [stages] first-order
//! filters in a row, each with time constant [tau]. One stage removes the jumps in position; two
//! also smooth the speed, without overshooting. Frame times may vary: each step uses the exact
//! decay for its own length.

#[derive(Debug, Clone, PartialEq)]
pub struct Lowpass {
    /// Seconds; 0 passes the input straight through.
    pub tau: f64,
    state: Vec<f64>,
}

/// Longest step taken at once: after a stall the filter catches up, it does not jump.
const MAX_DT: f64 = 0.25;

impl Lowpass {
    pub fn new(tau: f64, stages: usize, value: f64) -> Lowpass {
        Lowpass { tau, state: vec![value; stages.clamp(1, 4)] }
    }

    pub fn stages(&self) -> usize {
        self.state.len()
    }

    /// Change the number of stages, keeping the output where it is.
    pub fn set_stages(&mut self, n: usize) {
        let v = self.value();
        self.state.resize(n.clamp(1, 4), v);
    }

    /// The output.
    pub fn value(&self) -> f64 {
        *self.state.last().unwrap()
    }

    /// Jump to [v] at rest.
    pub fn reset(&mut self, v: f64) {
        self.state.iter_mut().for_each(|s| *s = v);
    }

    /// Follow [target] for [dt] seconds; returns the output.
    pub fn step(&mut self, target: f64, dt: f64) -> f64 {
        if !target.is_finite() {
            return self.value();
        }
        if self.tau <= 0.0 {
            self.reset(target);
            return target;
        }
        let dt = if dt.is_finite() { dt.clamp(0.0, MAX_DT) } else { 0.0 };
        let k = 1.0 - (-dt / self.tau).exp();
        let mut input = target;
        for s in &mut self.state {
            *s += (input - *s) * k;
            input = *s;
        }
        self.value()
    }

    /// Every stage within [eps] of [target].
    pub fn settled(&self, target: f64, eps: f64) -> bool {
        self.state.iter().all(|s| (s - target).abs() <= eps)
    }

    /// Move every stage by [f] (the view zoomed: positions scale about the pointer).
    pub fn map(&mut self, f: impl Fn(f64) -> f64) {
        self.state.iter_mut().for_each(|s| *s = f(*s));
    }

    /// Keep every stage within [lo, hi].
    pub fn clamp(&mut self, lo: f64, hi: f64) {
        self.state.iter_mut().for_each(|s| *s = s.clamp(lo, hi));
    }
}
