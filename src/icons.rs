// SPDX-License-Identifier: GPL-3.0-or-later
// Icon outlines from Lucide (ISC, Lucide Contributors) and Feather (MIT, Cole Bemis), as the
// xnotes app uses them (MIT, Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The toolbar's icons: the xnotes app's line icons (`ui/icons/XnotesIcons.kt`, Feather and
//! Lucide shapes on a 24 × 24 grid, drawn as round-capped lines), plus the Lucide hand, pen and
//! pencil the app has no glyph of its own for. Each is drawn as an alpha mask the window tints.

use kurbo::{BezPath, PathEl};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Undo,
    Redo,
    Hand,
    Lasso,
    Text,
    Eraser,
    Pen,
    Pencil,
    Highlighter,
    Trash,
    Picture,
    NewPage,
    DeletePage,
    ZoomIn,
    ZoomOut,
    Fullscreen,
    Sidebar,
}

const FILE: &str = "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z";

impl Icon {
    pub const ALL: [Icon; 17] = [
        Icon::Undo,
        Icon::Redo,
        Icon::Hand,
        Icon::Lasso,
        Icon::Text,
        Icon::Eraser,
        Icon::Pen,
        Icon::Pencil,
        Icon::Highlighter,
        Icon::Trash,
        Icon::Picture,
        Icon::NewPage,
        Icon::DeletePage,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::Fullscreen,
        Icon::Sidebar,
    ];

    /// The icon's lines: SVG path data on the 24 × 24 grid, each string its own path.
    fn paths(self) -> &'static [&'static str] {
        match self {
            Icon::Undo => &["M9 14 4 9l5-5", "M20 20v-7a4 4 0 0 0-4-4H4"],
            Icon::Redo => &["M15 14l5-5-5-5", "M4 20v-7a4 4 0 0 1 4-4h12"],
            Icon::Hand => &[
                "M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2",
                "M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2",
                "M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8",
                "M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
            ],
            // A freehand loop in marching ants (the phone's lasso).
            Icon::Lasso => &[
                "M21.4 8.3Q22.9 10.4 21.7 12.8",
                "M19.7 14.9Q17.6 16.1 15.5 17.3",
                "M13 18.8Q10.8 19.9 8.4 19.6",
                "M5.7 18.5Q3.7 16.9 3.6 14.4",
                "M3.6 11.4Q3.7 9 4.9 6.9",
                "M7.1 4.9Q9.3 3.9 11.7 4.3",
                "M14.6 4.8Q17 5.4 19.1 6.4",
            ],
            // The phone's text box tool: a serif "T" held by corner handles.
            Icon::Text => &[
                "M3 8V4.5A1.5 1.5 0 0 1 4.5 3H8",
                "M16 3h3.5A1.5 1.5 0 0 1 21 4.5V8",
                "M21 16v3.5a1.5 1.5 0 0 1-1.5 1.5H16",
                "M8 21H4.5A1.5 1.5 0 0 1 3 19.5V16",
                "M7.5 9.5v-2h9v2",
                "M12 7.5v9",
                "M9 16.5h6",
            ],
            Icon::Eraser => &["m7 21-4.3-4.3a1.7 1.7 0 0 1 0-2.4l9.6-9.6a1.7 1.7 0 0 1 2.4 0l5.6 5.6a1.7 1.7 0 0 1 0 2.4L13 21Z", "M22 21H7"],
            // A fountain pen's nib (Lucide "pen-tool").
            Icon::Pen => &[
                "M15.707 21.293a1 1 0 0 1-1.414 0l-1.586-1.586a1 1 0 0 1 0-1.414l5.586-5.586a1 1 0 0 1 1.414 0l1.586 1.586a1 1 0 0 1 0 1.414z",
                "m18 13-1.375-6.874a1 1 0 0 0-.746-.776L3.235 2.028a1 1 0 0 0-1.207 1.207L5.35 15.879a1 1 0 0 0 .776.746L13 18",
                "m2.3 2.3 7.286 7.286",
                "M9 11a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
            ],
            Icon::Pencil => &["M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z", "m15 5 4 4"],
            Icon::Highlighter => &["M9 11l-6 6v3h9l3-3", "M22 12l-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4"],
            Icon::Trash => &["M3 6h18", "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"],
            Icon::Picture => &["M3 3h18v18H3Z", "M7 8.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0", "M21 15l-5-5L5 21"],
            Icon::NewPage => &[FILE, "M14 2v6h6", "M12 18v-6", "M9 15h6"],
            Icon::DeletePage => &[FILE, "M14 2v6h6", "M9 15h6"],
            Icon::ZoomIn => &["M3 11a8 8 0 1 0 16 0a8 8 0 1 0-16 0", "M21 21l-4.35-4.35", "M11 8v6", "M8 11h6"],
            Icon::ZoomOut => &["M3 11a8 8 0 1 0 16 0a8 8 0 1 0-16 0", "M21 21l-4.35-4.35", "M8 11h6"],
            Icon::Fullscreen => &["M15 3h6v6", "M9 21H3v-6", "M21 3l-7 7", "M3 21l7-7"],
            Icon::Sidebar => &["M3 3h18v18H3Z", "M9 3v18"],
        }
    }
}

/// The line width on the 24-unit grid: a little lighter than the phone's 2, as OneNote's icons are.
const LINE: f32 = 1.75;

/// [icon] drawn into a [px] × [px] square: one coverage byte per pixel, row by row.
pub fn mask(icon: Icon, px: u32) -> Vec<u8> {
    let px = px.max(1);
    let Some(mut pixmap) = tiny_skia::Pixmap::new(px, px) else { return vec![0; (px * px) as usize] };
    let scale = px as f32 / 24.0;
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(0, 0, 0, 255);
    paint.anti_alias = true;
    let stroke = tiny_skia::Stroke { width: LINE, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    for d in icon.paths() {
        let Ok(bez) = BezPath::from_svg(d) else { continue };
        let mut pb = tiny_skia::PathBuilder::new();
        for el in bez.elements() {
            match *el {
                PathEl::MoveTo(p) => pb.move_to(p.x as f32, p.y as f32),
                PathEl::LineTo(p) => pb.line_to(p.x as f32, p.y as f32),
                PathEl::QuadTo(a, p) => pb.quad_to(a.x as f32, a.y as f32, p.x as f32, p.y as f32),
                PathEl::CurveTo(a, b, p) => pb.cubic_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32, p.x as f32, p.y as f32),
                PathEl::ClosePath => pb.close(),
            }
        }
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, tiny_skia::Transform::from_scale(scale, scale), None);
        }
    }
    pixmap.pixels().iter().map(|p| p.alpha()).collect()
}
