//! The flow as the window shows it: the note's `flow.xml` read, the phone's fonts found where
//! they were shipped, and the flow laid out over the note's pages past a cover (as the phone's
//! `Editor.flowStart` does). Drawing the primitives is the window's part (app.rs).

use crate::flow::{self, TextFlow};
use crate::flowfonts::{FontSpec, Fonts};
use crate::flowlayout::{layout, FlowFrame, LayoutOptions, PageBox};
use crate::note::Note;
use std::path::{Path, PathBuf};

/// The entry of the note bundle the flow is kept in (the phone's `FlowXml.ENTRY_NAME`).
pub const ENTRY: &str = "flow.xml";

/// The note's flow, or None when it has none or nothing in it.
pub fn note_flow(note: &Note) -> Option<TextFlow> {
    let bytes = note.assets.get(ENTRY)?;
    let f = flow::read(bytes);
    (!f.is_empty()).then_some(f)
}

/// The page the flow starts on: past a cover, unless the cover is the only page.
pub fn first_page(note: &Note) -> usize {
    usize::from(note.pages.len() > 1 && note.pages[0].cover)
}

/// [flow] laid out on [note]'s pages, measured with [fonts].
pub fn layout_note(flow: &TextFlow, note: &Note, fonts: &Fonts) -> FlowFrame {
    let boxes: Vec<PageBox> = note.pages.iter().map(|p| PageBox { width: p.width, height: p.height }).collect();
    let opts = LayoutOptions { first_page: first_page(note), auto_color: Some(auto_color(note)), ..LayoutOptions::default() };
    layout(flow, &boxes, note.dpi.round().max(1.0) as u32, fonts, &opts)
}

/// Text colour when the flow sets none: near-black on light paper, light on dark paper (the
/// phone's `defaultTextColor`, which follows its theme; OneCoat follows the paper).
pub fn auto_color(note: &Note) -> crate::flowlayout::Rgba {
    let paper = note.pages.get(first_page(note)).and_then(|p| p.style.page_color).unwrap_or([255; 4]);
    let lum = 0.2126 * paper[0] as f64 + 0.7152 * paper[1] as f64 + 0.0722 * paper[2] as f64;
    if lum < 128.0 {
        crate::flowlayout::DEFAULT_TEXT_COLOR
    } else {
        [28, 28, 28, 255]
    }
}

/// Whether [dir] holds the phone's fonts (one folder per family).
fn has_fonts(dir: &Path) -> bool {
    dir.join("roboto/regular.ttf").is_file()
}

/// The first of [candidates] that holds the fonts.
pub fn fonts_dir_from(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|d| has_fonts(d)).cloned()
}

/// Where the fonts were shipped, looked for in this order: `$ONECOAT_FONTS`; `fonts/` next to the
/// program; `../share/onecoat-viewer/fonts/` from it (an installed or Nix build);
/// `~/.local/share/onecoat-viewer/fonts/`; and the source tree's `fonts/` (a `cargo run`).
pub fn fonts_dir() -> Option<PathBuf> {
    let mut c = Vec::new();
    if let Some(d) = std::env::var_os("ONECOAT_FONTS") {
        c.push(PathBuf::from(d));
    }
    if let Some(bin) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        c.push(bin.join("fonts"));
        c.push(bin.join("../share/onecoat-viewer/fonts"));
    }
    if let Some(h) = std::env::var_os("HOME") {
        c.push(PathBuf::from(h).join(".local/share/onecoat-viewer/fonts"));
    }
    c.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts")));
    fonts_dir_from(&c)
}

/// How one [FontSpec] is drawn: from the file at [path] (registered for drawing under [name]),
/// at [weight] on its `wght` axis when the family is variable, slanted or thickened when the
/// family has no italic or bold of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub name: String,
    pub path: PathBuf,
    pub weight: Option<f32>,
    pub fake_italic: bool,
    pub fake_bold: bool,
}

pub fn face_of(fonts: &Fonts, font: &FontSpec) -> Face {
    let f = fonts.resolve(font);
    let name = format!("flow:{}", f.path.strip_prefix(fonts.dir()).unwrap_or(&f.path).display());
    Face { name, path: f.path, weight: f.weight, fake_italic: f.fake_italic, fake_bold: f.fake_bold }
}

/// The fonts the window measures and draws the flow with, found once (see [fonts_dir]). With
/// none found, layout measures on estimates.
pub fn shared_fonts() -> &'static Fonts {
    static FONTS: std::sync::OnceLock<Fonts> = std::sync::OnceLock::new();
    FONTS.get_or_init(|| match fonts_dir() {
        Some(d) => Fonts::new(d),
        None => {
            eprintln!("OneCoat: the phone's fonts were not found (set ONECOAT_FONTS to their folder); flow text uses estimates");
            Fonts::new("/nonexistent/onecoat-fonts")
        }
    })
}

/// What a laid-out flow was made from: the flow.xml bytes (their address) and the pages' sizes
/// and first page. When it stays the same, the layout is reused.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowKey {
    bytes: usize,
    pages: Vec<[u64; 2]>,
    first: usize,
}

pub fn flow_key(note: &Note) -> Option<FlowKey> {
    let bytes = note.assets.get(ENTRY)?;
    Some(FlowKey {
        bytes: std::sync::Arc::as_ptr(bytes) as usize,
        pages: note.pages.iter().map(|p| [p.width.to_bits(), p.height.to_bits()]).collect(),
        first: first_page(note),
    })
}

/// Where [needle] is in the flow, as the search finds it (case and runs of white space ignored):
/// per line it covers, the page and the box `[x0, y0, x1, y1]` in the page's content px.
pub fn find_in_flow(flow: &TextFlow, frame: &FlowFrame, needle: &str) -> Vec<(usize, [f64; 4])> {
    let mut out = vec![];
    for (pi, para) in flow.paragraphs.iter().enumerate() {
        let hits = crate::search::find_all(&para.plain_text(), needle);
        if hits.is_empty() {
            continue;
        }
        for (page, line) in frame.lines().filter(|(_, l)| l.para_index == pi) {
            for &(from, len) in &hits {
                let (a, b) = (from.max(line.start_char), (from + len).min(line.end_char));
                if a < b {
                    out.push((page, [line.caret_x(a), line.top, line.caret_x(b), line.bottom]));
                }
            }
        }
    }
    out
}
