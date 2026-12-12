//! Which keys may move the keyboard focus between the window's buttons (INTENTIONS 53). egui
//! moves it with Tab, so the first Tab focused the File menu and typing into the flow stopped.
//! Now Tab moves the focus only while a text field has it (the settings, a rename); otherwise
//! Tab is OneCoat's own (in the flow: indent). Alt tapped alone focuses the File menu, as in
//! most desktop programs.

use eframe::egui::{Event, Key};

/// Take the Tab key events out of [events] when nothing has the keyboard focus ([focused]
/// false), so egui does not move the focus with them; they are returned for OneCoat's own use.
pub fn take_tabs(events: &mut Vec<Event>, focused: bool) -> Vec<Event> {
    if focused {
        return Vec::new();
    }
    let (tabs, rest): (Vec<Event>, Vec<Event>) = std::mem::take(events).into_iter().partition(|e| matches!(e, Event::Key { key: Key::Tab, .. }));
    *events = rest;
    tabs
}

/// Alt pressed and let go with nothing else in between: a tap that focuses the File menu.
#[derive(Debug, Default)]
pub struct AltTap {
    down: bool,
    alone: bool,
}

impl AltTap {
    /// Feed one frame's input: whether Alt is held, and whether anything else happened (a key,
    /// a click, a scroll, text). True on the frame Alt is let go after being tapped alone.
    pub fn feed(&mut self, alt: bool, other_input: bool) -> bool {
        if alt {
            if !self.down {
                self.down = true;
                self.alone = true;
            }
            if other_input {
                self.alone = false;
            }
            false
        } else {
            let tap = self.down && self.alone && !other_input;
            self.down = false;
            self.alone = false;
            tap
        }
    }
}

impl AltTap {
    /// Feed one frame's events in order: Alt going down and up comes as
    /// [Event::ModifiersChanged]. True when Alt was tapped alone in them.
    pub fn feed_events(&mut self, events: &[Event]) -> bool {
        let mut tap = false;
        for e in events {
            match e {
                Event::ModifiersChanged(m) => tap |= self.feed(m.alt, false),
                e if is_other_input(e) => {
                    let held = self.down;
                    tap |= self.feed(held, true);
                }
                _ => {}
            }
        }
        tap
    }
}

/// Whether [e] is input other than the pointer just moving: it makes an Alt press not a tap.
/// The modifier keys themselves (egui sends them as keys too) are not.
pub fn is_other_input(e: &Event) -> bool {
    if let Event::Key { key, .. } = e {
        return !crate::settings::is_modifier(*key);
    }
    matches!(e, Event::Text(_) | Event::PointerButton { .. } | Event::MouseWheel { .. } | Event::Copy | Event::Cut | Event::Paste(_))
}

/// The flow's edit and caret keys: which [crate::flowtype::Key] a key with [m] held asks for.
/// Ctrl+Backspace and Alt+Backspace delete a word back, Ctrl+U back to the line's start, Ctrl+K
/// on to its end (INTENTIONS 46, 58). None: not one of these (typed, or a shortcut).
pub fn flow_key(key: Key, m: eframe::egui::Modifiers) -> Option<crate::flowtype::Key> {
    use crate::flowtype::Key as K;
    let cmd = m.command;
    Some(match key {
        Key::ArrowLeft => if cmd { K::WordLeft } else { K::Left },
        Key::ArrowRight => if cmd { K::WordRight } else { K::Right },
        Key::ArrowUp => K::Up,
        Key::ArrowDown => K::Down,
        Key::Home => if cmd { K::Top } else { K::Home },
        Key::End => if cmd { K::Bottom } else { K::End },
        Key::Backspace => if cmd || m.alt { K::WordBackspace } else { K::Backspace },
        Key::U if cmd && !m.shift => K::LineBackspace,
        Key::K if cmd => K::LineDelete,
        Key::Delete => if cmd { K::WordDelete } else { K::Delete },
        Key::Enter => K::Enter,
        Key::Tab => if m.shift { K::Outdent } else { K::Indent },
        _ => return None,
    })
}

/// [flow_key] with the text's changeable shortcuts (Indent, Outdent, Ctrl+U, Ctrl+K) as set in [s].
pub fn flow_key_in(key: Key, m: eframe::egui::Modifiers, s: &crate::settings::Settings) -> Option<crate::flowtype::Key> {
    use crate::flowtype::Key as K;
    use crate::settings::Action as A;
    for (a, k) in [(A::Outdent, K::Outdent), (A::Indent, K::Indent), (A::DeleteToLineStart, K::LineBackspace), (A::DeleteToLineEnd, K::LineDelete)] {
        if s.pressed(a, key, m) {
            return Some(k);
        }
    }
    flow_key(key, m).filter(|k| !matches!(k, K::Indent | K::Outdent | K::LineBackspace | K::LineDelete))
}
