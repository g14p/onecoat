// SPDX-License-Identifier: GPL-3.0-or-later
//! Scrolling and zooming the page view like the xnotes app: a wheel notch glides instead of
//! jumping, a drag or a touchpad swipe keeps gliding after it ends and slows to a stop, and zoom
//! keeps the point under the pointer where it is. Pure state, driven by the window with the time,
//! so it is testable without one.
//!
//! Touchpad scrolling and zooming go through a low-pass filter ([crate::smooth]): the view heads
//! for where the input says ([goal], the zoom goal) and follows it smoothly, so uneven input (bursts
//! of events, a jittery pinch) still moves the page evenly. A drag follows the pointer exactly.
//!
//! Offsets are in screen points: how far the view has scrolled into the (zoomed) content.

use crate::smooth::Lowpass;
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

/// Default smoothing of touchpad scrolling and zooming (time constant per stage, seconds).
pub const SCROLL_TAU: f64 = 0.012;
pub const ZOOM_TAU: f64 = 0.03;
pub const STAGES: usize = 2;

#[derive(Debug, Clone)]
pub struct View {
    pub offset: [f32; 2],
    pub zoom: f32,
    /// Scroll speed: wheel, touchpad and keys move this many times as far.
    pub speed: f32,
    /// Smoothing of touchpad scrolling and zooming (time constant per stage, seconds; 0: none).
    pub scroll_tau: f64,
    pub zoom_tau: f64,
    pub stages: usize,
    /// Where scrolling is heading; [offset] follows it through [filter].
    goal: [f32; 2],
    filter: [Lowpass; 2],
    gliding: bool,
    vel: [f32; 2],
    samples: VecDeque<(f64, [f32; 2])>,
    touch_last: Option<f64>,
    last: Option<f64>,
    /// The last wheel notch and how many quick ones came before it.
    notch: Option<(f64, u32)>,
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
    /// Smooth zoom: the zoom aimed at (log), the filter, and the point it zooms about.
    zoom_goal: f64,
    zoom_filter: Lowpass,
    zoom_anchor: [f32; 2],
    /// [fly_to]'s destination offset, made exact once its zoom has arrived.
    fly: Option<[f32; 2]>,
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
            scroll_tau: SCROLL_TAU,
            zoom_tau: ZOOM_TAU,
            stages: STAGES,
            goal: [0.0; 2],
            filter: [Lowpass::new(0.0, STAGES, 0.0), Lowpass::new(0.0, STAGES, 0.0)],
            gliding: false,
            vel: [0.0; 2],
            samples: VecDeque::new(),
            touch_last: None,
            last: None,
            notch: None,
            lo: [f32::MIN; 2],
            hi: [f32::MAX; 2],
            center: [true, false],
            recenter: [false; 2],
            centred: [false; 2],
            viewport: [0.0; 2],
            zoom_goal: 0.0,
            zoom_filter: Lowpass::new(ZOOM_TAU, STAGES, 0.0),
            zoom_anchor: [0.0; 2],
            fly: None,
        }
    }

    /// How far one wheel notch scrolls.
    pub fn line_step(&self) -> f32 {
        LINE * self.speed
    }

    /// The offset scrolling is heading for.
    pub fn goal(&self) -> [f32; 2] {
        self.goal
    }

    fn zoom_settling(&self) -> bool {
        (self.zoom_goal - (self.zoom as f64).ln()).abs() > 1e-4
    }

    fn scroll_settling(&self) -> bool {
        (0..2).any(|i| !self.filter[i].settled(self.goal[i] as f64, 0.25) || (self.offset[i] - self.goal[i]).abs() > 0.25)
    }

    /// Still animating: gliding to a target, flinging, smoothing, or waiting to see if a touchpad
    /// swipe ended.
    /// The zoom is on its way to a new one (a pinch, Ctrl+wheel or a zoom key is being followed).
    pub fn zooming(&self) -> bool {
        self.zoom_settling()
    }

    pub fn moving(&self) -> bool {
        self.vel != [0.0; 2] || self.touch_last.is_some() || self.scroll_settling() || self.zoom_settling()
    }

    /// Where the page is put on purpose (a test, a note opened at a place): at rest there.
    #[allow(clippy::needless_range_loop)] // both axes alike
    pub fn set_offset(&mut self, o: [f32; 2]) {
        self.fly = None;
        self.recenter = [false; 2];
        self.centred = [false; 2];
        self.offset = o;
        self.goal = o;
        self.vel = [0.0; 2];
        for i in 0..2 {
            self.filter[i].reset(o[i] as f64);
        }
    }

    /// The scroll goal moved by input of this kind: follow it with [tau] (seconds).
    fn head(&mut self, tau: f64, stages: usize) {
        for f in &mut self.filter {
            f.tau = tau;
            f.set_stages(stages);
        }
    }

    /// The user's offset (as drawn), in case it was set directly from outside.
    fn adopt_offset(&mut self) {
        for i in 0..2 {
            if (self.filter[i].value() as f32 - self.offset[i]).abs() > 0.01 {
                self.filter[i].reset(self.offset[i] as f64);
                if !self.gliding && self.vel == [0.0; 2] && self.touch_last.is_none() {
                    self.goal[i] = self.offset[i];
                }
            }
        }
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

    /// Mouse wheel notches (or arrow keys); positive scrolls down / right. They glide and add up.
    pub fn scroll_lines(&mut self, lines: [f32; 2]) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.head(EASE, 1);
        self.gliding = true;
        let step = self.line_step();
        self.goal = [self.goal[0] + lines[0] * step, self.goal[1] + lines[1] * step];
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

    /// Touchpad scrolling in points; positive scrolls down / right. Followed closely through the
    /// low-pass filter, then coasts.
    pub fn scroll_points(&mut self, d: [f32; 2], now: f64) {
        if !(d[0].is_finite() && d[1].is_finite()) {
            return;
        }
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.gliding = false;
        self.head(self.scroll_tau, self.stages);
        let d = [d[0] * self.speed, d[1] * self.speed];
        self.goal = [self.goal[0] + d[0], self.goal[1] + d[1]];
        self.sample(now, d);
        self.touch_last = Some(now);
    }

    /// A drag by the pointer moving [d] points: the page moves with it, exactly.
    pub fn drag(&mut self, d: [f32; 2], now: f64) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.gliding = false;
        self.touch_last = None;
        self.goal = [self.offset[0] - d[0], self.offset[1] - d[1]];
        self.offset = self.goal;
        self.head(0.0, 1);
        for i in 0..2 {
            self.filter[i].reset(self.goal[i] as f64);
        }
        self.sample(now, [-d[0], -d[1]]);
    }

    /// The drag ended: fling on at the speed it had, if it was still moving.
    pub fn release(&mut self, now: f64) {
        let fresh = self.samples.back().is_some_and(|(t, _)| now - t < 0.05);
        self.vel = if fresh { self.speed() } else { [0.0; 2] };
        self.samples.clear();
        self.head(self.scroll_tau, self.stages);
    }

    /// Zoom by [factor] around [anchor] (a point in the window) at once: that point stays where it is.
    pub fn zoom_at(&mut self, factor: f32, anchor: [f32; 2]) {
        self.fly = None;
        self.scale_about(factor, anchor);
        self.zoom_goal = (self.zoom as f64).ln();
        self.zoom_filter.reset(self.zoom_goal);
    }

    /// Set the zoom outright (a new canvas opens zoomed in, INTENTIONS 92); nothing glides back.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.fly = None;
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.zoom_goal = (self.zoom as f64).ln();
        self.zoom_filter.reset(self.zoom_goal);
    }

    /// Zoom by [factor] around [anchor], smoothly (touchpad pinch, Ctrl+wheel, zoom keys): the
    /// factors add up, and the zoom follows them through the low-pass filter.
    pub fn zoom_by(&mut self, factor: f32, anchor: [f32; 2]) {
        self.fly = None;
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        if !self.zoom_settling() {
            self.zoom_filter.reset((self.zoom as f64).ln());
        }
        self.zoom_goal = (self.zoom_goal + (factor as f64).ln()).clamp((MIN_ZOOM as f64).ln(), (MAX_ZOOM as f64).ln());
        self.zoom_anchor = anchor;
    }

    /// The zoom heading for (after smoothing).
    pub fn zoom_target(&self) -> f32 {
        self.zoom_goal.exp() as f32
    }

    #[allow(clippy::needless_range_loop)] // both axes alike
    fn scale_about(&mut self, factor: f32, anchor: [f32; 2]) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        self.adopt_offset();
        let new = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let r = new / self.zoom;
        let scale = |o: f32, a: f32| (o + a) * r - a;
        for i in 0..2 {
            self.offset[i] = scale(self.offset[i], anchor[i]);
            self.goal[i] = scale(self.goal[i], anchor[i]);
            let (a, rr) = (anchor[i] as f64, r as f64);
            self.filter[i].map(|s| (s + a) * rr - a);
        }
        self.vel = [self.vel[0] * r, self.vel[1] * r];
        self.zoom = new;
        self.centred = [false; 2];
        self.unbound(); // the content size changed with the zoom; the next step clamps
    }

    /// The content moved by [d] points on screen (a canvas page grew to the left or up): move the
    /// view with it, a glide included, so nothing seems to jump.
    #[allow(clippy::needless_range_loop)] // both axes alike
    pub fn shift(&mut self, d: [f32; 2]) {
        self.adopt_offset();
        for i in 0..2 {
            self.offset[i] += d[i];
            self.goal[i] += d[i];
            let di = d[i] as f64;
            self.filter[i].map(|s| s + di);
        }
        self.unbound(); // the next step clamps to the new content
    }

    fn unbound(&mut self) {
        self.lo = [f32::MIN; 2];
        self.hi = [f32::MAX; 2];
    }

    /// Stop where it is now: no glide, no coasting (a pinch begins; scrolling before it must not
    /// carry on under the fingers).
    pub fn hold(&mut self) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.touch_last = None;
        self.samples.clear();
        self.gliding = false;
        self.goal = self.offset;
        for i in 0..2 {
            self.filter[i].reset(self.offset[i] as f64);
        }
    }

    /// Page Down / Up: most of a screen.
    pub fn page(&mut self, pages: f32) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.head(EASE, 1);
        self.gliding = true;
        self.goal = [self.goal[0], self.goal[1] + pages * 0.9 * self.viewport[1]];
    }

    pub fn to_start(&mut self) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.head(EASE, 1);
        self.gliding = true;
        self.goal = [self.offset[0], 0.0];
    }

    pub fn to_end(&mut self) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.head(EASE, 1);
        self.gliding = true;
        self.goal = [self.offset[0], f32::MAX];
    }

    /// Scroll so that the content rectangle [r] (points, relative to the content's top left at the
    /// current zoom) is in view, with some room around it (a search hit).
    pub fn reveal(&mut self, r: [f32; 4]) {
        self.fly = None;
        self.adopt_offset();
        self.vel = [0.0; 2];
        self.head(EASE, 1);
        self.gliding = true;
        let margin = [self.viewport[0] * 0.15, self.viewport[1] * 0.25];
        for i in 0..2 {
            let (lo, hi) = (r[i], r[i + 2]);
            let view = self.viewport[i];
            if lo < self.goal[i] + margin[i] || hi > self.goal[i] + view - margin[i] {
                self.goal[i] = (lo + hi) / 2.0 - view / 2.0;
            }
        }
    }

    /// Glide to [zoom] with the view at [offset] (both where it should rest), zoom and scroll
    /// together: it zooms about the one point that the move keeps in place (J / K fitting a page).
    pub fn fly_to(&mut self, zoom: f32, offset: [f32; 2]) {
        if !(zoom.is_finite() && zoom > 0.0 && offset[0].is_finite() && offset[1].is_finite()) {
            return;
        }
        self.hold();
        let z1 = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let r = z1 / self.zoom;
        if (r - 1.0).abs() < 0.01 {
            // Hardly a zoom: take it at once (no one sees it) and scroll there.
            self.zoom_at(r, [0.0; 2]);
            self.head(EASE, 1);
            self.gliding = true;
            self.goal = offset;
            return;
        }
        // The fixed point a of the move: (o0 + a)·r − a = o1.
        let o0 = self.offset;
        let anchor = [(offset[0] - o0[0] * r) / (r - 1.0), (offset[1] - o0[1] * r) / (r - 1.0)];
        self.zoom_filter.reset((self.zoom as f64).ln());
        self.zoom_goal = (z1 as f64).ln();
        self.zoom_anchor = anchor;
        self.fly = Some(offset);
    }

    /// Where the view will rest when what is under way has arrived: the zoom and offset.
    pub fn rest(&self) -> (f32, [f32; 2]) {
        let z = self.zoom_target();
        if let Some(o) = self.fly {
            return (z, o);
        }
        if self.zoom_settling() {
            let r = z / self.zoom;
            let a = self.zoom_anchor;
            return (z, [(self.goal[0] + a[0]) * r - a[0], (self.goal[1] + a[1]) * r - a[1]]);
        }
        (self.zoom, self.goal)
    }

    /// Advance to [now] for [content] shown in [viewport] (both in points); true while moving.
    pub fn step(&mut self, now: f64, content: [f32; 2], viewport: [f32; 2]) -> bool {
        let dt = self.last.map_or(0.0, |l| (now - l).clamp(0.0, 0.1));
        self.last = Some(now);
        self.viewport = viewport;
        self.adopt_offset();

        // Zoom first: it moves the offsets about its anchor. [content] was measured at the zoom
        // before this step, so the limits below grow with the zoom made here.
        let zoom_before = self.zoom;
        self.zoom_filter.tau = self.zoom_tau;
        self.zoom_filter.set_stages(self.stages);
        if self.zoom_settling() {
            let z = self.zoom_filter.step(self.zoom_goal, dt);
            let z = if self.zoom_filter.settled(self.zoom_goal, 1e-4) { self.zoom_goal } else { z };
            let f = (z.exp() / self.zoom as f64) as f32;
            let anchor = self.zoom_anchor;
            self.scale_about(f, anchor);
            if (self.zoom_goal - (self.zoom as f64).ln()).abs() <= 1e-4 {
                self.zoom = self.zoom_goal.exp() as f32;
                self.zoom_filter.reset(self.zoom_goal);
            }
        }
        if !self.zoom_settling() {
            if let Some(o) = self.fly.take() {
                // The zoom of a fly has arrived: make its offset exact (a limit may have pushed it).
                self.head(EASE, 1);
                self.gliding = true;
                self.goal = o;
            }
        }
        let k = self.zoom / zoom_before;
        let quiet = self.vel == [0.0; 2] && self.touch_last.is_none() && !self.gliding && !self.zoom_settling();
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
                self.goal[i] = mid;
                self.filter[i].reset(mid as f64);
                self.centred[i] = room > 0.0 && self.center[i];
            }
        }

        // A touchpad swipe whose events stopped: the fingers lifted, coast on.
        if let Some(t) = self.touch_last {
            if now - t > LIFT {
                self.touch_last = None;
                self.vel = self.speed();
                self.samples.clear();
            }
        }
        if self.vel != [0.0; 2] {
            let decay = (-dt / FRICTION).exp() as f32;
            for i in 0..2 {
                self.goal[i] += self.vel[i] * dt as f32;
                self.vel[i] *= decay;
            }
            if self.vel[0].hypot(self.vel[1]) < STOP {
                self.vel = [0.0; 2];
            }
        }
        for i in 0..2 {
            let c = self.goal[i].clamp(self.lo[i], self.hi[i]);
            if c != self.goal[i] {
                self.goal[i] = c;
                self.vel[i] = 0.0; // a fling into an end stops there
            }
            self.filter[i].clamp(self.lo[i] as f64, self.hi[i] as f64);
            let mut o = self.filter[i].step(self.goal[i] as f64, dt) as f32;
            if self.filter[i].settled(self.goal[i] as f64, 0.5) && self.vel[i] == 0.0 && self.touch_last.is_none() {
                o = self.goal[i];
                self.filter[i].reset(o as f64);
            }
            let o = o.clamp(self.lo[i], self.hi[i]);
            if (o - self.offset[i]).abs() > 0.01 && !self.recenter[i] {
                self.centred[i] = false; // moved off the centre by the user
            }
            self.offset[i] = o;
        }
        if !self.scroll_settling() && self.vel == [0.0; 2] {
            self.gliding = false;
        }
        self.moving()
    }
}

impl View {
    /// Back to the top, at rest (a different note was opened).
    pub fn reset(&mut self) {
        self.set_offset([0.0; 2]);
        self.recenter = [true; 2];
        self.touch_last = None;
        self.gliding = false;
        self.samples.clear();
    }
}
