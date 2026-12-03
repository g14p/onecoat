// SPDX-License-Identifier: GPL-3.0-or-later
//! Scrolling and zooming the page view like the xnotes app: a wheel notch glides instead of
//! jumping, a drag or a touchpad swipe keeps gliding after it ends and slows to a stop, and zoom
//! keeps the point under the pointer where it is. Pure state, driven by the window with the time,
//! so it is testable without one.
//!
//! Offsets are in screen points: how far the view has scrolled into the (zoomed) content.

use std::collections::VecDeque;

/// One wheel notch, in points.
const LINE: f32 = 140.0;
/// Wheel notches closer together than this build up speed, like scrolling on a laptop.
const ACCEL_WINDOW: f64 = 0.12;
const ACCEL_STEP: f32 = 0.15;
const ACCEL_MAX: f32 = 2.5;
/// How quickly a wheel step or a key glides to its target (time constant, seconds).
const EASE: f64 = 0.06;
/// How quickly a fling slows down (time constant, seconds): it travels speed × this far.
const FRICTION: f64 = 0.5;
/// Below this speed (points/s) a fling has stopped.
const STOP: f32 = 5.0;
/// Touchpads report no lift-off: this long without an event means the fingers are up.
const LIFT: f64 = 0.06;
/// The stretch of recent movement a fling's speed is measured over.
const WINDOW: f64 = 0.1;

pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 4.0;

#[derive(Debug, Clone)]
pub struct View {
    pub offset: [f32; 2],
    pub zoom: f32,
    target: Option<[f32; 2]>,
    vel: [f32; 2],
    samples: VecDeque<(f64, [f32; 2])>,
    touch_last: Option<f64>,
    last: Option<f64>,
    /// The last wheel notch and how many quick ones came before it.
    notch: Option<(f64, u32)>,
    max: [f32; 2],
    viewport: [f32; 2],
}

impl Default for View {
    fn default() -> Self {
        View::new()
    }
}

impl View {
    pub fn new() -> View {
        View { offset: [0.0; 2], zoom: 1.0, target: None, vel: [0.0; 2], samples: VecDeque::new(), touch_last: None, last: None, notch: None, max: [f32::MAX; 2], viewport: [0.0; 2] }
    }

    /// How far one wheel notch scrolls.
    pub fn line_step(&self) -> f32 {
        LINE
    }

    /// Still animating: gliding to a target, flinging, or waiting to see if a touchpad swipe ended.
    pub fn moving(&self) -> bool {
        self.target.is_some() || self.vel != [0.0; 2] || self.touch_last.is_some()
    }

    fn stop(&mut self) {
        self.target = None;
        self.vel = [0.0; 2];
    }

    fn sample(&mut self, now: f64, d: [f32; 2]) {
        self.samples.push_back((now, d));
        while self.samples.front().is_some_and(|(t, _)| now - t > WINDOW) {
            self.samples.pop_front();
        }
    }

    /// Recent speed in points per second, from the movement in the last [WINDOW].
    fn speed(&self) -> [f32; 2] {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else { return [0.0; 2] };
        let span = (last.0 - first.0 + 1.0 / 60.0).max(1.0 / 60.0) as f32;
        let sum = self.samples.iter().fold([0.0f32; 2], |a, (_, d)| [a[0] + d[0], a[1] + d[1]]);
        [sum[0] / span, sum[1] / span]
    }

    /// Mouse wheel notches; positive scrolls down / right. They glide and add up.
    pub fn scroll_lines(&mut self, lines: [f32; 2]) {
        self.vel = [0.0; 2];
        let base = self.target.unwrap_or(self.offset);
        self.target = Some([base[0] + lines[0] * LINE, base[1] + lines[1] * LINE]);
    }

    /// Mouse wheel notches at time [now]: quick successions scroll further (up to 2.5× a notch).
    pub fn scroll_lines_at(&mut self, lines: [f32; 2], now: f64) {
        let streak = match self.notch {
            Some((t, n)) if now - t < ACCEL_WINDOW => n + 1,
            _ => 0,
        };
        self.notch = Some((now, streak));
        let f = (1.0 + ACCEL_STEP * streak as f32).min(ACCEL_MAX);
        self.scroll_lines([lines[0] * f, lines[1] * f]);
    }

    /// Touchpad scrolling in points; positive scrolls down / right. Follows 1:1, then coasts.
    pub fn scroll_points(&mut self, d: [f32; 2], now: f64) {
        self.stop();
        self.offset = [self.offset[0] + d[0], self.offset[1] + d[1]];
        self.sample(now, d);
        self.touch_last = Some(now);
    }

    /// A drag by the pointer moving [d] points: the page moves with it.
    pub fn drag(&mut self, d: [f32; 2], now: f64) {
        self.stop();
        self.touch_last = None;
        self.offset = [self.offset[0] - d[0], self.offset[1] - d[1]];
        self.sample(now, [-d[0], -d[1]]);
    }

    /// The drag ended: fling on at the speed it had, if it was still moving.
    pub fn release(&mut self, now: f64) {
        let fresh = self.samples.back().is_some_and(|(t, _)| now - t < 0.05);
        self.vel = if fresh { self.speed() } else { [0.0; 2] };
        self.samples.clear();
    }

    /// Zoom by [factor] around [anchor] (a point in the window): that point stays where it is.
    pub fn zoom_at(&mut self, factor: f32, anchor: [f32; 2]) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let new = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let r = new / self.zoom;
        let scale = move |o: [f32; 2]| [(o[0] + anchor[0]) * r - anchor[0], (o[1] + anchor[1]) * r - anchor[1]];
        self.target = self.target.map(scale);
        self.offset = [(self.offset[0] + anchor[0]) * r - anchor[0], (self.offset[1] + anchor[1]) * r - anchor[1]];
        self.vel = [self.vel[0] * r, self.vel[1] * r];
        self.zoom = new;
        self.max = [f32::MAX; 2]; // the content size changed with the zoom; the next step clamps
    }

    /// Page Down / Up: most of a screen.
    pub fn page(&mut self, pages: f32) {
        self.vel = [0.0; 2];
        let base = self.target.unwrap_or(self.offset);
        self.target = Some([base[0], base[1] + pages * 0.9 * self.viewport[1]]);
    }

    pub fn to_start(&mut self) {
        self.vel = [0.0; 2];
        self.target = Some([self.offset[0], 0.0]);
    }

    pub fn to_end(&mut self) {
        self.vel = [0.0; 2];
        self.target = Some([self.offset[0], f32::MAX]);
    }

    /// Advance to [now] for [content] shown in [viewport] (both in points); true while moving.
    pub fn step(&mut self, now: f64, content: [f32; 2], viewport: [f32; 2]) -> bool {
        let dt = self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.1));
        self.last = Some(now);
        self.viewport = viewport;
        self.max = [(content[0] - viewport[0]).max(0.0), (content[1] - viewport[1]).max(0.0)];

        // A touchpad swipe whose events stopped: the fingers lifted, coast on.
        if let Some(t) = self.touch_last {
            if now - t > LIFT {
                self.touch_last = None;
                self.vel = self.speed();
                self.samples.clear();
            }
        }
        if let Some(target) = self.target {
            let target = [target[0].clamp(0.0, self.max[0]), target[1].clamp(0.0, self.max[1])];
            let k = (1.0 - (-dt / EASE).exp()) as f32;
            for (o, t) in self.offset.iter_mut().zip(target) {
                *o += (t - *o) * k;
            }
            if (target[0] - self.offset[0]).abs() < 0.5 && (target[1] - self.offset[1]).abs() < 0.5 {
                self.offset = target;
                self.target = None;
            } else {
                self.target = Some(target);
            }
        } else if self.vel != [0.0; 2] {
            let decay = (-dt / FRICTION).exp() as f32;
            for i in 0..2 {
                self.offset[i] += self.vel[i] * dt as f32;
                self.vel[i] *= decay;
            }
            if self.vel[0].hypot(self.vel[1]) < STOP {
                self.vel = [0.0; 2];
            }
        }
        for i in 0..2 {
            let c = self.offset[i].clamp(0.0, self.max[i]);
            if c != self.offset[i] {
                self.offset[i] = c;
                self.vel[i] = 0.0; // a fling into an end stops there
            }
        }
        self.moving()
    }
}

impl View {
    /// Back to the top, at rest (a different note was opened).
    pub fn reset(&mut self) {
        self.offset = [0.0; 2];
        self.stop();
        self.touch_last = None;
        self.samples.clear();
    }
}
