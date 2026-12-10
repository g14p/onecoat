// SPDX-License-Identifier: GPL-3.0-or-later
//! Debug mode's input log: every wheel, touchpad and pinch event, pointer move, click (a touchpad
//! tap arrives as one), touch, and the view's and the page's answer to them, with times, so a bug report can show what the touchpad really sent
//! (Settings → Debug → Input log, then copy it).

use std::collections::VecDeque;

pub struct InputLog {
    recording: bool,
    /// Times are written from here (seconds, the input clock).
    start: f64,
    lines: VecDeque<(f64, String)>,
    max: usize,
    dropped: usize,
}

impl InputLog {
    pub fn new(max: usize) -> InputLog {
        InputLog { recording: false, start: 0.0, lines: VecDeque::new(), max: max.max(1), dropped: 0 }
    }

    pub fn recording(&self) -> bool {
        self.recording
    }

    /// Start or stop. Starting an empty log sets where its times count from.
    pub fn set_recording(&mut self, on: bool, now: f64) {
        if on && !self.recording && self.lines.is_empty() {
            self.start = now;
        }
        self.recording = on;
    }

    pub fn push(&mut self, now: f64, line: String) {
        if !self.recording {
            return;
        }
        if self.lines.len() == self.max {
            self.lines.pop_front();
            self.dropped += 1;
        }
        self.lines.push_back((now, line));
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.dropped = 0;
    }

    /// The log as text: [header], then one line per event, seconds since the start first.
    pub fn text(&self, header: &str) -> String {
        let mut s = String::new();
        if !header.is_empty() {
            s.push_str(header);
            s.push('\n');
        }
        if self.dropped > 0 {
            s.push_str(&format!("({} older lines dropped)\n", self.dropped));
        }
        for (t, l) in &self.lines {
            s.push_str(&format!("{:8.3} {l}\n", t - self.start));
        }
        s
    }
}

/// The log line of a pointer button (a click, or a touchpad tap the system turns into one), a
/// touch, or the pointer leaving; None for other events, which have their own lines.
pub fn describe(e: &eframe::egui::Event) -> Option<String> {
    use eframe::egui::Event;
    match e {
        Event::PointerButton { pos, button, pressed, modifiers: m } => {
            let mods: String = [(m.ctrl, 'C'), (m.command && !m.ctrl, 'M'), (m.shift, 'S'), (m.alt, 'A')].iter().filter(|(on, _)| *on).map(|(_, c)| *c).collect();
            Some(format!("button {button:?} {} at {:.1},{:.1} mods={}", if *pressed { "down" } else { "up" }, pos.x, pos.y, if mods.is_empty() { "-".into() } else { mods }))
        }
        Event::Touch { id, phase, pos, force, .. } => Some(format!("touch {} {phase:?} at {:.1},{:.1}{}", id.0, pos.x, pos.y, force.map_or(String::new(), |f| format!(" force={f:.2}")))),
        Event::PointerGone => Some("pointer gone".into()),
        _ => None,
    }
}
