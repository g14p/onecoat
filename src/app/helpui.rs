//! The help (F1): "Type your question:" and the answers below it ([crate::howto]). Picking an
//! answer shows the way: a drawn pointer moves to each button, a drawn mouse beside it lights
//! the button it clicks (left or right), 0.6 s a click; the last button is lit yellow for a
//! second, not pressed, and whatever the walk opened closes again.
//!
//! The clicks are real egui input made up by OneCoat ([App::walk_input]): the menus open as if
//! you clicked them. The mouse itself is never moved; while the walk runs, the real pointer is
//! ignored and Escape stops it.

use super::{App, Ribbon};
use crate::howto::{self, Answer, Click};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::time::Instant;

/// Seconds a click takes, moving there included.
const CLICK: f32 = 0.6;
/// Seconds the pointer moves before it clicks.
const MOVE: f32 = 0.4;
/// Seconds the last button stays lit.
const LAST: f32 = 1.0;
/// Seconds to wait for a button to appear before giving up.
const WAIT: f32 = 2.0;
const YELLOW: Color32 = Color32::from_rgb(255, 214, 0);
const LIT: Color32 = Color32::from_rgb(0xd9, 0x48, 0x1a);

/// Where the buttons a how-to may name were drawn, by name, with the pass they were drawn in.
#[derive(Clone, Default)]
struct Marks(HashMap<String, (Rect, u64)>);

fn marks_id() -> egui::Id {
    egui::Id::unique("onecoat help marks")
}

/// Notes where the button [name] is drawn, so the help can show the way to it. Returns [r].
pub(super) fn mark(name: impl Into<String>, r: egui::Response) -> egui::Response {
    let pass = r.ctx.cumulative_pass_nr();
    let rect = r.rect;
    r.ctx.data_mut(|d| d.get_temp_mut_or_default::<Marks>(marks_id()).0.insert(name.into(), (rect, pass)));
    r
}

/// Where [name] was drawn in the last passes, if it was.
fn marked(ctx: &egui::Context, name: &str) -> Option<Rect> {
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Marks>(marks_id()).0.get(name).copied()).filter(|(_, p)| now.saturating_sub(*p) <= 3).map(|(r, _)| r)
}

/// The question window.
#[derive(Default)]
pub(super) struct Ask {
    query: String,
    at: usize,
    focus: bool,
    all: Vec<Answer>,
}

/// A walk through the clicks of an answer.
pub(super) struct Walk {
    steps: Vec<howto::Step>,
    de: bool,
    at: usize,
    step_start: Instant,
    from: Pos2,
    pos: Pos2,
    /// Pressed in the last pass: released in this one.
    pressed: Option<egui::PointerButton>,
    clicked: bool,
    /// Which mouse button is lit, until when.
    lit: Option<(bool, Instant)>,
    /// The last button, lit yellow until then.
    last: Option<(Rect, Instant)>,
    missing_since: Option<Instant>,
    ribbon: Ribbon,
    settings_open: bool,
}

impl App {
    /// F1: the question window, or away with it.
    pub(super) fn toggle_ask(&mut self) {
        self.ask = match self.ask {
            Some(_) => None,
            None => Some(Ask { focus: true, all: howto::catalogue(), ..Default::default() }),
        };
    }

    /// What an answer says under its title: what is not possible, and its shortcut or none.
    fn answer_note(&self, a: &Answer, de: bool) -> String {
        let keys = match a.action {
            Some(act) => format!("{} {}", self.tr("Shortcut:", "Tastenkürzel:"), if de { super::customize::german_keys(&self.settings.binding(act)) } else { self.settings.binding(act).label() }),
            None if !a.steps.is_empty() => self.tr("No shortcut", "Kein Tastenkürzel").to_string(),
            None => String::new(),
        };
        let limits = a.limits(de);
        match (limits.is_empty(), keys.is_empty()) {
            (true, _) => keys,
            (false, true) => limits.to_string(),
            (false, false) => format!("{limits} · {keys}"),
        }
    }

    pub(super) fn ask_ui(&mut self, ctx: &egui::Context) {
        let Some(a) = self.ask.as_mut() else { return };
        use egui::{Key, Modifiers as M};
        let (up, down, enter, esc) = ctx.input_mut(|i| (i.consume_key(M::NONE, Key::ArrowUp), i.consume_key(M::NONE, Key::ArrowDown), i.consume_key(M::NONE, Key::Enter), i.consume_key(M::NONE, Key::Escape)));
        let hits = howto::ask(&a.all, &a.query, 12);
        if down && !hits.is_empty() {
            a.at = (a.at + 1) % hits.len();
        }
        if up && !hits.is_empty() {
            a.at = (a.at + hits.len() - 1) % hits.len();
        }
        a.at = a.at.min(hits.len().saturating_sub(1));
        if esc {
            self.ask = None;
            return;
        }
        if enter {
            if let Some(&i) = hits.get(a.at) {
                let answer = a.all[i].clone();
                self.pick_answer(ctx, answer);
            }
            return;
        }
        let answers: Vec<(usize, Answer)> = hits.iter().map(|&i| (i, a.all[i].clone())).collect();
        let de = self.de();
        let rows: Vec<(usize, String, String)> = answers.iter().map(|(i, x)| (*i, x.title(de).to_string(), self.answer_note(x, de))).collect();
        let screen = ctx.content_rect().size();
        let size = Vec2::new((screen.x * 0.33).max(380.0), (screen.y * 0.33).max(260.0));
        let (title, hint, none) = (
            self.tr("Type your question:", "Stell deine Frage:"),
            self.tr("e.g. How to insert a PDF", "z. B. Wie füge ich ein PDF ein"),
            self.tr("No answer found. Try other words, or File → Help pages.", "Keine Antwort gefunden. Andere Wörter versuchen, oder Datei → Hilfeseiten."),
        );
        let Some(a) = self.ask.as_mut() else { return };
        let mut picked = None;
        let area = egui::Area::new(egui::Id::unique("onecoat-help-ask")).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(size.x);
                ui.set_height(size.y);
                ui.label(egui::RichText::new(title).size(15.0).strong());
                let before = a.query.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut a.query).hint_text(hint).font(FontId::proportional(16.0)).desired_width(f32::INFINITY));
                if std::mem::take(&mut a.focus) {
                    r.request_focus();
                }
                if a.query != before {
                    a.at = 0;
                }
                ui.add_space(6.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if rows.is_empty() && !a.query.trim().is_empty() {
                        ui.label(egui::RichText::new(none).color(Color32::from_gray(110)));
                    }
                    for (k, (i, title, note)) in rows.iter().enumerate() {
                        let inner = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 5)).corner_radius(4.0).fill(if k == a.at { Color32::from_rgb(0xe8, 0xe0, 0xf2) } else { Color32::TRANSPARENT }).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(egui::RichText::new(title).size(14.5).color(Color32::from_gray(20)));
                            if !note.is_empty() {
                                ui.label(egui::RichText::new(note).size(11.5).color(Color32::from_gray(110)));
                            }
                        });
                        let resp = ui.interact(inner.response.rect, ui.scope_id().with(("answer", k)), Sense::click());
                        if resp.hovered() && k != a.at {
                            ui.painter().rect_filled(inner.response.rect, 4.0, Color32::from_black_alpha(8));
                        }
                        if resp.clicked() {
                            picked = Some(*i);
                        }
                    }
                });
            });
        });
        if let Some(i) = picked {
            let answer = a.all[i].clone();
            self.pick_answer(ctx, answer);
            return;
        }
        // A click elsewhere closes it.
        if ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| !area.response.rect.contains(q)) {
            self.ask = None;
        }
    }

    /// An answer was picked: its walk starts (one without clicks stays shown as text).
    fn pick_answer(&mut self, ctx: &egui::Context, a: Answer) {
        self.count("help_answer", false);
        if a.steps.is_empty() {
            let de = self.de();
            self.tell(format!("{}: {}", a.title(de), a.limits(de)), None);
            self.ask = None;
            return;
        }
        if a.id == "help_pages" {
            self.ask = None;
            self.help_open = true;
            return;
        }
        self.ask = None;
        let start = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_else(|| ctx.content_rect().center());
        self.walk = Some(Walk {
            steps: a.steps,
            de: self.de(),
            at: 0,
            step_start: Instant::now(),
            from: start,
            pos: start,
            pressed: None,
            clicked: false,
            lit: None,
            last: None,
            missing_since: None,
            ribbon: self.ribbon,
            settings_open: self.settings_open,
        });
    }

    /// Before egui reads the input, during a walk: the real pointer is dropped and the walk's
    /// pointer moves and clicks instead. Escape stops the walk.
    pub(super) fn walk_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if std::mem::take(&mut self.walk_over) {
            // The walk's pointer leaves, so nothing it was over stays hovered.
            raw.events.push(egui::Event::PointerGone);
        }
        let Some(w) = self.walk.as_mut() else { return };
        if raw.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. })) {
            raw.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Escape, .. }));
            self.end_walk(ctx, None);
            return;
        }
        raw.events.retain(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::MouseWheel { .. } | egui::Event::PointerGone));
        let now = Instant::now();
        if let Some((_, until)) = w.last {
            if now >= until {
                self.end_walk(ctx, None);
            }
            return;
        }
        if let Some(b) = w.pressed.take() {
            raw.events.push(egui::Event::PointerButton { pos: w.pos, button: b, pressed: false, modifiers: Default::default() });
            w.clicked = true;
            return;
        }
        let Some(step) = w.steps.get(w.at).cloned() else {
            self.end_walk(ctx, None);
            return;
        };
        let Some(rect) = marked(ctx, &step.target) else {
            let since = *w.missing_since.get_or_insert(now);
            w.step_start = now;
            if since.elapsed().as_secs_f32() > WAIT {
                let msg = self.tr("Could not show the way from here: a button on it is not there now (open a note or a folder first?).", "Den Weg kann ich von hier nicht zeigen: ein Knopf darauf ist gerade nicht da (erst eine Notiz oder einen Ordner öffnen?).");
                self.end_walk(ctx, Some(msg.to_string()));
            }
            return;
        };
        w.missing_since = None;
        let t = now.duration_since(w.step_start).as_secs_f32();
        let e = (t / MOVE).min(1.0);
        let ease = e * e * (3.0 - 2.0 * e);
        let target = rect.center();
        w.pos = w.from + (target - w.from) * ease;
        raw.events.push(egui::Event::PointerMoved(w.pos));
        let last = w.at + 1 == w.steps.len();
        if last && e >= 1.0 {
            w.last = Some((rect, now + std::time::Duration::from_secs_f32(LAST)));
            return;
        }
        if !last && !w.clicked && t >= MOVE + 0.05 {
            match &step.click {
                Click::Left | Click::Right => {
                    let right = step.click == Click::Right;
                    let b = if right { egui::PointerButton::Secondary } else { egui::PointerButton::Primary };
                    raw.events.push(egui::Event::PointerButton { pos: w.pos, button: b, pressed: true, modifiers: Default::default() });
                    w.pressed = Some(b);
                    w.lit = Some((right, now + std::time::Duration::from_secs_f32(0.18)));
                }
                Click::Type { en, de } => {
                    raw.events.push(egui::Event::Text(if w.de { de.clone() } else { en.clone() }));
                    w.clicked = true;
                }
            }
        }
        if w.clicked && t >= CLICK {
            w.at += 1;
            w.from = w.pos;
            w.step_start = now;
            w.clicked = false;
        }
    }

    /// The walk is over: what it opened closes, the real pointer counts again.
    fn end_walk(&mut self, ctx: &egui::Context, failed: Option<String>) {
        let Some(w) = self.walk.take() else { return };
        self.walk_over = true;
        egui::Popup::close_all(ctx);
        self.ribbon = w.ribbon;
        if !w.settings_open {
            self.settings_open = false;
            self.settings_query.clear();
        }
        if let Some(m) = failed {
            self.tell(m, None);
        }
        ctx.request_repaint();
    }

    /// The walk's pointer, its mouse and the last button lit, over everything.
    pub(super) fn walk_ui(&mut self, ctx: &egui::Context) {
        let Some(w) = self.walk.as_ref() else { return };
        ctx.request_repaint();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("onecoat-help-walk")));
        let now = Instant::now();
        if let Some((r, _)) = w.last {
            let r = r.expand(3.0);
            p.rect_filled(r, 4.0, YELLOW.gamma_multiply(0.35));
            p.rect_stroke(r, 4.0, Stroke::new(2.5, YELLOW), egui::StrokeKind::Outside);
        }
        let lit = w.lit.filter(|(_, until)| now < *until).map(|(right, _)| right);
        draw_pointer(&p, w.pos);
        draw_mouse(&p, w.pos + Vec2::new(18.0, 16.0), lit);
    }
}

/// An arrow pointer with its tip at [at].
fn draw_pointer(p: &egui::Painter, at: Pos2) {
    let pts: Vec<Pos2> = [(0.0, 0.0), (0.0, 17.0), (4.5, 13.0), (7.5, 20.0), (10.0, 19.0), (7.0, 12.5), (12.5, 12.5)].iter().map(|(x, y)| at + Vec2::new(*x, *y)).collect();
    p.add(egui::Shape::convex_polygon(pts.clone(), Color32::WHITE, Stroke::NONE));
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.3, Color32::BLACK)));
}

/// A small mouse; [lit]: Some(false) the left button pressed, Some(true) the right one.
fn draw_mouse(p: &egui::Painter, at: Pos2, lit: Option<bool>) {
    let body = Rect::from_min_size(at, Vec2::new(18.0, 26.0));
    let split = body.top() + 11.0;
    p.rect_filled(body, 9.0, Color32::from_gray(250));
    if let Some(right) = lit {
        // The pressed half, dipped a little.
        let half = if right { Rect::from_min_max(Pos2::new(body.center().x, body.top()), Pos2::new(body.right(), split)) } else { Rect::from_min_max(body.min, Pos2::new(body.center().x, split)) };
        let radius = if right { egui::CornerRadius { ne: 9, ..Default::default() } } else { egui::CornerRadius { nw: 9, ..Default::default() } };
        p.rect_filled(half.translate(Vec2::new(0.0, 1.0)), radius, LIT);
    }
    p.rect_stroke(body, 9.0, Stroke::new(1.4, Color32::from_gray(40)), egui::StrokeKind::Inside);
    p.line_segment([Pos2::new(body.left() + 1.0, split), Pos2::new(body.right() - 1.0, split)], Stroke::new(1.2, Color32::from_gray(40)));
    p.line_segment([Pos2::new(body.center().x, body.top() + 1.0), Pos2::new(body.center().x, split)], Stroke::new(1.2, Color32::from_gray(40)));
}
