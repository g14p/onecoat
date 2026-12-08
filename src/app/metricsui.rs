//! The usage metrics chart (debug mode): a horizontal bar per number of uses, the events used
//! that often beside it; never-used events last, in orange, when shown. Export and reset.

use super::App;
use crate::metrics::{self, Bar, Metrics};
use eframe::egui::{self, Color32, FontId, RichText, Sense, Vec2};

/// The chart window's own state.
#[derive(Default)]
pub(super) struct MetricsChart {
    pub show_unused: bool,
    pub filter: String,
}

const FONT: f32 = 11.0;
const UNUSED: Color32 = Color32::from_rgb(200, 100, 0);
const BAR: Color32 = Color32::from_rgb(90, 120, 200);
const FOUND: Color32 = Color32::from_rgb(255, 242, 180);

impl App {
    pub(super) fn open_metrics_chart(&mut self) {
        self.metrics_chart.get_or_insert_with(MetricsChart::default);
    }

    pub(super) fn metrics_chart_window(&mut self, ctx: &egui::Context) {
        let de = self.de();
        let Some(chart) = self.metrics_chart.as_mut() else { return };
        let tr = |en: &'static str, g: &'static str| if de { g } else { en };
        let screen = ctx.content_rect().size();
        let mut open = true;
        let (mut export, mut reset) = (false, false);
        let bars = metrics::bars(&self.metrics, chart.show_unused);
        let since = self.metrics.since.map(metrics::day_string);
        let on = self.settings.usage_metrics;
        egui::Window::new(tr("Usage metrics", "Nutzungsstatistik"))
            .id(egui::Id::unique("usage metrics chart"))
            .open(&mut open)
            .default_size(screen * 0.8)
            .default_pos(egui::pos2(screen.x * 0.1, screen.y * 0.1))
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let what = match &since {
                        Some(d) => format!("{} {d}", tr("Counting since", "Gezählt seit")),
                        None => tr("Nothing counted yet.", "Noch nichts gezählt.").to_string(),
                    };
                    ui.label(what);
                    if !on {
                        ui.label(RichText::new(tr("(usage metrics are off: nothing is counted)", "(Nutzungsstatistik ist aus: es wird nichts gezählt)")).color(UNUSED));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut chart.show_unused, tr("Show unused events", "Ungenutzte zeigen"));
                    ui.label(tr("Find:", "Suchen:"));
                    ui.add(egui::TextEdit::singleline(&mut chart.filter).desired_width(180.0).hint_text(tr("event name", "Name")));
                    export = ui.button(tr("Export…", "Exportieren…")).on_hover_text(tr("metrics.json into Downloads", "metrics.json nach Downloads")).clicked();
                    reset = ui.button(tr("Reset metrics", "Statistik zurücksetzen")).on_hover_text(tr("Deletes metrics.json: counting starts again today", "Löscht metrics.json: gezählt wird ab heute neu")).clicked();
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    chart_ui(ui, &bars, &self.metrics, &chart.filter, de);
                });
            });
        if export {
            self.export_metrics();
        }
        if reset {
            self.reset_metrics();
        }
        if !open {
            self.metrics_chart = None;
        }
    }

    pub(super) fn export_metrics(&mut self) {
        self.count("export_metrics", false);
        let json = serde_json::to_vec_pretty(&self.metrics.to_json()).unwrap_or_default();
        let home = crate::platform::home();
        let Some(dir) = crate::platform::downloads() else {
            self.tell(self.tr("Cannot export the usage metrics: no home folder", "Nutzungsstatistik nicht exportiert: kein Home-Ordner").into(), None);
            return;
        };
        let path = dir.join(crate::create::free_name(&dir, "metrics", ".json"));
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &json)) {
            Ok(()) => self.tell(format!("{} {}", self.tr("Usage metrics exported to", "Nutzungsstatistik exportiert nach"), crate::platform::shown_path(&path, home.as_deref())), Some(dir)),
            Err(e) => self.tell(format!("{} {}: {e}", self.tr("Cannot write", "Konnte nicht speichern:"), crate::platform::shown_path(&path, home.as_deref())), None),
        }
    }

    fn reset_metrics(&mut self) {
        self.metrics = Metrics::default();
        if let Some(f) = Metrics::default_file() {
            let _ = std::fs::remove_file(f);
        }
        self.tell(self.tr("Usage metrics reset: metrics.json deleted.", "Nutzungsstatistik zurückgesetzt: metrics.json gelöscht.").into(), None);
    }
}

/// The bars, one row each: the bar (its length the share of the most used), its count, and the
/// names of its events, wrapping. Hovering the names shows each event's last use.
fn chart_ui(ui: &mut egui::Ui, bars: &[Bar], m: &Metrics, filter: &str, de: bool) {
    if bars.is_empty() {
        ui.label(if de { "Keine Ereignisse." } else { "No events." });
        return;
    }
    let most = bars.iter().map(|b| b.uses).max().unwrap_or(1).max(1) as f32;
    let width = ui.available_width();
    let bar_room = (width * 0.3).clamp(80.0, 360.0);
    let font = FontId::proportional(FONT);
    for b in bars {
        let found = b.holds(filter, de);
        let frame = egui::Frame::new().inner_margin(2.0).fill(if found { FOUND } else { Color32::TRANSPARENT });
        frame.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_room, FONT + 4.0), Sense::hover());
                let len = if b.unused { bar_room * 0.04 } else { (b.uses as f32 / most * bar_room).max(2.0) };
                let fill = if b.unused { UNUSED } else { BAR };
                ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(len, rect.height())), 2.0, fill);
                let count = if b.unused { (if de { "nie" } else { "never" }).to_string() } else { b.uses.to_string() };
                ui.add_sized([44.0, FONT + 4.0], egui::Label::new(RichText::new(count).font(font.clone()).color(if b.unused { UNUSED } else { Color32::from_gray(40) })));
                let mut events: Vec<(String, &String)> = b.events.iter().map(|id| (metrics::label(id, de), id)).collect();
                events.sort_by_key(|(n, _)| n.to_lowercase());
                let names: Vec<&str> = events.iter().map(|(n, _)| n.as_str()).collect();
                let tip: String = events
                    .iter()
                    .map(|(_, id)| *id)
                    .map(|id| {
                        let last = m.get(id).and_then(|c| (c.uses > 0).then_some(c)).map_or_else(|| (if de { "nie genutzt" } else { "never used" }).to_string(), |c| {
                            let by = if c.by_shortcut > 0 { format!(", {} {}", c.by_shortcut, if de { "per Kürzel" } else { "by shortcut" }) } else { String::new() };
                            format!("{} {}{by}", if de { "zuletzt" } else { "last" }, metrics::day_string(c.last))
                        });
                        format!("{}: {last}", metrics::label(id, de))
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let text = RichText::new(names.join(" · ")).font(font.clone()).color(if b.unused { UNUSED } else { Color32::from_gray(30) });
                ui.add(egui::Label::new(text).wrap()).on_hover_text(tip);
            });
        });
    }
}
