// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::needless_range_loop)] // x and y side by side read clearer
//! Scrolling and zooming the page view as Firefox does on Linux (INTENTIONS 112). Pure state,
//! driven by the window with the time, so it is testable without one.
//!
//! - A mouse wheel notch scrolls 6 lines of 19 points (114, as Firefox measured in Xvfb) and
//!   glides there on Firefox's Bezier curve (ScrollAnimationBezierPhysics): the glide lasts twice
//!   the average time between the last notches, from 50 to 200 ms; a notch during a glide adds to
//!   where it is heading and keeps its speed.
//! - Keys: an arrow is 3 lines, Page Down / Space the window less 2 lines, Home / End the ends;
//!   they glide for 150 ms.
//! - Touchpad scrolling moves the page at once, as the fingers do (no smoothing), and flings on
//!   after they lift, slowing with APZ's friction (0.002 per ms).
//! - Zoom (Ctrl+wheel, Ctrl + / −) steps through Firefox's zoom levels at once, no glide. A pinch
//!   (only with "Zoom with the touchpad" on) zooms about the fingers at once.
//!
//! Offsets are in screen points: how far the view has scrolled into the (zoomed) content.

use std::collections::VecDeque;

/// Firefox's line on a page of ordinary text, in points.
pub const LINE: f32 = 19.0;
/// One mouse wheel notch (GTK's 3 lines, doubled by Firefox: measured 114 px).
pub const NOTCH_LINES: f32 = 6.0;
/// An arrow key.
pub const KEY_LINES: f32 = 3.0;
/// Page Down keeps this many lines of the screen before (measured: 651 − 612.8).
pub const PAGE_OVERLAP_LINES: f32 = 2.0;

/// general.smoothScroll.mouseWheel.durationMinMS / MaxMS, durationToIntervalRatio.
const WHEEL_MIN: f64 = 0.050;
const WHEEL_MAX: f64 = 0.200;
const INTERVAL_RATIO: f64 = 2.0;
/// general.smoothScroll.lines / pages / other: 150 ms.
const KEY_DURATION: f64 = 0.150;
/// general.smoothScroll.currentVelocityWeighting and stopDecelerationWeighting.
const VELOCITY_WEIGHTING: f64 = 0.25;
const STOP_DECELERATION: f64 = 0.4;

/// apz.fling_friction: the speed falls by 0.2 % per millisecond.
const FLING_FRICTION_PER_MS: f64 = 0.002;
/// apz.fling_min_velocity_threshold (0.5 px/ms) and apz.fling_stopped_threshold (0.01 px/ms).
const FLING_MIN: f32 = 500.0;
const FLING_STOP: f32 = 10.0;
/// Touchpads report no lift-off here: this long without an event means the fingers are up.
const LIFT: f64 = 0.06;
/// The stretch of recent movement a fling's speed is measured over.
const WINDOW: f64 = 0.1;

/// toolkit.zoomManager.zoomValues of Firefox 161.
pub const ZOOM_STEPS: [f32; 26] = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 2.0, 2.2, 2.4, 2.6, 2.8, 3.0, 4.0, 5.0];
pub const MIN_ZOOM: f32 = 0.2;
pub const MAX_ZOOM: f32 = 5.0;

/// A CSS cubic Bezier timing function from (0, 0) to (1, 1).
#[derive(Debug, Clone, Copy)]
struct Bezier {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

impl Bezier {
    fn coord(a: f64, b: f64, s: f64) -> f64 {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    }

    fn slope(a: f64, b: f64, s: f64) -> f64 {
        let r = 1.0 - s;
        3.0 * r * r * a + 6.0 * r * s * (b - a) + 3.0 * s * s * (1.0 - b)
    }

    /// The curve's parameter where x is [x].
    fn param(&self, x: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if Self::coord(self.x1, self.x2, mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.0
    }

    fn value(&self, x: f64) -> f64 {
        Self::coord(self.y1, self.y2, self.param(x.clamp(0.0, 1.0)))
    }

    /// dy/dx at [x].
    fn derivative(&self, x: f64) -> f64 {
        let s = self.param(x.clamp(0.0, 1.0));
        let dx = Self::slope(self.x1, self.x2, s);
        if dx.abs() < 1e-9 {
            return 0.0;
        }
        Self::slope(self.y1, self.y2, s) / dx
    }

    /// Firefox's InitTimingFunction: the glide starts at the speed it had.
    fn starting_at(speed: f64, from: f64, to: f64, duration: f64) -> Bezier {
        if to == from || VELOCITY_WEIGHTING == 0.0 {
            return Bezier { x1: 0.0, y1: 0.0, x2: 1.0 - STOP_DECELERATION, y2: 1.0 };
        }
        let slope = speed * duration / (to - from);
        let norm = (1.0 + slope * slope).sqrt();
        Bezier { x1: 1.0 / norm * VELOCITY_WEIGHTING, y1: slope / norm * VELOCITY_WEIGHTING, x2: 1.0 - STOP_DECELERATION, y2: 1.0 }
    }
}

/// A glide from [from] to [to] (both axes), as Firefox's smooth scroll.
#[derive(Debug, Clone, Copy)]
struct Glide {
    start: f64,
    duration: f64,
    from: [f32; 2],
    to: [f32; 2],
    curve: [Bezier; 2],
}

impl Glide {
    fn progress(&self, now: f64) -> f64 {
        if self.duration <= 0.0 { 1.0 } else { ((now - self.start) / self.duration).clamp(0.0, 1.0) }
    }

    fn at(&self, now: f64) -> [f32; 2] {
        let p = self.progress(now);
        let f = |i: usize| {
            let y = self.curve[i].value(p);
            (self.from[i] as f64 + (self.to[i] - self.from[i]) as f64 * y) as f32
        };
        [f(0), f(1)]
    }

    /// Points per second.
    fn speed(&self, now: f64) -> [f32; 2] {
        let p = self.progress(now);
        if p >= 1.0 || self.duration <= 0.0 {
            return [0.0; 2];
        }
        let f = |i: usize| ((self.to[i] - self.from[i]) as f64 * self.curve[i].derivative(p) / self.duration) as f32;
        [f(0), f(1)]
    }

    fn done(&self, now: f64) -> bool {
        now >= self.start + self.duration
    }
}

#[derive(Debug, Clone)]
pub struct View {
    pub offset: [f32; 2],
    pub zoom: f32,
    /// Scroll speed: wheel, touchpad and keys move this many times as far.
    pub speed: f32,
    glide: Option<Glide>,
    /// The times of the last three wheel notches (Firefox's mPrevEventTime).
    wheel_times: [f64; 3],
    vel: [f32; 2],
    samples: VecDeque<(f64, [f32; 2])>,
    touch_last: Option<f64>,
    /// The time of the last step, and of the last input (the clock glides start on).
    last: Option<f64>,
    clock: f64,
    /// How far the view may scroll, per axis: from [lo] to [hi]. A page narrower than the window
    /// may sit anywhere inside it (lo < 0), so a pinch keeps the point under the fingers.
    lo: [f32; 2],
    hi: [f32; 2],
    /// Per axis: content narrower than the window is centred (opened so, and kept so while
    /// untouched); otherwise it starts at the window's edge.
    pub center: [bool; 2],
    /// Per axis: put the content where it starts (centred) at the next step (a note just opened).
    recenter: [bool; 2],
    /// Per axis: the view sits centred over narrow content, and stays so when the window resizes.
    centred: [bool; 2],
    viewport: [f32; 2],
    /// The zoom the content was measured at in the last step (the next step's content is too).
    step_zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        View::new()
    }
}

impl View {
    pub fn new() -> View {
        View {
            offset: [0.0; 2],
            zoom: 1.0,
            speed: 1.0,
            glide: None,
            wheel_times: [f64::MIN; 3],
            vel: [0.0; 2],
            samples: VecDeque::new(),
            touch_last: None,
            last: None,
            clock: 0.0,
            lo: [f32::MIN; 2],
            hi: [f32::MAX; 2],
            center: [true, false],
            recenter: [false; 2],
            centred: [false; 2],
            viewport: [0.0; 2],
            step_zoom: 1.0,
        }
    }

    /// How far one wheel notch scrolls.
    pub fn line_step(&self) -> f32 {
        LINE * NOTCH_LINES * self.speed
    }

    /// The offset scrolling is heading for.
    pub fn goal(&self) -> [f32; 2] {
        self.glide.map_or(self.offset, |g| g.to)
    }

    /// The zoom never glides: nothing is on its way.
    pub fn zooming(&self) -> bool {
        false
    }

    /// Still moving: gliding, flinging, or waiting to see if a touchpad swipe ended.
    pub fn moving(&self) -> bool {
        self.glide.is_some() || self.vel != [0.0; 2] || self.touch_last.is_some()
    }

    fn now(&self) -> f64 {
        self.last.unwrap_or(0.0).max(self.clock)
    }

    /// The input clock of this frame (seconds), so keys and buttons glide from now, not from the
    /// last frame, which may have been long ago.
    pub fn set_clock(&mut self, now: f64) {
        self.clock = now;
    }

    fn clamp(&self, o: [f32; 2]) -> [f32; 2] {
        [o[0].clamp(self.lo[0], self.hi[0]), o[1].clamp(self.lo[1], self.hi[1])]
    }

    /// Stop gliding and coasting where the view is now.
    fn settle(&mut self) {
        self.glide = None;
        self.vel = [0.0; 2];
        self.touch_last = None;
        self.samples.clear();
    }

    /// Where the page is put on purpose (a test, a note opened at a place): at rest there.
    pub fn set_offset(&mut self, o: [f32; 2]) {
        self.settle();
        self.recenter = [false; 2];
        self.centred = [false; 2];
        self.offset = o;
    }

    /// Glide to [to] for [duration] from now, at the speed the view has (Firefox's Update).
    fn glide_to(&mut self, to: [f32; 2], duration: f64, now: f64) {
        let to = self.clamp(to);
        let (from, speed) = match self.glide {
            Some(g) => (g.at(now), g.speed(now)),
            None => (self.offset, [0.0; 2]),
        };
        self.vel = [0.0; 2];
        self.touch_last = None;
        self.samples.clear();
        let curve = [Bezier::starting_at(speed[0] as f64, from[0] as f64, to[0] as f64, duration), Bezier::starting_at(speed[1] as f64, from[1] as f64, to[1] as f64, duration)];
        self.glide = Some(Glide { start: now, duration, from, to, curve });
    }

    /// Firefox's ComputeDuration: twice the average of the last three gaps between notches.
    fn wheel_duration(&mut self, now: f64) -> f64 {
        if self.glide.is_none() {
            // InitializeHistory: as if notches had come at the slowest pace.
            let gap = WHEEL_MAX / INTERVAL_RATIO;
            self.wheel_times = [now - gap, now - 2.0 * gap, now - 3.0 * gap];
        }
        let gaps = (now - self.wheel_times[2]) / 3.0;
        self.wheel_times = [now, self.wheel_times[0], self.wheel_times[1]];
        (gaps * INTERVAL_RATIO).clamp(WHEEL_MIN, WHEEL_MAX)
    }

    /// Mouse wheel notches at time [now]; positive scrolls down / right. Each adds to where the
    /// view is heading.
    pub fn scroll_lines_at(&mut self, notches: [f32; 2], now: f64) {
        let duration = self.wheel_duration(now);
        let step = self.line_step();
        let g = self.goal();
        self.glide_to([g[0] + notches[0] * step, g[1] + notches[1] * step], duration, now);
    }

    /// Arrow keys: three lines each.
    pub fn scroll_lines(&mut self, lines_of_three: [f32; 2]) {
        let now = self.now();
        let step = LINE * KEY_LINES * self.speed;
        let g = self.goal();
        self.glide_to([g[0] + lines_of_three[0] * step, g[1] + lines_of_three[1] * step], KEY_DURATION, now);
    }

    /// Touchpad scrolling in points; positive scrolls down / right. The page follows at once;
    /// it coasts after the fingers lift.
    pub fn scroll_points(&mut self, d: [f32; 2], now: f64) {
        if !(d[0].is_finite() && d[1].is_finite()) {
            return;
        }
        if let Some(g) = self.glide.take() {
            self.offset = g.at(now);
        }
        self.vel = [0.0; 2];
        let d = [d[0] * self.speed, d[1] * self.speed];
        self.offset = self.clamp([self.offset[0] + d[0], self.offset[1] + d[1]]);
        self.sample(now, d);
        self.touch_last = Some(now);
    }

    fn sample(&mut self, now: f64, d: [f32; 2]) {
        self.samples.push_back((now, d));
        while self.samples.front().is_some_and(|(t, _)| now - t > WINDOW) {
            self.samples.pop_front();
        }
    }

    /// Recent speed in points per second, from the movement in the last [WINDOW].
    fn recent_speed(&self) -> [f32; 2] {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else { return [0.0; 2] };
        let span = (last.0 - first.0 + 1.0 / 60.0).max(1.0 / 60.0) as f32;
        let sum = self.samples.iter().fold([0.0f32; 2], |a, (_, d)| [a[0] + d[0], a[1] + d[1]]);
        [sum[0] / span, sum[1] / span]
    }

    /// Flinging on at [v] if it is fast enough (apz.fling_min_velocity_threshold).
    fn fling(&mut self, v: [f32; 2]) {
        self.vel = if v[0].hypot(v[1]) >= FLING_MIN { v } else { [0.0; 2] };
        self.samples.clear();
    }

    /// A drag by the pointer moving [d] points: the page moves with it, exactly.
    pub fn drag(&mut self, d: [f32; 2], now: f64) {
        if let Some(g) = self.glide.take() {
            self.offset = g.at(now);
        }
        self.vel = [0.0; 2];
        self.touch_last = None;
        self.offset = [self.offset[0] - d[0], self.offset[1] - d[1]];
        self.sample(now, [-d[0], -d[1]]);
    }

    /// The drag ended: fling on at the speed it had, if it was still moving.
    pub fn release(&mut self, now: f64) {
        let fresh = self.samples.back().is_some_and(|(t, _)| now - t < 0.05);
        let v = if fresh { self.recent_speed() } else { [0.0; 2] };
        self.fling(v);
    }

    /// Zoom by [factor] around [anchor] (a point in the window) at once: that point stays where
    /// it is (a pinch, with "Zoom with the touchpad" on).
    pub fn zoom_by(&mut self, factor: f32, anchor: [f32; 2]) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        self.scale_to(self.zoom * factor, anchor);
    }

    /// The same, kept for callers that zoom about a point at once.
    pub fn zoom_at(&mut self, factor: f32, anchor: [f32; 2]) {
        self.zoom_by(factor, anchor);
    }

    /// [steps] of Firefox's zoom levels up (or down), at once, about [anchor]. A zoom between two
    /// levels goes to the next one in that direction.
    pub fn zoom_step(&mut self, steps: i32, anchor: [f32; 2]) {
        if steps == 0 {
            return;
        }
        let z = self.zoom;
        let mut k: i32 = if steps > 0 {
            ZOOM_STEPS.iter().rposition(|&s| s <= z + 1e-4).map_or(-1, |k| k as i32)
        } else {
            ZOOM_STEPS.iter().position(|&s| s >= z - 1e-4).map_or(ZOOM_STEPS.len() as i32, |k| k as i32)
        };
        k = (k + steps).clamp(0, ZOOM_STEPS.len() as i32 - 1);
        self.scale_to(ZOOM_STEPS[k as usize], anchor);
    }

    /// Back to 100 % (Ctrl+0), about [anchor].
    pub fn zoom_reset(&mut self, anchor: [f32; 2]) {
        self.scale_to(1.0, anchor);
    }

    /// The zoom heading for: there is no glide, so the zoom it has.
    pub fn zoom_target(&self) -> f32 {
        self.zoom
    }

    /// Set the zoom outright (a new canvas opens zoomed in, INTENTIONS 92).
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
    }

    #[allow(clippy::needless_range_loop)] // both axes alike
    fn scale_to(&mut self, zoom: f32, anchor: [f32; 2]) {
        let new = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let r = new / self.zoom;
        let now = self.now();
        if let Some(g) = self.glide.take() {
            self.offset = g.at(now);
        }
        for i in 0..2 {
            self.offset[i] = (self.offset[i] + anchor[i]) * r - anchor[i];
        }
        self.vel = [self.vel[0] * r, self.vel[1] * r];
        self.zoom = new;
        self.centred = [false; 2];
        self.unbound(); // the content size changed with the zoom; the next step clamps
    }

    /// The content moved by [d] points on screen (a canvas page grew to the left or up): move the
    /// view with it, a glide included, so nothing seems to jump.
    pub fn shift(&mut self, d: [f32; 2]) {
        self.offset = [self.offset[0] + d[0], self.offset[1] + d[1]];
        if let Some(g) = &mut self.glide {
            for i in 0..2 {
                g.from[i] += d[i];
                g.to[i] += d[i];
            }
        }
        self.unbound(); // the next step clamps to the new content
    }

    fn unbound(&mut self) {
        self.lo = [f32::MIN; 2];
        self.hi = [f32::MAX; 2];
    }

    /// Stop where it is now: no glide, no coasting (a pinch begins).
    pub fn hold(&mut self) {
        if let Some(g) = self.glide {
            self.offset = g.at(self.now());
        }
        self.settle();
    }

    /// Page Down / Up, Space: the window less two lines.
    pub fn page(&mut self, pages: f32) {
        let now = self.now();
        let step = (self.viewport[1] - LINE * PAGE_OVERLAP_LINES).max(LINE);
        let g = self.goal();
        self.glide_to([g[0], g[1] + pages * step], KEY_DURATION, now);
    }

    pub fn to_start(&mut self) {
        let now = self.now();
        let g = self.goal();
        self.glide_to([g[0], f32::MIN], KEY_DURATION, now);
    }

    pub fn to_end(&mut self) {
        let now = self.now();
        let g = self.goal();
        self.glide_to([g[0], f32::MAX], KEY_DURATION, now);
    }

    /// Scroll so that the content rectangle [r] (points, relative to the content's top left at the
    /// current zoom) is in view, with some room around it (a search hit).
    pub fn reveal(&mut self, r: [f32; 4]) {
        let now = self.now();
        let mut to = self.goal();
        let margin = [self.viewport[0] * 0.15, self.viewport[1] * 0.25];
        for i in 0..2 {
            let (lo, hi) = (r[i], r[i + 2]);
            let view = self.viewport[i];
            if lo < to[i] + margin[i] || hi > to[i] + view - margin[i] {
                to[i] = (lo + hi) / 2.0 - view / 2.0;
            }
        }
        self.glide_to(to, KEY_DURATION, now);
    }

    /// Zoom to [zoom] at once and glide to [offset] (J / K fitting a page).
    pub fn fly_to(&mut self, zoom: f32, offset: [f32; 2]) {
        if !(zoom.is_finite() && zoom > 0.0 && offset[0].is_finite() && offset[1].is_finite()) {
            return;
        }
        self.hold();
        self.scale_to(zoom, [0.0; 2]);
        let now = self.now();
        let curve = [Bezier::starting_at(0.0, 0.0, 1.0, KEY_DURATION); 2];
        // Not clamped yet: the limits for the new zoom come with the next step.
        self.glide = Some(Glide { start: now, duration: KEY_DURATION, from: self.offset, to: offset, curve });
    }

    /// Where the view will rest when what is under way has arrived: the zoom and offset.
    pub fn rest(&self) -> (f32, [f32; 2]) {
        (self.zoom, self.goal())
    }

    /// Advance to [now] for [content] shown in [viewport] (both in points, the content measured at
    /// the zoom of the last step); true while moving.
    pub fn step(&mut self, now: f64, content: [f32; 2], viewport: [f32; 2]) -> bool {
        let dt = self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.1));
        self.last = Some(now);
        self.viewport = viewport;
        let k = self.zoom / self.step_zoom;
        self.step_zoom = self.zoom;
        let quiet = !self.moving();
        for i in 0..2 {
            let ext = content[i] * k;
            let room = viewport[i] - ext;
            (self.lo[i], self.hi[i]) = if room <= 0.0 { (0.0, -room) } else if self.center[i] { (-room, 0.0) } else { (0.0, 0.0) };
            let mid = if room > 0.0 && self.center[i] { -room / 2.0 } else { 0.0 };
            // Opened, or left centred and untouched while the window or the content changed size.
            let follow = self.centred[i] && quiet && (self.offset[i] - mid).abs() > 0.01;
            if (self.recenter[i] && content[i] > 0.0) || follow {
                self.recenter[i] = false;
                self.offset[i] = mid;
                self.centred[i] = room > 0.0 && self.center[i];
            }
        }

        // A touchpad swipe whose events stopped: the fingers lifted, fling on.
        if let Some(t) = self.touch_last {
            if now - t > LIFT {
                self.touch_last = None;
                let v = self.recent_speed();
                self.fling(v);
            }
        }
        let before = self.offset;
        if let Some(mut g) = self.glide {
            // A glide aimed past an end (Home, End, a page off the end) stops at the end.
            let to = self.clamp(g.to);
            if to != g.to {
                g.to = to;
                self.glide = Some(g);
            }
            self.offset = g.at(now);
            if g.done(now) {
                self.offset = g.to;
                self.glide = None;
            }
        }
        if self.vel != [0.0; 2] {
            let decay = (1.0 - FLING_FRICTION_PER_MS).powf(dt * 1000.0) as f32;
            for i in 0..2 {
                self.offset[i] += self.vel[i] * dt as f32;
                self.vel[i] *= decay;
            }
            if self.vel[0].hypot(self.vel[1]) < FLING_STOP {
                self.vel = [0.0; 2];
            }
        }
        for i in 0..2 {
            let c = self.offset[i].clamp(self.lo[i], self.hi[i]);
            if c != self.offset[i] {
                self.offset[i] = c;
                self.vel[i] = 0.0; // a fling into an end stops there
            }
            if (self.offset[i] - before[i]).abs() > 0.01 && !self.recenter[i] {
                self.centred[i] = false; // moved off the centre by the user
            }
        }
        self.moving()
    }

    /// Back to the top, at rest (a different note was opened).
    pub fn reset(&mut self) {
        self.set_offset([0.0; 2]);
        self.recenter = [true; 2];
    }
}
