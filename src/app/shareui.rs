//! The Share button at the top right and the window it opens (INTENTIONS 76). What the window
//! says lives in `crate::share`.

use super::*;

/// The open Share window, with the screenshots once they are loaded.
#[derive(Default)]
pub(super) struct ShareWindow {
    shots: Vec<egui::TextureHandle>,
}

impl App {
    /// The Share button: a filled rounded button with a share sign (three joined dots).
    pub(super) fn share_button(&mut self, ui: &mut egui::Ui) {
        let label = self.tr("Share", "Teilen");
        let font = FontId::proportional(13.0);
        let text_w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x);
        let (rect, r) = ui.allocate_exact_size(Vec2::new(text_w + 40.0, 24.0), Sense::click());
        let fill = if r.is_pointer_button_down_on() {
            Color32::from_rgb(0x5c, 0x12, 0x85)
        } else if r.hovered() {
            Color32::from_rgb(0x69, 0x15, 0x97)
        } else {
            ACCENT
        };
        let p = ui.painter();
        p.rect_filled(rect, 12.0, fill);
        // The share sign: one dot on the left joined to two on the right.
        let o = rect.left_center() + Vec2::new(16.0, 0.0);
        let dots = [o + Vec2::new(-4.5, 0.0), o + Vec2::new(4.5, -5.0), o + Vec2::new(4.5, 5.0)];
        let line = Stroke::new(1.4, Color32::WHITE);
        p.line_segment([dots[0], dots[1]], line);
        p.line_segment([dots[0], dots[2]], line);
        for d in dots {
            p.circle_filled(d, 2.6, Color32::WHITE);
        }
        p.text(rect.left_center() + Vec2::new(28.0, 0.0), egui::Align2::LEFT_CENTER, label, font, Color32::WHITE);
        let r = helpui::mark("top.share", r.on_hover_text(self.tr("Share this vault with someone", "Diesen Tresor mit jemandem teilen")).on_hover_cursor(egui::CursorIcon::PointingHand));
        if r.clicked() {
            self.count("share", false);
            self.share = if self.share.is_some() { None } else { Some(ShareWindow::default()) };
        }
    }

    /// The Share window: the steps to share the vault's folder in Nextcloud, Nextcloud's
    /// screenshots, its guide and the video.
    pub(super) fn share_window(&mut self, ctx: &egui::Context) {
        let Some(win) = self.share.as_mut() else { return };
        if win.shots.is_empty() {
            for (i, s) in crate::share::screenshots().iter().enumerate() {
                if let Ok(img) = image::load_from_memory(s.png) {
                    let img = img.to_rgba8();
                    let size = [img.width() as usize, img.height() as usize];
                    win.shots.push(ctx.load_texture(format!("share-shot-{i}"), egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR));
                }
            }
        }
        let shots = win.shots.clone();
        let de = self.settings.language == crate::when::Language::German;
        let vault = self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.root.display().to_string());
        let mut open = true;
        let mut count = None;
        egui::Window::new(self.tr("Share this vault", "Diesen Tresor teilen"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .default_height(560.0)
            .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-12.0, 44.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                    ui.label(if de {
                        "Ein Tresor ist ein Ordner. Du teilst ihn wie jeden Ordner in Nextcloud; wer ihn bekommt, öffnet ihn in OneCoat und ihr schreibt in denselben Notizen."
                    } else {
                        "A vault is a folder. You share it like any folder in Nextcloud; whoever gets it opens it in OneCoat and you both write in the same notes."
                    });
                    ui.add_space(6.0);
                    for (i, s) in crate::share::steps(&vault, de).iter().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(format!("{}.", i + 1)).strong());
                            ui.label(s);
                        });
                    }
                    ui.add_space(8.0);
                    for (s, tex) in crate::share::screenshots().iter().zip(&shots) {
                        // At most 360 px wide and framed, so it reads as a picture of Nextcloud.
                        let w = (ui.available_width() - 8.0).min(tex.resolution_vec2().x).min(360.0);
                        let size = tex.resolution_vec2() * (w / tex.resolution_vec2().x);
                        egui::Frame::new().stroke(Stroke::new(1.0, Color32::from_gray(200))).corner_radius(4.0).inner_margin(2.0).show(ui, |ui| {
                            ui.add(egui::Image::new((tex.id(), size)).corner_radius(3.0));
                        });
                        ui.label(egui::RichText::new(if de { s.caption_de } else { s.caption_en }).italics().color(Color32::from_gray(90)));
                        ui.add_space(8.0);
                    }
                    ui.label(egui::RichText::new(crate::share::CREDIT).size(10.5).color(Color32::from_gray(120)));
                    ui.separator();
                    if helpui::mark("share.guide", ui.hyperlink_to(if de { "Nextclouds Anleitung zum Teilen (englisch)" } else { "Nextcloud's guide to sharing" }, crate::share::NEXTCLOUD_GUIDE)).clicked() {
                        count = Some("share_guide");
                    }
                    match crate::share::VIDEO {
                        Some(url) => {
                            if helpui::mark("share.video", ui.hyperlink_to(if de { "Videoanleitung auf YouTube" } else { "Video tutorial on YouTube" }, url)).clicked() {
                                count = Some("share_video");
                            }
                        }
                        None => {
                            ui.label(egui::RichText::new(if de { "Videoanleitung auf YouTube: kommt bald" } else { "Video tutorial on YouTube: coming soon" }).color(Color32::from_gray(110)));
                        }
                    }
                });
            });
        if let Some(id) = count {
            self.count(id, false);
        }
        if !open {
            self.share = None;
        }
    }
}
