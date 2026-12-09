// SPDX-License-Identifier: GPL-3.0-or-later
//! A page drawn into a picture without the window (INTENTIONS 96): what the PDF export puts on a
//! PDF page. It draws what the window draws, in the same order and with the same pieces: the
//! paper, its template or pattern, the PDF page under it, the flow text, then the items — the
//! pencil with its grain and the pressed paper's light and shadow (pencil.rs), overlapping pencil
//! strokes composited as on screen (layering.rs), translucent ink and the highlighter see-through.
//! Text is drawn from the same font files' outlines.

use crate::flowfonts::Fonts;
use crate::flowlayout::FlowFrame;
use crate::note::{Item, Note, Page, Pattern};
use std::sync::Arc;
use tiny_skia::{FillRule, IntSize, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke as SkStroke, Transform};

/// Picture pixels per content px: 2, so a note's 150 dpi becomes 300 dpi, print quality.
pub const EXPORT_SCALE: f32 = 2.0;
/// Most pixels a page's picture may have (a huge canvas is drawn coarser instead).
pub const MAX_PIXELS: f32 = 60_000_000.0;

type Rgba = [u8; 4];

fn paint(c: Rgba, alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], (c[3] as f32 * alpha).round().clamp(0.0, 255.0) as u8);
    p.anti_alias = true;
    p
}

/// The paper of [page] (margins included) in content px: `[x, y, w, h]`, x and y where content
/// px (0, 0) is relative to the paper's corner, negated.
pub fn paper_of(page: &Page) -> (f32, f32, f32, f32) {
    let [ml, mt, mr, mb] = page.insets.map(|v| v as f32);
    let [ox, oy] = page.origin.map(|v| v as f32);
    (ml - ox, mt - oy, page.width as f32 + ml + mr, page.height as f32 + mt + mb)
}

/// The picture scale for [page]: [scale], less when the page would pass [MAX_PIXELS].
pub fn scale_for(page: &Page, scale: f32) -> f32 {
    let (_, _, w, h) = paper_of(page);
    let full = w * h * scale * scale;
    if full > MAX_PIXELS { (MAX_PIXELS / (w * h)).sqrt() } else { scale }
}

/// Page [index] of [note] drawn at [scale] picture px per content px, its paper filling the
/// picture. [flow] is the note's flow laid out (None: laid out here from the note).
pub fn render_page(note: &Note, flow: Option<&FlowFrame>, index: usize, scale: f32) -> Option<Pixmap> {
    let page = note.pages.get(index)?;
    let k = scale_for(page, scale);
    let (dx, dy, pw, ph) = paper_of(page);
    let mut pm = Pixmap::new((pw * k).round().max(1.0) as u32, (ph * k).round().max(1.0) as u32)?;
    // Content px → picture px.
    let tf = Transform::from_row(k, 0.0, 0.0, k, dx * k, dy * k);
    let paper = page.style.page_color.unwrap_or([255, 255, 255, 255]);
    pm.fill(tiny_skia::Color::from_rgba8(paper[0], paper[1], paper[2], 255));
    if let Some((t, spec)) = note.template_page(index) {
        let wpx = pm.width() as f64;
        if let Some(r) = t.render(&spec, wpx / spec.paper[2]) {
            if let Some(img) = pixmap_of(r.width, r.height, r.rgba) {
                let sx = pm.width() as f32 / img.width() as f32;
                let sy = pm.height() as f32 / img.height() as f32;
                pm.draw_pixmap(0, 0, img.as_ref(), &smooth(), Transform::from_scale(sx, sy), None);
            }
        }
    }
    ruling(&mut pm, page, k);
    if let (Some(pdf_page), Some(bytes)) = (page.pdf_page, &note.pdf) {
        pdf_background(&mut pm, page, pdf_page, bytes, tf, k);
    }
    let laid = if flow.is_none() { crate::flowview::note_flow(note).map(|f| crate::flowview::layout_note(&f, note, crate::flowview::shared_fonts())) } else { None };
    let flow = flow.or(laid.as_ref());
    if let Some(frame) = flow {
        draw_flow(&mut pm, frame, index, tf, crate::flowview::shared_fonts());
    }
    draw_items(&mut pm, note, page, tf, k);
    Some(pm)
}

fn smooth() -> PixmapPaint {
    PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..PixmapPaint::default() }
}

/// A premultiplied RGBA picture.
fn pixmap_of(w: usize, h: usize, rgba: Vec<u8>) -> Option<Pixmap> {
    Pixmap::from_vec(rgba, IntSize::from_wh(w as u32, h as u32)?)
}

/// Straight RGBA made premultiplied.
fn premultiplied(mut rgba: Vec<u8>) -> Vec<u8> {
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u16;
        if a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }
    rgba
}

/// The built-in pattern (lines, dots, grid) over the whole paper, as the window rules it.
fn ruling(pm: &mut Pixmap, page: &Page, k: f32) {
    let st = &page.style;
    if st.pattern == Pattern::None {
        return;
    }
    let step = st.spacing as f32 * k;
    if step < 3.0 {
        return;
    }
    let (w, h) = (pm.width() as f32, pm.height() as f32);
    let p = paint(st.pattern_color, 1.0);
    let line = SkStroke { width: (1.5 * k).max(0.6), ..SkStroke::default() };
    let mut b = PathBuilder::new();
    if matches!(st.pattern, Pattern::Lines | Pattern::Grid) {
        let mut y = step;
        while y < h {
            b.move_to(0.0, y);
            b.line_to(w, y);
            y += step;
        }
    }
    if st.pattern == Pattern::Grid {
        let mut x = step;
        while x < w {
            b.move_to(x, 0.0);
            b.line_to(x, h);
            x += step;
        }
    }
    if let Some(path) = b.finish() {
        pm.stroke_path(&path, &p, &line, Transform::identity(), None);
    }
    if st.pattern == Pattern::Dots {
        let r = (2.0 * k).max(0.8);
        let mut b = PathBuilder::new();
        let mut y = step;
        while y < h {
            let mut x = step;
            while x < w {
                b.push_circle(x, y, r);
                x += step;
            }
            y += step;
        }
        if let Some(path) = b.finish() {
            pm.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
        }
    }
}

/// The note's PDF page under [page], cut where room was inserted (pdf::bands), as on screen.
fn pdf_background(pm: &mut Pixmap, page: &Page, pdf_page: usize, bytes: &Arc<Vec<u8>>, tf: Transform, k: f32) {
    let (sw, sh) = page.source_size();
    let (w, h) = ((sw as f32 * k).round().max(1.0) as usize, (sh as f32 * k).round().max(1.0) as usize);
    let Ok(doc) = crate::pdf::PdfDoc::open(bytes.to_vec()) else { return };
    let Some(r) = doc.render(pdf_page, page.pdf_turn, w, h) else { return };
    let (rw, rh) = (r.width, r.height);
    let Some(img) = pixmap_of(rw, rh, premultiplied(r.rgba)) else { return };
    // Source px per picture px of the render.
    let (fx, fy) = (rw as f64 / sw, rh as f64 / sh);
    for bx in crate::pdf::bands(&page.rooms, sw, true) {
        for by in crate::pdf::bands(&page.rooms, sh, false) {
            let (x0, x1) = ((bx.from * fx).floor() as u32, ((bx.to * fx).ceil() as u32).min(rw as u32));
            let (y0, y1) = ((by.from * fy).floor() as u32, ((by.to * fy).ceil() as u32).min(rh as u32));
            let Some(part) = tiny_skia::IntRect::from_xywh(x0 as i32, y0 as i32, x1.saturating_sub(x0), y1.saturating_sub(y0)).and_then(|r| img.clone_rect(r)) else { continue };
            // The band's corner in content px, its pixels at the render's size.
            let at = tf.pre_translate((bx.from + bx.shift) as f32, (by.from + by.shift) as f32).pre_scale((1.0 / fx) as f32, (1.0 / fy) as f32);
            pm.draw_pixmap(0, 0, part.as_ref(), &smooth(), at, None);
        }
    }
}

/// [s] outlined from [font] at [size] px from (x, baseline): the glyphs' path, and the advance.
#[allow(clippy::too_many_arguments)]
fn outline(font: &skrifa::FontRef, weight: Option<f32>, s: &str, size: f32, x: f32, baseline: f32, advances: Option<&[f64]>, slant: f32) -> (Option<tiny_skia::Path>, f32) {
    use skrifa::MetadataProvider;
    let loc = match weight {
        Some(w) => font.axes().location([("wght", w)]),
        None => font.axes().location(std::iter::empty::<(&str, f32)>()),
    };
    let sz = skrifa::instance::Size::new(size);
    let charmap = font.charmap();
    let metrics = font.glyph_metrics(sz, &loc);
    let outlines = font.outline_glyphs();
    let mut pen = Pen { b: PathBuilder::new(), x, y: baseline, slant };
    for (i, ch) in s.chars().enumerate() {
        let gid = charmap.map(ch).unwrap_or_default();
        if let Some(g) = outlines.get(gid) {
            let _ = g.draw(skrifa::outline::DrawSettings::unhinted(sz, &loc), &mut pen);
        }
        pen.x += match advances.and_then(|a| a.get(i)) {
            Some(a) => *a as f32,
            None => metrics.advance_width(gid).unwrap_or(0.0),
        };
    }
    let end = pen.x;
    (pen.b.finish(), end)
}

struct Pen {
    b: PathBuilder,
    x: f32,
    y: f32,
    /// Fake italic: x shifted by this much per unit of height above the baseline.
    slant: f32,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x + y * self.slant, self.y - y)
    }
}

impl skrifa::outline::OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.at(x, y);
        self.b.move_to(a, b);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (a, b) = self.at(x, y);
        self.b.line_to(a, b);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (c0, c1) = self.at(cx, cy);
        let (a, b) = self.at(x, y);
        self.b.quad_to(c0, c1, a, b);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (c0, c1) = self.at(cx0, cy0);
        let (d0, d1) = self.at(cx1, cy1);
        let (a, b) = self.at(x, y);
        self.b.cubic_to(c0, c1, d0, d1, a, b);
    }
    fn close(&mut self) {
        self.b.close();
    }
}

/// Page [index]'s share of the flow: the same primitives the window draws (flowpaint.rs), with no
/// editing marks.
fn draw_flow(pm: &mut Pixmap, frame: &FlowFrame, index: usize, tf: Transform, fonts: &Fonts) {
    use crate::flowpaint::Prim;
    let rect = |r: &crate::flowlayout::Rect| tiny_skia::Rect::from_xywh(r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    for p in crate::flowpaint::paint_page(frame, index, None, false) {
        match p {
            Prim::Rect { rect: r, color, .. } => {
                if let Some(r) = rect(&r) {
                    pm.fill_rect(r, &paint(color, 1.0), tf, None);
                }
            }
            Prim::Bullet { cx, cy, radius, color } => {
                if let Some(path) = PathBuilder::from_circle(cx as f32, cy as f32, radius as f32) {
                    pm.fill_path(&path, &paint(color, 1.0), FillRule::Winding, tf, None);
                }
            }
            Prim::Checkbox { rect: r, stroke, checked, color } => {
                if let Some(rr) = rect(&r) {
                    let path = PathBuilder::from_rect(rr);
                    pm.stroke_path(&path, &paint(color, 1.0), &SkStroke { width: stroke as f32, ..SkStroke::default() }, tf, None);
                    let q = r.w as f32 / 4.0;
                    if let (true, Some(inner)) = (checked, tiny_skia::Rect::from_xywh(rr.x() + q, rr.y() + q, rr.width() - 2.0 * q, rr.height() - 2.0 * q)) {
                        pm.fill_rect(inner, &paint(color, 1.0), tf, None);
                    }
                }
            }
            Prim::CalloutIcon { x, y, size, color, .. } => {
                let (cx, cy, s) = ((x + size / 2.0) as f32, (y + size / 2.0) as f32, size as f32);
                if let Some(ring) = PathBuilder::from_circle(cx, cy, s * 0.4) {
                    pm.stroke_path(&ring, &paint(color, 1.0), &SkStroke { width: (s * 0.09).max(1.0), ..SkStroke::default() }, tf, None);
                }
                if let Some(dot) = PathBuilder::from_circle(cx, cy, s * 0.08) {
                    pm.fill_path(&dot, &paint(color, 1.0), FillRule::Winding, tf, None);
                }
            }
            Prim::Text(g) => {
                let file = fonts.resolve(&g.font);
                let data = fonts.data(&file);
                let font = data.as_deref().and_then(|d| skrifa::FontRef::new(d).ok());
                let fallback = skrifa::FontRef::new(epaint_default_fonts::UBUNTU_LIGHT).ok();
                let Some(font) = font.or(fallback) else { continue };
                let size = g.font.size_px() as f32;
                let advances = fonts.advances(&g.text, &g.font);
                let slant = if file.fake_italic { 0.2 } else { 0.0 };
                let (path, _) = outline(&font, file.weight, &g.text, size, g.x as f32, g.baseline as f32, Some(&advances), slant);
                if let Some(path) = path {
                    let p = paint(g.color, 1.0);
                    pm.fill_path(&path, &p, FillRule::Winding, tf, None);
                    if file.fake_bold {
                        pm.fill_path(&path, &p, FillRule::Winding, tf.pre_translate((size * 0.035).max(0.5), 0.0), None);
                    }
                }
            }
        }
    }
}

/// A text box: its text wrapped at its width, as the window lays it out (Ubuntu Light; Hack for
/// `mono`), the first line's top at the box's top.
fn draw_text_box(pm: &mut Pixmap, t: &crate::note::Text, tf: Transform) {
    use skrifa::MetadataProvider;
    let data = if t.face == "mono" { epaint_default_fonts::HACK_REGULAR } else { epaint_default_fonts::UBUNTU_LIGHT };
    let Ok(font) = skrifa::FontRef::new(data) else { return };
    let size = (t.point_size * 150.0 / 72.0) as f32;
    let loc = skrifa::instance::LocationRef::default();
    let m = font.metrics(skrifa::instance::Size::new(size), loc);
    let row = m.ascent - m.descent + m.leading;
    let gm = font.glyph_metrics(skrifa::instance::Size::new(size), loc);
    let charmap = font.charmap();
    let width = |s: &str| s.chars().map(|c| gm.advance_width(charmap.map(c).unwrap_or_default()).unwrap_or(0.0)).sum::<f32>();
    let wrap = t.width as f32;
    let mut lines: Vec<String> = vec![];
    for para in t.text.split('\n') {
        let mut line = String::new();
        for word in para.split_inclusive(' ') {
            if !line.is_empty() && width(&line) + width(word.trim_end()) > wrap {
                lines.push(std::mem::take(&mut line));
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    let p = paint(t.rgba, 1.0);
    for (i, l) in lines.iter().enumerate() {
        let base = t.y as f32 + m.ascent + i as f32 * row;
        if let (Some(path), _) = outline(&font, None, l, size, t.x as f32, base, None, 0.0) {
            pm.fill_path(&path, &p, FillRule::Winding, tf, None);
        }
    }
}

/// The page's items, in order.
fn draw_items(pm: &mut Pixmap, note: &Note, page: &Page, tf: Transform, k: f32) {
    use crate::layering::{Entry, PencilImage};
    let px = 1.0 / k;
    // Pencil strokes' images first: overlapping ones are composited into one (layering.rs).
    let mut pencil: Vec<Option<Arc<PencilImage>>> = vec![None; page.items.len()];
    for (i, it) in page.items.iter().enumerate() {
        if let Item::Stroke(st) = it {
            if crate::pencil::is_pencil(st) {
                let r = crate::ink::ribbon(st);
                if let Some(plan) = crate::pencil::pencil_plan(&r, px.max(crate::pencil::FINEST)) {
                    let c = plan.raster();
                    let rgba = crate::pencil::pencil_rgba(&c, [st.rgba[0], st.rgba[1], st.rgba[2]], crate::pencil::shown_opacity(st.rgba[3]));
                    pencil[i] = Some(Arc::new(PencilImage { x0: c.x0, y0: c.y0, px: c.px, width: c.width, height: c.height, rgba }));
                }
            }
        }
    }
    let entries: Vec<Entry> = pencil.iter().enumerate().map(|(i, p)| match (p, &page.items[i]) {
        (Some(im), _) => Entry::Pencil(i, im.area()),
        (None, Item::Stroke(st)) if crate::pencil::is_pencil(st) => Entry::Waiting,
        _ => Entry::Other,
    }).collect();
    // Item → Some(cluster image) for a cluster's first stroke, None for its others.
    let mut in_cluster: std::collections::HashMap<usize, Option<PencilImage>> = std::collections::HashMap::new();
    for members in crate::layering::clusters(&entries) {
        let imgs: Vec<&PencilImage> = members.iter().filter_map(|i| pencil[*i].as_deref()).collect();
        if let Some(c) = crate::layering::composite(&imgs, crate::gpupencil::BETWEEN) {
            for (n, i) in members.iter().enumerate() {
                in_cluster.insert(*i, if n == 0 { Some(c.clone()) } else { None });
            }
        }
    }
    let put = |pm: &mut Pixmap, im: &PencilImage| {
        let bytes: Vec<u8> = im.rgba.iter().flatten().copied().collect();
        if let Some(img) = pixmap_of(im.width, im.height, bytes) {
            pm.draw_pixmap(0, 0, img.as_ref(), &smooth(), tf.pre_translate(im.x0, im.y0).pre_scale(im.px, im.px), None);
        }
    };
    for (i, item) in page.items.iter().enumerate() {
        if let Some(c) = in_cluster.get(&i) {
            if let Some(c) = c {
                put(pm, c);
            }
            continue;
        }
        match item {
            Item::Stroke(st) => {
                if let Some(im) = &pencil[i] {
                    put(pm, im);
                    continue;
                }
                let r = crate::ink::ribbon(st);
                let alpha = st.highlighter_alpha.unwrap_or(1.0) as f32 * st.rgba[3] as f32 / 255.0;
                // The union of the stroke's footprint, drawn once: a stroke crossing itself
                // stays one even layer, as on screen.
                let Some(c) = crate::ink::coverage(&r, px) else { continue };
                let col = [st.rgba[0] as f32, st.rgba[1] as f32, st.rgba[2] as f32];
                let mut bytes = Vec::with_capacity(c.alpha.len() * 4);
                for &a in &c.alpha {
                    let a = a as f32 / 255.0 * alpha;
                    bytes.extend([(col[0] * a).round() as u8, (col[1] * a).round() as u8, (col[2] * a).round() as u8, (a * 255.0).round() as u8]);
                }
                if let Some(img) = pixmap_of(c.width, c.height, bytes) {
                    pm.draw_pixmap(0, 0, img.as_ref(), &smooth(), tf.pre_translate(c.x0, c.y0).pre_scale(c.px, c.px), None);
                }
            }
            Item::Text(t) => draw_text_box(pm, t, tf),
            Item::Shape(sh) => {
                let mut b = PathBuilder::new();
                for (n, p) in sh.outline.iter().enumerate() {
                    if n == 0 { b.move_to(p[0] as f32, p[1] as f32) } else { b.line_to(p[0] as f32, p[1] as f32) }
                }
                if sh.closed {
                    b.close();
                }
                let Some(path) = b.finish() else { continue };
                if let (Some(f), true) = (sh.fill, sh.closed && sh.outline.len() >= 3) {
                    pm.fill_path(&path, &paint(f, 1.0), FillRule::Winding, tf, None);
                }
                let line = SkStroke { width: (sh.width as f32).max(0.5 / k), line_join: tiny_skia::LineJoin::Round, ..SkStroke::default() };
                pm.stroke_path(&path, &paint(sh.stroke, 1.0), &line, tf, None);
            }
            Item::Tape(tp) => {
                let mut b = PathBuilder::new();
                for (n, p) in tp.points.iter().enumerate() {
                    if n == 0 { b.move_to(p[0] as f32, p[1] as f32) } else { b.line_to(p[0] as f32, p[1] as f32) }
                }
                if let Some(path) = b.finish() {
                    pm.stroke_path(&path, &paint(tp.rgba, 1.0), &SkStroke { width: tp.width as f32, ..SkStroke::default() }, tf, None);
                }
            }
            Item::Image(img) => {
                let Some(bytes) = note.assets.get(&img.asset) else { continue };
                let Ok(dec) = image::load_from_memory(bytes) else { continue };
                let rgba = dec.to_rgba8();
                let (iw, ih) = (rgba.width() as usize, rgba.height() as usize);
                let Some(pic) = pixmap_of(iw, ih, premultiplied(rgba.into_raw())) else { continue };
                let [x, y, w, h] = img.rect.map(|v| v as f32);
                let turn = (img.angle + img.orientation as f64 * std::f64::consts::FRAC_PI_2) as f32;
                let at = tf
                    .pre_translate(x + w / 2.0, y + h / 2.0)
                    .pre_concat(Transform::from_rotate(turn.to_degrees()))
                    .pre_translate(-w / 2.0, -h / 2.0)
                    .pre_scale(w / iw as f32, h / ih as f32);
                pm.draw_pixmap(0, 0, pic.as_ref(), &smooth(), at, None);
            }
            Item::Unknown(_) => {}
        }
    }
}
