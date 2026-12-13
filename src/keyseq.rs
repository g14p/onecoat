// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcuts of one to three presses (owner: "make all shortcuts of onecoat variable in the
//! settings"): "Ctrl+W H", "Ctrl+B A", "C I W", "M S". [Sequencer] follows the presses made so
//! far against the shortcuts that work in the present mode. Pure, so testable without a window.

use crate::settings::{is_modifier, Action, Binding, Press};
use eframe::egui::{Event, Key, Modifiers};

/// What a key press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fed {
    /// Not part of any shortcut here: the key is someone else's.
    Pass,
    /// The start of a sequence: taken, the next press is awaited.
    Wait,
    /// After a Ctrl or Alt start (Ctrl+W, Ctrl+B) a key that finishes nothing: taken, as vim does.
    Swallowed,
    /// The last press of this action's shortcut.
    Fire(Action),
    /// A shortcut that a digit finishes (the desks, INTENTIONS 147), with that digit.
    Desk(Action, u8),
}

/// The digit 0–9 of [key], top row or keypad alike (egui names both the same).
pub fn digit(key: Key) -> Option<u8> {
    use Key::*;
    [Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9].iter().position(|k| *k == key).map(|i| i as u8)
}

#[derive(Debug, Default, Clone)]
pub struct Sequencer {
    typed: Vec<Press>,
}

fn starts(seq: &[Press], typed: &[Press]) -> bool {
    seq.len() >= typed.len() && seq.iter().zip(typed).all(|(s, t)| s.key == t.key && s.ctrl == t.ctrl && s.alt == t.alt && s.shift == t.shift)
}

impl Sequencer {
    /// Whether a sequence has begun and waits for its next press.
    pub fn pending(&self) -> bool {
        !self.typed.is_empty()
    }

    pub fn clear(&mut self) {
        self.typed.clear();
    }

    /// A key pressed with [m]; [live] are the shortcuts that work now.
    pub fn feed(&mut self, key: Key, m: Modifiers, live: &[(Action, Binding)]) -> Fed {
        if is_modifier(key) {
            return Fed::Pass;
        }
        let first = self.typed.first().copied();
        match self.try_feed(key, m, live) {
            Fed::Pass if first.is_some() => {
                self.typed.clear();
                if first.is_some_and(|f| f.ctrl || f.alt) {
                    Fed::Swallowed
                } else {
                    self.try_feed(key, m, live)
                }
            }
            f => f,
        }
    }

    fn try_feed(&mut self, key: Key, m: Modifiers, live: &[(Action, Binding)]) -> Fed {
        let n = self.typed.len();
        // After a Ctrl start, Ctrl still held on counts as let go (Ctrl+W Ctrl+H, as vim).
        let ctrl_led = self.typed.first().is_some_and(|f| f.ctrl);
        let loose = Modifiers { ctrl: false, command: false, mac_cmd: false, ..m };
        let fits = |b: &Binding| {
            let p = b.presses();
            p.len() > n && starts(&p, &self.typed) && (p[n].matches(key, m) || (ctrl_led && !p[n].ctrl && p[n].matches(key, loose)))
        };
        // A digit after all presses of a desk shortcut finishes it.
        if n > 0 && !(m.ctrl || m.command || m.alt) {
            if let Some(d) = digit(key) {
                if let Some((a, _)) = live.iter().find(|(a, b)| a.takes_digit() && b.presses().len() == n && starts(&b.presses(), &self.typed)) {
                    self.typed.clear();
                    return Fed::Desk(*a, d);
                }
            }
        }
        // A shortcut finished by this press wins over a longer one it begins; a desk shortcut
        // is never finished by its own presses, it waits for the digit.
        if let Some((a, _)) = live.iter().find(|(a, b)| !a.takes_digit() && fits(b) && b.presses().len() == n + 1) {
            self.typed.clear();
            return Fed::Fire(*a);
        }
        if let Some((_, b)) = live.iter().find(|(_, b)| fits(b)) {
            self.typed.push(b.presses()[n]);
            return Fed::Wait;
        }
        Fed::Pass
    }
}

/// Take the press of the one-press shortcut [b] out of [events]; whether it was there.
pub fn take(events: &mut Vec<Event>, b: &Binding) -> bool {
    let at = events.iter().position(|e| matches!(e, Event::Key { key, pressed: true, modifiers, .. } if b.matches(*key, *modifiers)));
    if let Some(i) = at {
        events.remove(i);
    }
    at.is_some()
}

/// How long after its last press a new shortcut being recorded is taken as whole.
pub const RECORD_PAUSE_MS: f64 = 900.0;

/// What recording a new shortcut came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    Going,
    Done(Binding),
    /// Escape first: the old shortcut stays.
    Cancelled,
}

/// "Press the keys…" in the settings: up to three presses, ended by a pause of
/// [RECORD_PAUSE_MS] or by the third press. Times are milliseconds on any clock that only goes
/// forward.
#[derive(Debug, Default, Clone)]
pub struct Recorder {
    presses: Vec<Press>,
    last: f64,
}

impl Recorder {
    pub fn feed(&mut self, key: Key, m: Modifiers, now: f64) -> Recorded {
        if is_modifier(key) {
            return Recorded::Going;
        }
        if key == Key::Escape && self.presses.is_empty() {
            return Recorded::Cancelled;
        }
        self.presses.push(Press::from_press(key, m));
        self.last = now;
        if self.presses.len() == 3 {
            return self.finish();
        }
        Recorded::Going
    }

    pub fn tick(&mut self, now: f64) -> Recorded {
        if !self.presses.is_empty() && now - self.last > RECORD_PAUSE_MS {
            return self.finish();
        }
        Recorded::Going
    }

    /// When [Self::tick] next has something to do.
    pub fn deadline(&self) -> Option<f64> {
        (!self.presses.is_empty()).then_some(self.last + RECORD_PAUSE_MS)
    }

    /// The presses so far, as a label ("Ctrl+W").
    pub fn so_far(&self) -> String {
        Binding::from_presses(&self.presses).map(|b| b.label()).unwrap_or_default()
    }

    fn finish(&mut self) -> Recorded {
        let b = Binding::from_presses(&std::mem::take(&mut self.presses));
        b.map_or(Recorded::Cancelled, Recorded::Done)
    }
}
