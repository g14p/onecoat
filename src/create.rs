// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! New notes and folders: a blank note, a note made from a PDF (a page per PDF page, as the xnotes
//! app imports one, platform/Pdf.kt), and free names for them. Nothing existing is ever replaced.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

/// Content px per inch of new notes (PageSize.DEFAULT_DPI).
pub const DPI: f64 = 150.0;
const A4: (f64, f64) = (210.0 / 25.4 * DPI, 297.0 / 25.4 * DPI);

fn manifest(created: &str, has_pdf: bool, pages: Vec<Value>) -> Value {
    json!({"format": "xnote", "version": 1, "created": created, "dpi": DPI, "has_pdf": has_pdf, "bookmarks": [], "pages": pages})
}

fn zip(manifest: &Value, pdf: Option<&[u8]>) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    if let Some(pdf) = pdf {
        // Stored, like the app: a PDF is compressed already, and it can be read straight from the file.
        z.start_file("assets/source.pdf", SimpleFileOptions::default().compression_method(CompressionMethod::Stored)).expect("in memory");
        z.write_all(pdf).expect("in memory");
    }
    z.start_file("manifest.json", SimpleFileOptions::default().compression_method(CompressionMethod::Deflated)).expect("in memory");
    z.write_all(manifest.to_string().as_bytes()).expect("in memory");
    z.finish().expect("in memory").into_inner()
}

/// An empty infinite canvas (docs/xnote-format/05-xcanvas.md) on plain white paper: no pattern,
/// and white also where the phone's theme paper is dark (INTENTIONS 92).
pub fn blank_canvas(created: &str) -> Vec<u8> {
    let m = json!({"format": "xcanvas", "version": 1, "created": created, "dpi": DPI,
        "background": {"pattern": "none", "pattern_color": [150, 150, 150, 128], "spacing": 64.0, "paper_color": [255, 255, 255, 255]}, "items": []});
    zip(&m, None)
}

/// What "+ Add note" makes: a note with one empty landscape A4 page (297 × 210 mm). Pages added
/// to it, here or in the xnotes app (`new_page_size`), are landscape A4 too. [created] is an
/// ISO 8601 time.
pub fn blank_note(created: &str) -> Vec<u8> {
    a4_note(created, true)
}

/// A note with one empty upright A4 page (210 × 297 mm).
pub fn blank_portrait_note(created: &str) -> Vec<u8> {
    a4_note(created, false)
}

fn a4_note(created: &str, landscape: bool) -> Vec<u8> {
    let (w, h) = if landscape { (A4.1, A4.0) } else { A4 };
    let mut m = manifest(created, false, vec![json!({"width": w, "height": h, "pdf_page": null, "items": []})]);
    m["new_page_size"] = json!({"size": "a4", "orientation": if landscape { "landscape" } else { "portrait" }, "custom_width_mm": 210.0, "custom_height_mm": 297.0});
    zip(&m, None)
}

/// A note showing [pdf]: a page per PDF page, its size the PDF page's at [DPI].
pub fn pdf_note(pdf: Vec<u8>, created: &str) -> Result<Vec<u8>, String> {
    let doc = crate::pdf::PdfDoc::open(pdf.clone())?;
    let mut pages: Vec<Value> = Vec::new();
    for i in 0..doc.page_count() {
        let page = match doc.page_size(i).filter(|(w, h)| *w >= 1.0 && *h >= 1.0) {
            Some((w, h)) => json!({"width": w / 72.0 * DPI, "height": h / 72.0 * DPI, "pdf_page": i, "items": []}),
            // A page that does not load takes the size of the one before and shows nothing.
            None => {
                let (w, h) = pages.last().map_or(A4, |p| (p["width"].as_f64().unwrap_or(A4.0), p["height"].as_f64().unwrap_or(A4.1)));
                json!({"width": w, "height": h, "pdf_page": null, "items": []})
            }
        };
        pages.push(page);
    }
    if pages.is_empty() {
        return Err("the PDF has no pages".into());
    }
    Ok(zip(&manifest(created, true, pages), Some(&pdf)))
}

/// [title] made fit to be a file name: no slashes or control characters, not hidden.
fn clean(title: &str, fallback: &str) -> String {
    let t: String = title.chars().map(|c| if c == '/' || c == '\\' || c.is_control() { '-' } else { c }).collect();
    let t = t.trim().trim_start_matches('.').trim();
    if t.is_empty() { fallback.to_string() } else { t.to_string() }
}

/// The first of `base + ext`, `base 2 + ext`, ... not in [dir].
pub fn free_name(dir: &Path, base: &str, ext: &str) -> String {
    (1..)
        .map(|n| if n == 1 { format!("{base}{ext}") } else { format!("{base} {n}{ext}") })
        .find(|name| !dir.join(name).exists())
        .expect("some name is free")
}

/// Write [bytes] as a new note called [title] in [dir], under a free name. The file appears whole
/// or not at all (written beside it first), and an existing note is never replaced.
pub fn write_note(dir: &Path, title: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    write_file(dir, title, ".xnote", bytes)
}

/// Like [write_note], for an infinite canvas (`.xcanvas`).
pub fn write_canvas(dir: &Path, title: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    write_file(dir, title, ".xcanvas", bytes)
}

/// The first of [base], `base 2`, ... that no note or canvas in [dir] has as its title.
pub(crate) fn free_title(dir: &Path, base: &str) -> String {
    (1..)
        .map(|n| if n == 1 { base.to_string() } else { format!("{base} {n}") })
        .find(|t| crate::library::NOTE_EXTS.iter().all(|e| !dir.join(format!("{t}.{e}")).exists()))
        .expect("some name is free")
}

fn write_file(dir: &Path, title: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let title = clean(title, "Untitled");
    let title = crate::library::title_of(&title);
    let tmp = dir.join(format!(".{}.~onecoat-new", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| format!("cannot write in {}: {e}", dir.display()))?;
    let result = loop {
        let target = dir.join(format!("{}{ext}", free_title(dir, &title)));
        // A hard link fails when the name was taken meanwhile, where a rename would replace it.
        match std::fs::hard_link(&tmp, &target) {
            Ok(()) => break Ok(target),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            // A file system without hard links: a rename to a name just checked to be free.
            Err(_) => break std::fs::rename(&tmp, &target).map(|_| target).map_err(|e| format!("cannot create the note: {e}")),
        }
    };
    let _ = std::fs::remove_file(&tmp);
    result
}

/// The colours OneNote gives new sections, in its order (as one of its notebooks shows them):
/// each new folder takes the next one, then they start again (INTENTIONS 83).
pub const SECTION_COLORS: [([u8; 4], &str, &str); 12] = [
    ([0x4c, 0xae, 0x50, 255], "Green", "Grün"),
    ([0xf9, 0xc0, 0x00, 255], "Yellow", "Gelb"),
    ([0x26, 0xc0, 0xa8, 255], "Teal", "Blaugrün"),
    ([0x7b, 0x3f, 0xa8, 255], "Purple", "Lila"),
    ([0xf7, 0x6b, 0x15, 255], "Orange", "Orange"),
    ([0x33, 0xc7, 0xc7, 255], "Cyan", "Cyan"),
    ([0x1e, 0xa0, 0xe0, 255], "Light blue", "Hellblau"),
    ([0x5c, 0x2d, 0x91, 255], "Dark purple", "Dunkellila"),
    ([0xa6, 0xa6, 0xa6, 255], "Silver", "Silber"),
    ([0xe0, 0x1b, 0x24, 255], "Red", "Rot"),
    ([0x1f, 0x5f, 0xb0, 255], "Blue", "Blau"),
    ([0xb4, 0x00, 0x9e, 255], "Magenta", "Magenta"),
];

/// The colour for a new folder in [root]: the next of [SECTION_COLORS] after as many as there
/// are folders already (hidden ones not counted).
pub fn next_section_color(root: &Path) -> [u8; 4] {
    let n = std::fs::read_dir(root)
        .map(|d| d.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !e.file_name().to_string_lossy().starts_with('.')).count())
        .unwrap_or(0);
    SECTION_COLORS[n % SECTION_COLORS.len()].0
}

/// A new empty folder called [name] (or [name] 2, ...) in [parent].
pub fn new_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let name = clean(name, "New folder");
    loop {
        let target = parent.join(free_name(parent, &name, ""));
        match std::fs::create_dir(&target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("cannot create the folder: {e}")),
        }
    }
}
