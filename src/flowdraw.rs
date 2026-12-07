//! Drawing a laid-out flow page (flowpaint's primitives) with egui, in the phone's fonts.
//! Each font file is registered with egui once, under its own family name, the first time a
//! page needs it; a variable family draws bold from the same file at weight 700.

use crate::flowfonts::Fonts;
use crate::flowlayout::{FlowFrame, Rect as FRect, Rgba};
use crate::flowpaint::{paint_page, Prim};
use crate::flowview::{face_of, Face};
use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Stroke, Vec2};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The font files registered with egui so far, and those a page asked for since.
#[derive(Default)]
pub struct FlowFaces {
    registered: BTreeMap<String, std::path::PathBuf>,
    wanted: BTreeMap<String, std::path::PathBuf>,
}

impl FlowFaces {
    /// Register the font files pages asked for (egui uses them from the next frame on).
    pub fn register(&mut self, ctx: &egui::Context, fonts: &Fonts) {
        if self.wanted.is_empty() {
            return;
        }
        self.registered.append(&mut self.wanted);
        let mut defs = egui::FontDefinitions::default();
        let fallback = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        for (name, path) in &self.registered {
            let file = crate::flowfonts::FontFile { path: path.clone(), weight: None, fake_bold: false, fake_italic: false };
            let Some(data) = fonts.data(&file) else { continue };
            let blob: Arc<dyn AsRef<[u8]> + Send + Sync> = data;
            defs.font_data.insert(name.clone(), Arc::new(egui::FontData::from_blob(blob, 0)));
            let mut family = vec![name.clone()];
            family.extend(fallback.iter().cloned());
            defs.families.insert(FontFamily::Name(name.as_str().into()), family);
        }
        ctx.set_fonts(defs);
        ctx.request_repaint();
    }

    fn ready(&mut self, face: &Face) -> bool {
        if self.registered.contains_key(&face.name) {
            return true;
        }
        self.wanted.insert(face.name.clone(), face.path.clone());
        false
    }
}

fn color(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// Draw page [page]'s part of [frame], the page's content px (0, 0) at [origin], [s] points per
/// content px, only what reaches into [clip]. While [zooming], text is set at a few sizes and
/// scaled (zoomtext.rs), as text boxes are, so the font atlas isn't filled with every size.
#[allow(clippy::too_many_arguments)]
pub fn draw_page(painter: &egui::Painter, frame: &FlowFrame, page: usize, origin: Pos2, s: f32, clip: Rect, zooming: bool, fonts: &Fonts, faces: &mut FlowFaces) {
    if page >= frame.pages.len() || s <= 0.0 {
        return;
    }
    let to = |x: f64, y: f64| Pos2::new(origin.x + x as f32 * s, origin.y + y as f32 * s);
    let rect = |r: &FRect| Rect::from_min_max(to(r.x, r.y), to(r.right(), r.bottom()));
    let region = FRect::new(((clip.min.x - origin.x) / s) as f64, ((clip.min.y - origin.y) / s) as f64, (clip.width() / s) as f64, (clip.height() / s) as f64);
    for p in paint_page(frame, page, Some(region), true) {
        match p {
            Prim::Rect { rect: r, color: c, .. } => {
                painter.rect_filled(rect(&r), 0.0, color(c));
            }
            Prim::Bullet { cx, cy, radius, color: c } => {
                painter.circle_filled(to(cx, cy), radius as f32 * s, color(c));
            }
            Prim::Checkbox { rect: r, stroke, checked, color: c } => {
                let w = stroke as f32 * s;
                painter.rect_stroke(rect(&r), 0.0, Stroke::new(w, color(c)), egui::StrokeKind::Middle);
                if checked {
                    painter.rect_filled(rect(&r).shrink(r.w as f32 * s / 4.0), 0.0, color(c));
                }
            }
            Prim::CalloutIcon { x, y, size, color: c, .. } => {
                let r = Rect::from_min_size(to(x, y), Vec2::splat(size as f32 * s));
                painter.circle_stroke(r.center(), r.width() * 0.4, Stroke::new((r.width() * 0.09).max(1.0), color(c)));
                painter.circle_filled(r.center(), r.width() * 0.08, color(c));
            }
            Prim::Text(g) => {
                let face = face_of(fonts, &g.font);
                if !faces.ready(&face) {
                    continue; // drawn from the next frame on, once its font is registered
                }
                let size = g.font.size_px() as f32 * s;
                if size < 0.5 {
                    continue;
                }
                let c = color(g.color);
                let q = crate::zoomtext::layout_size(size, zooming);
                let k = if q > 0.0 { size / q } else { 1.0 };
                let mut fmt = egui::TextFormat { font_id: FontId::new(q, FontFamily::Name(face.name.as_str().into())), color: c, italics: face.fake_italic, ..Default::default() };
                if let Some(w) = face.weight {
                    fmt.coords = egui::epaint::text::VariationCoords::new([(b"wght", w)]);
                }
                let galley = painter.layout_job(egui::text::LayoutJob::single_section(g.text.clone(), fmt));
                // Placed by its baseline, where layout put it.
                let base = galley.rows.first().and_then(|r| r.row.glyphs.first().map(|gl| r.pos.y + gl.pos.y)).unwrap_or(q * 0.8);
                let at = to(g.x, g.baseline);
                let put = |dx: f32| {
                    let pos = at + Vec2::new(dx, -base);
                    if k == 1.0 {
                        painter.galley(pos, galley.clone(), c);
                    } else {
                        // Set at size q, scaled about the baseline start to the size wanted.
                        let mut shape = egui::Shape::galley(pos, galley.clone(), c);
                        let t = (at + Vec2::new(dx, 0.0)).to_vec2();
                        shape.transform(egui::emath::TSTransform::from_translation(t) * egui::emath::TSTransform::from_scaling(k) * egui::emath::TSTransform::from_translation(-t));
                        painter.add(shape);
                    }
                };
                if face.fake_bold {
                    put((size * 0.035).max(0.5));
                }
                put(0.0);
            }
        }
    }
}

/// The selection (a band over each line it covers) or, with none, the caret (at [spot] when a
/// click put it in empty space), on page [page]. With [block] (vim's normal mode) the caret
/// covers the character it is on, see-through.
#[allow(clippy::too_many_arguments)]
pub fn draw_caret(painter: &egui::Painter, frame: &FlowFrame, page: usize, origin: Pos2, s: f32, selection: Option<(crate::flowedit::FlowPos, crate::flowedit::FlowPos)>, caret: crate::flowedit::FlowPos, spot: Option<(usize, crate::flowlayout::Rect)>, caret_color: Color32, band: Color32, block: bool) {
    let to = |x: f64, y: f64| Pos2::new(origin.x + x as f32 * s, origin.y + y as f32 * s);
    match selection {
        Some((a, b)) => {
            for line in frame.pages.get(page).map_or(&[][..], |p| &p.lines[..]) {
                let p = line.para_index;
                if p < a.para || p > b.para {
                    continue;
                }
                let from = if p == a.para { a.offset.max(line.start_char) } else { line.start_char };
                let to_c = if p == b.para { b.offset.min(line.end_char) } else { line.end_char };
                if from > to_c || (from == to_c && (p == b.para || to_c < line.end_char)) {
                    continue;
                }
                let x0 = line.caret_x(from);
                // A selected line break shows as a sliver past the line's end.
                let x1 = if p < b.para && to_c == line.end_char { line.caret_x(to_c) + 6.0 } else { line.caret_x(to_c) };
                painter.rect_filled(Rect::from_min_max(to(x0, line.top), to(x1, line.bottom)), 0.0, band);
            }
        }
        None => {
            // A spot clicked in empty space shows the caret there; else it is at [caret].
            if let Some((pg, r)) = spot.or_else(|| frame.caret_rect(caret.para, caret.offset)) {
                if pg == page {
                    let top = to(r.x, r.y);
                    let w = if block {
                        // As wide as the character, or half the line's height past a line's end.
                        let next = frame.caret_rect(caret.para, caret.offset + 1).filter(|(p2, n)| *p2 == pg && (n.y - r.y).abs() < 0.5 && n.x > r.x);
                        next.map_or(r.h * 0.5, |(_, n)| n.x - r.x) as f32 * s
                    } else {
                        (r.w as f32 * s).max(1.5)
                    };
                    let fill = if block { caret_color.gamma_multiply(0.45) } else { caret_color };
                    painter.rect_filled(Rect::from_min_size(top, Vec2::new(w, r.h as f32 * s)), 0.0, fill);
                }
            }
        }
    }
}
