// SPDX-License-Identifier: GPL-3.0-or-later
// Icon outlines from Lucide (ISC, Lucide Contributors) and Feather (MIT, Cole Bemis), as the
// xnotes app uses them (MIT, Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The window's icons (INTENTIONS 89). Each is an SVG file in the `icons` folder of the source
//! code (see [find_dir]): written there on start when it is missing, never overwritten or
//! deleted, so anyone can draw their own. `currentColor` in a
//! file is the toolbar's line colour, magenta ([INK_MARK]) the colour the pen draws in.
//!
//! The defaults: the xnotes app's line icons (`ui/icons/XnotesIcons.kt`, Feather and Lucide
//! shapes on a 24 × 24 grid, drawn as round-capped lines) and the Lucide hand; the pen, pencil
//! and highlighter seen from the front, tip down, in the colour they draw in, as OneNote shows
//! them (drawn anew here, not copied).

use std::path::{Path, PathBuf};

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
    /// The page in view fills the width (Ctrl+Shift+Plus).
    FitWidth,
    Fullscreen,
    Sidebar,
    /// The sort button above the notes list.
    Sort,
    /// The rail: the folder and notes lists.
    Books,
    /// The rail: search.
    Lens,
}

const FILE: &str = "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z";

impl Icon {
    pub const ALL: [Icon; 21] = [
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
        Icon::FitWidth,
        Icon::Fullscreen,
        Icon::Sidebar,
        Icon::Sort,
        Icon::Books,
        Icon::Lens,
    ];

    /// The file name in the icon folder, without `.svg`.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Undo => "undo",
            Icon::Redo => "redo",
            Icon::Hand => "hand",
            Icon::Lasso => "lasso",
            Icon::Text => "text",
            Icon::Eraser => "eraser",
            Icon::Pen => "pen",
            Icon::Pencil => "pencil",
            Icon::Highlighter => "highlighter",
            Icon::Trash => "trash",
            Icon::Picture => "picture",
            Icon::NewPage => "new-page",
            Icon::DeletePage => "delete-page",
            Icon::ZoomIn => "zoom-in",
            Icon::ZoomOut => "zoom-out",
            Icon::FitWidth => "fit-width",
            Icon::Fullscreen => "fullscreen",
            Icon::Sidebar => "sidebar",
            Icon::Sort => "sort",
            Icon::Books => "folders",
            Icon::Lens => "search",
        }
    }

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
            Icon::Pen | Icon::Pencil | Icon::Highlighter => &[],
            Icon::Trash => &["M3 6h18", "M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6", "M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"],
            Icon::Picture => &["M3 3h18v18H3Z", "M7 8.5a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0-3 0", "M21 15l-5-5L5 21"],
            Icon::NewPage => &[FILE, "M14 2v6h6", "M12 18v-6", "M9 15h6"],
            Icon::DeletePage => &[FILE, "M14 2v6h6", "M9 15h6"],
            Icon::ZoomIn => &["M3 11a8 8 0 1 0 16 0a8 8 0 1 0-16 0", "M21 21l-4.35-4.35", "M11 8v6", "M8 11h6"],
            Icon::ZoomOut => &["M3 11a8 8 0 1 0 16 0a8 8 0 1 0-16 0", "M21 21l-4.35-4.35", "M8 11h6"],
            // A page between two side bars, arrows out to them.
            Icon::FitWidth => &["M3 3v18", "M21 3v18", "M7 12h10", "M9 9l-3 3 3 3", "M15 9l3 3-3 3"],
            Icon::Fullscreen => &["M15 3h6v6", "M9 21H3v-6", "M21 3l-7 7", "M3 21l7-7"],
            Icon::Sidebar => &["M3 3h18v18H3Z", "M9 3v18"],
            // An arrow down beside lines growing shorter.
            Icon::Sort => &["M6 4v16", "M3 17l3 3 3-3", "M11 5h10", "M11 10h7", "M11 15h4"],
            Icon::Books => &["M4.5 4v16", "M9 4v16", "M13.5 4v16", "M16.5 4.5l4 15.5"],
            Icon::Lens => &["M3 10a7 7 0 1 0 14 0a7 7 0 1 0-14 0", "M15.2 15.2l5.8 5.8"],
        }
    }
}

/// The line width on the 24-unit grid: a little lighter than the phone's 2, as OneNote's icons are.
const LINE: f32 = 1.75;

/// In an icon file: the colour the pen draws in.
pub const INK_MARK: &str = "#ff00ff";

const HEAD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">"#;

/// The drawing tools, front on, tip down. The pen: a white body, a band and the tip in its colour.
const PEN: &str = r##"
  <path d="M7.5 2h9v9l-3 7h-3l-3-7z" fill="#ffffff"/>
  <path d="M7.5 2h2.6v9l0.4 7h0l-3-7z" fill="#ffffff"/>
  <path d="M13.9 2h2.6v9l-3 7h0l0.4-7z" fill="#000000" fill-opacity="0.18"/>
  <path d="M10.6 2.5h0.8v8.4h-0.8z" fill="#000000" fill-opacity="0.06"/>
  <path d="M8.1 7.6h7.8v2.6H8.1z" fill="#ff00ff"/>
  <path d="M8.1 7.6h2v2.6h-2z" fill="#ffffff" fill-opacity="0.25"/>
  <path d="M13.9 7.6h2v2.6h-2z" fill="#000000" fill-opacity="0.3"/>
  <path d="M7.5 2h9v9l-3 7h-3l-3-7z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>
  <path d="M10.5 18h3L12 22.2z" fill="#ff00ff" stroke="currentColor" stroke-width="0.9" stroke-linejoin="round"/>
  <path d="M12.2 18.3h1L12.1 21z" fill="#000000" fill-opacity="0.3"/>
"##;

/// The pencil: a hexagonal prism lit from the left (light face, shadowed face, a sheen), its paint in its colour with two edges showing, sharpened to
/// bare wood with the scalloped edge sharpening leaves, and the lead in its colour.
const PENCIL: &str = r##"
  <path d="M6 2h12v9H6z" fill="#ff00ff"/>
  <path d="M6 2h4v9H6z" fill="#ffffff" fill-opacity="0.22"/>
  <path d="M14 2h4v9h-4z" fill="#000000" fill-opacity="0.32"/>
  <path d="M10.6 2.6h1v7.8h-1z" fill="#ffffff" fill-opacity="0.35"/>
  <path d="M6 2h12v9H6z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>
  <path d="M10 2.7v7.8M14 2.7v7.8" stroke="#ffffff" stroke-opacity="0.55" stroke-width="0.9"/>
  <path d="M6 11q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0L13.3 19h-2.6z" fill="#efcf9f"/>
  <path d="M6 11q1 1.3 2 0l3.6 8h-0.9z" fill="#ffffff" fill-opacity="0.3"/>
  <path d="M14 11q1 1.3 2 0q1 1.3 2 0L13.3 19h-0.9z" fill="#7a4a10" fill-opacity="0.28"/>
  <path d="M6 11q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0q1 1.3 2 0L13.3 19h-2.6z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>
  <path d="M10.7 19h2.6L12 22.4z" fill="#ff00ff" stroke="currentColor" stroke-width="0.9" stroke-linejoin="round"/>
  <path d="M11.3 19.4h0.6L12 21.6z" fill="#ffffff" fill-opacity="0.4"/>
"##;

/// The highlighter: a broad white body with a cap band in its colour, and a slanted chisel tip.
const HIGHLIGHTER: &str = r##"
  <path d="M5 2h14v8l-2.5 4h-9L5 10z" fill="#ffffff"/>
  <path d="M15 2h4v8l-2.5 4h-2.5z" fill="#000000" fill-opacity="0.16"/>
  <path d="M8 2.6h1v10.8h-1z" fill="#ffffff"/>
  <path d="M5.6 2.6h12.8v3.2H5.6z" fill="#ff00ff"/>
  <path d="M15 2.6h3.4v3.2H15z" fill="#000000" fill-opacity="0.25"/>
  <path d="M5.6 2.6h3v3.2h-3z" fill="#ffffff" fill-opacity="0.3"/>
  <path d="M5 2h14v8l-2.5 4h-9L5 10z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>
  <path d="M7.5 14h9v3.6l-9 3.4z" fill="#ff00ff"/>
  <path d="M13.5 14h3v3.6l-3 1.1z" fill="#000000" fill-opacity="0.25"/>
  <path d="M7.5 14h9v3.6l-9 3.4z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>
"##;

/// The icon as OneCoat draws it when the folder has no file of its own for it.
pub fn default_svg(icon: Icon) -> String {
    let body = match icon {
        Icon::Pen => PEN.to_string(),
        Icon::Pencil => PENCIL.to_string(),
        Icon::Highlighter => HIGHLIGHTER.to_string(),
        _ => {
            let w = if matches!(icon, Icon::Books | Icon::Lens) { 2.2 } else { LINE };
            let mut out = String::from("\n");
            for d in icon.paths() {
                out.push_str(&format!(r#"  <path d="{d}" fill="none" stroke="currentColor" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>"#));
                out.push('\n');
            }
            out
        }
    };
    format!("{HEAD}{body}</svg>\n")
}

const README: &str = "OneCoat's icons
===============

Every icon OneCoat shows in its toolbar and lists is one SVG file here, on a 24 x 24 grid
(viewBox=\"0 0 24 24\"). Artists and new contributors are welcome to redraw them.

How to change one
  1. Open the file in any SVG editor (Inkscape, a text editor, ...).
  2. Keep a margin of about 1 unit to the edge of the grid.
  3. Save, and start OneCoat from this source folder (cargo run): it draws the files here.

Two colours are filled in when an icon is shown:
  currentColor   the line colour: grey, purple while the tool is picked
  #ff00ff        (magenta) the colour the pen, pencil or highlighter draws in

A missing file is drawn anew from OneCoat's own design when OneCoat starts (src/icons.rs);
a file that is here is never overwritten or deleted. Delete one to get OneCoat's own back.
A file OneCoat cannot read is skipped (its own design is shown) and left as it is.

The line icons follow Lucide (ISC) and Feather (MIT), see THIRD-PARTY-NOTICES.txt; the pen,
pencil and highlighter are OneCoat's own, drawn in the manner of OneNote's (not copied).
New drawings are contributed under OneCoat's license (GPL-3.0-or-later).
";

/// The icon folder: `$ONECOAT_ICONS` when set; else `icons/` in the source code, beside
/// `Cargo.toml` (created when the source code is there); else `share/onecoat-viewer/icons`
/// beside the installed program's `bin` (the Nix package puts them there). None: OneCoat draws its own.
pub fn find_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("ONECOAT_ICONS").map(PathBuf::from) {
        return Some(d);
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    if source.join("Cargo.toml").is_file() {
        return Some(source.join("icons"));
    }
    let exe = std::env::current_exe().ok()?;
    let shared = exe.parent()?.parent()?.join("share/onecoat-viewer/icons");
    shared.is_dir().then_some(shared)
}

/// Write the icons missing in [dir] (and a README); what is there stays. The files written.
pub fn ensure_dir(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let readme = dir.join("README.txt");
    if !readme.exists() {
        std::fs::write(&readme, README)?;
    }
    let mut written = vec![];
    for icon in Icon::ALL {
        let f = dir.join(format!("{}.svg", icon.name()));
        if !f.exists() {
            std::fs::write(&f, default_svg(icon))?;
            written.push(f);
        }
    }
    Ok(written)
}

/// The icon to draw: the file in [dir] when it is a drawing OneCoat can read (then true), else
/// OneCoat's own.
pub fn svg_for(dir: Option<&Path>, icon: Icon) -> (String, bool) {
    if let Some(text) = dir.and_then(|d| std::fs::read_to_string(d.join(format!("{}.svg", icon.name()))).ok()) {
        if parse(&text, [0; 3], [0; 3]).is_some() {
            return (text, true);
        }
    }
    (default_svg(icon), false)
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn parse(svg: &str, tint: [u8; 3], ink: [u8; 3]) -> Option<resvg::usvg::Tree> {
    let text = svg.replace("currentColor", &hex(tint));
    let ink = hex(ink);
    let text = ["#ff00ff", "#FF00FF", "#f0f", "#F0F"].iter().fold(text, |t, m| t.replace(m, &ink));
    resvg::usvg::Tree::from_str(&text, &resvg::usvg::Options::default()).ok()
}

/// [svg] drawn into a [px] × [px] square with the line colour [tint] and the drawing colour
/// [ink]: premultiplied RGBA, row by row. None when it is no drawing.
pub fn render(svg: &str, px: u32, tint: [u8; 3], ink: [u8; 3]) -> Option<Vec<[u8; 4]>> {
    let tree = parse(svg, tint, ink)?;
    let px = px.max(1);
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let size = tree.size();
    let (sx, sy) = (px as f32 / size.width().max(1e-3), px as f32 / size.height().max(1e-3));
    resvg::render(&tree, tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    Some(pixmap.pixels().iter().map(|p| [p.red(), p.green(), p.blue(), p.alpha()]).collect())
}
