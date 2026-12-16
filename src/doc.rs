// SPDX-License-Identifier: GPL-3.0-or-later
//! A note open for editing: its manifest as JSON, so every field this program does not know goes
//! back out unchanged, and its other ZIP entries as raw bytes (docs/xnote-format/02-xnote-bundle.md).
//!
//! Writing follows `DocumentCodec`: STORED entries first, the others, then `manifest.json`
//! (DEFLATE) last. Asset names are kept as they are, so an item reads back exactly as it was
//! written: that is what lets an edit be found again and replayed (see ops.rs and sync/). Image and
//! audio assets that no item uses any more are left out, as xnotes leaves them out.

use crate::note::Note;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

pub const MANIFEST: &str = "manifest.json";

/// The newest format version (the manifest's "version") OneCoat knows. A note of a newer one is
/// shown but never written (md/sync_concept.md §11).
pub const FORMAT_VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub data: Arc<Vec<u8>>,
    pub stored: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    /// Shared, so a save can take it without copying it (INTENTIONS 176): change it through
    /// [Doc::manifest_mut], which copies it only while a save still holds it.
    pub manifest: Arc<Value>,
    pub entries: Vec<Entry>,
}

/// A note as it goes into the file ([Doc::snapshot]), ready to be zipped on any thread.
pub struct Snapshot {
    /// The manifest as edited, shared with the note; [Snapshot::json] turns it into the file's.
    manifest: Arc<Value>,
    /// The entries that go into the file, in their order.
    written: Vec<Entry>,
    /// All the note's entries (also pictures no page uses any more).
    pub all: Vec<Entry>,
}

/// A note's file made from a [Snapshot] ([Snapshot::into_file]).
pub struct Written {
    pub bytes: Vec<u8>,
    /// The manifest's JSON in [Self::bytes].
    pub json: Vec<u8>,
    /// All the note's entries (also pictures no page uses any more).
    pub all: Vec<Entry>,
}

impl Snapshot {
    /// The manifest as it goes into the file (a canvas's flat item list), as JSON.
    pub fn json(&self) -> Vec<u8> {
        // `Display` gives the same compact JSON as `serde_json::to_vec`, but it is compiled inside
        // serde_json, which debug builds optimize; `to_vec` would be compiled with OneCoat's own
        // code, unoptimized, and took twice as long.
        Doc::written(&self.manifest).to_string().into_bytes()
    }

    /// The file's bytes, the manifest's JSON in them, and all the entries. The manifest is let
    /// go of as soon as it is JSON, so the note can be edited from then on without copying it.
    pub fn into_file(self) -> Result<Written, String> {
        let json = self.json();
        let Snapshot { manifest, written, all } = self;
        drop(manifest);
        let bytes = zip_entries(&written, &json)?;
        Ok(Written { bytes, json, all })
    }

    /// The file's bytes.
    pub fn zip(&self) -> Result<Vec<u8>, String> {
        zip_entries(&self.written, &self.json())
    }

    /// The manifest as the file gives it back ([Doc::from_bytes]), from its [Snapshot::json].
    pub fn manifest_of(json: &[u8]) -> Result<Value, String> {
        // `FromStr` is compiled inside serde_json, so it is fast in debug builds too (see `json`).
        let text = std::str::from_utf8(json).map_err(|e| e.to_string())?;
        Doc::as_edited(text.parse::<Value>().map_err(|e| e.to_string())?)
    }
}

/// A note's file: [written] in order, then the manifest's [json].
fn zip_entries(written: &[Entry], json: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    // Level 1, like DocumentCodec: saving is time the user waits through.
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).compression_level(Some(1));
    let io = |e: zip::result::ZipError| format!("cannot write the note: {e}");
    for e in written {
        z.start_file(e.name.as_str(), if e.stored { stored } else { deflated }).map_err(io)?;
        z.write_all(&e.data).map_err(|e| e.to_string())?;
    }
    z.start_file(MANIFEST, deflated).map_err(io)?;
    z.write_all(json).map_err(|e| e.to_string())?;
    Ok(z.finish().map_err(io)?.into_inner())
}

impl Doc {
    pub fn from_bytes(bytes: &[u8]) -> Result<Doc, String> {
        let not_note = |why: &str| format!("not an xnotes document ({why})");
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| not_note("not a ZIP file"))?;
        let mut manifest = None;
        let mut entries = Vec::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| not_note(&e.to_string()))?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().to_string();
            let stored = f.compression() == CompressionMethod::Stored;
            let mut data = Vec::new();
            f.read_to_end(&mut data).map_err(|e| not_note(&e.to_string()))?;
            if name == MANIFEST {
                manifest.get_or_insert(serde_json::from_slice::<Value>(&data).map_err(|_| not_note("manifest.json is not JSON"))?);
            } else {
                entries.push(Entry { name, data: Arc::new(data), stored });
            }
        }
        let manifest = manifest.ok_or_else(|| not_note("no manifest.json"))?;
        Ok(Doc { manifest: Arc::new(Doc::as_edited(manifest)?), entries })
    }

    /// A manifest as read from a file, as it is edited: a canvas as one page holding its items.
    fn as_edited(mut manifest: Value) -> Result<Value, String> {
        let not_note = |why: &str| format!("not an xnotes document ({why})");
        match manifest.get("format").and_then(Value::as_str) {
            Some("xnote") => {}
            // An infinite canvas is edited as one page holding its items (see [Doc::is_canvas]).
            Some("xcanvas") => {
                // "pages" takes the place of "items", so the canvas is written back in its order.
                if let Some(m) = manifest.as_object_mut() {
                    let at = m.keys().position(|k| k == "items").unwrap_or(m.len());
                    let items = m.shift_remove("items").filter(Value::is_array).unwrap_or_else(|| json!([]));
                    m.shift_insert(at.min(m.len()), "pages".into(), json!([{ "items": items }]));
                }
            }
            _ => return Err(not_note("format is neither \"xnote\" nor \"xcanvas\"")),
        }
        // A note always has a page list to edit.
        if !manifest.get("pages").is_some_and(Value::is_array) {
            manifest["pages"] = json!([]);
        }
        Ok(manifest)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        self.snapshot()?.zip()
    }

    /// What goes into the file, taken quickly (the manifest as JSON, the entries shared): the
    /// slow part, [Snapshot::zip], can then run on another thread (INTENTIONS 176).
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        let used: std::collections::HashSet<&str> = self
            .pages()
            .iter()
            .flat_map(|p| p.get("items").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]))
            .filter_map(|it| it.get("asset").and_then(Value::as_str))
            .collect();
        let media = |n: &str| n.starts_with("assets/image-") || n.starts_with("assets/audio-");
        let keep = |e: &&Entry| !media(&e.name) || used.contains(e.name.as_str());
        let written = self.entries.iter().filter(keep).filter(|e| e.stored).chain(self.entries.iter().filter(keep).filter(|e| !e.stored)).cloned().collect();
        Ok(Snapshot { manifest: self.manifest.clone(), written, all: self.entries.clone() })
    }

    /// An `.xcanvas`: one page here (so editing, undo and sync treat it like a note), written back
    /// as the canvas's own flat item list.
    /// Made by a newer xnotes than OneCoat knows (its "version" is above [FORMAT_VERSION]).
    pub fn newer_format(&self) -> bool {
        self.manifest.get("version").and_then(Value::as_u64).is_some_and(|v| v > FORMAT_VERSION)
    }

    pub fn is_canvas(&self) -> bool {
        self.manifest.get("format").and_then(Value::as_str) == Some("xcanvas")
    }

    /// The manifest as it goes into the file.
    fn written(manifest: &Value) -> std::borrow::Cow<'_, Value> {
        if manifest.get("format").and_then(Value::as_str) != Some("xcanvas") {
            return std::borrow::Cow::Borrowed(manifest);
        }
        let mut m = manifest.clone();
        if let Some(o) = m.as_object_mut() {
            let at = o.keys().position(|k| k == "pages").unwrap_or(o.len());
            let items = o.shift_remove("pages").and_then(|p| p.get(0).and_then(|p| p.get("items")).cloned()).unwrap_or_else(|| json!([]));
            o.shift_insert(at.min(o.len()), "items".into(), items);
        }
        std::borrow::Cow::Owned(m)
    }

    /// The note as the window draws it.
    pub fn note(&self) -> Note {
        let assets: HashMap<String, Arc<Vec<u8>>> = self.entries.iter().map(|e| (e.name.clone(), e.data.clone())).collect();
        Note::from_parts(&self.manifest, assets).unwrap_or_else(|_| Note::from_parts(&json!({"format": "xnote"}), HashMap::new()).expect("an empty note"))
    }

    /// The manifest to change; copied first only while a save still holds it.
    pub fn manifest_mut(&mut self) -> &mut Value {
        Arc::make_mut(&mut self.manifest)
    }

    pub fn pages(&self) -> &[Value] {
        self.manifest.get("pages").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn pages_mut(&mut self) -> &mut Vec<Value> {
        if !self.manifest.get("pages").is_some_and(Value::is_array) {
                self.manifest_mut()["pages"] = json!([]);
        }
        self.manifest_mut()["pages"].as_array_mut().expect("pages is a list")
    }

    pub fn page_count(&self) -> usize {
        self.pages().len()
    }

    /// Page [page]'s items, bottom to top (none for a page that does not exist).
    pub fn items(&self, page: usize) -> &[Value] {
        self.pages().get(page).and_then(|p| p.get("items")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn items_mut(&mut self, page: usize) -> Option<&mut Vec<Value>> {
        let p = self.manifest_mut().get_mut("pages")?.as_array_mut()?.get_mut(page)?.as_object_mut()?;
        let items = p.entry("items").or_insert_with(|| json!([]));
        if !items.is_array() {
            *items = json!([]);
        }
        items.as_array_mut()
    }

    pub fn asset(&self, name: &str) -> Option<&Arc<Vec<u8>>> {
        self.entries.iter().find(|e| e.name == name).map(|e| &e.data)
    }

    /// A new image asset name (`assets/image-<random>.<ext>`): unique here and, being random, also
    /// against assets another device adds meanwhile.
    pub fn fresh_asset_name(&self, ext: &str) -> String {
        loop {
            let name = format!("assets/image-{:016x}.{ext}", random());
            if self.asset(&name).is_none() {
                return name;
            }
        }
    }

    /// A name for the picture [data] taken from its bytes, so every device that renames it picks
    /// the same one (a merge on two devices must give one note, INTENTIONS 163).
    pub fn content_asset_name(&self, ext: &str, data: &[u8]) -> String {
        let h = crate::sync::merge::fnv(data);
        (0u64..)
            .map(|n| format!("assets/image-{:016x}.{ext}", h.wrapping_add(n)))
            .find(|name| self.asset(name).is_none_or(|b| b.as_slice() == data))
            .unwrap()
    }

    /// Store [data] under a fresh image asset name; returns the name.
    pub fn add_asset(&mut self, ext: &str, data: Vec<u8>) -> String {
        let name = self.fresh_asset_name(ext);
        self.entries.push(Entry { name: name.clone(), data: Arc::new(data), stored: true });
        name
    }

    /// Put an asset in under its own name (when replaying another session's image).
    /// Put entry [name] in as [data], replacing it, or take it out with None.
    pub fn set_entry(&mut self, name: &str, data: Option<Arc<Vec<u8>>>) {
        match (self.entries.iter().position(|e| e.name == name), data) {
            (Some(i), Some(d)) => self.entries[i].data = d,
            (Some(i), None) => {
                self.entries.remove(i);
            }
            (None, Some(d)) => self.entries.push(Entry { name: name.to_string(), data: d, stored: false }),
            (None, None) => {}
        }
    }

    pub fn put_asset(&mut self, name: &str, data: Arc<Vec<u8>>) {
        if self.asset(name).is_none() {
            self.entries.push(Entry { name: name.to_string(), data, stored: true });
        }
    }
}

/// A random number (not for secrets).
pub fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.finish()
}

// --- items ---

pub fn kind(it: &Value) -> &str {
    it.get("kind").and_then(Value::as_str).unwrap_or("")
}

/// A number as xnotes writes it: whole numbers as integers, others rounded to 1/100 px.
pub fn num(v: f64) -> Value {
    let r = (v * 100.0).round() / 100.0;
    if r.fract() == 0.0 && r.abs() < 1e15 { Value::from(r as i64) } else { Value::from(r) }
}

fn pt(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

fn bounds(pts: impl Iterator<Item = [f64; 2]>) -> Option<[f64; 4]> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for [x, y] in pts {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    x0.is_finite().then_some([x0, y0, x1 - x0, y1 - y0])
}

pub fn rect_of(v: Option<&Value>) -> Option<[f64; 4]> {
    let a = v?.as_array()?;
    if a.len() < 4 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?, a[3].as_f64()?])
}

/// Text box height when it does not set one: its lines at the font size (TextItem's estimate).
pub fn text_height(it: &Value) -> f64 {
    match it.get("height").and_then(Value::as_f64) {
        Some(h) if h > 0.0 => h,
        _ => {
            let size = it.get("point_size").and_then(Value::as_f64).unwrap_or(13.0) * 150.0 / 72.0;
            let lines = it.get("text").and_then(Value::as_str).map_or(1, |t| t.split('\n').count().max(1));
            size * 1.35 * lines as f64
        }
    }
}

/// The item's box `[x, y, w, h]` in content px, from its geometry (not its ink width).
pub fn bbox(it: &Value) -> Option<[f64; 4]> {
    let arr = |k: &str| it.get(k).and_then(Value::as_array);
    match kind(it) {
        "stroke" => bounds(arr("samples")?.iter().filter_map(pt)),
        "tape" => bounds(arr("points")?.iter().filter_map(pt)),
        "image" | "audio" => rect_of(it.get("rect")),
        "shape" | "glyphs" | "fill" => match arr("points") {
            Some(p) if !p.is_empty() => bounds(p.iter().filter_map(pt)),
            _ => bounds([it.get("start").and_then(pt)?, it.get("end").and_then(pt)?].into_iter()),
        },
        "text" => {
            let [x, y] = it.get("pos").and_then(pt)?;
            Some([x, y, it.get("width").and_then(Value::as_f64).unwrap_or(300.0), text_height(it)])
        }
        _ => None,
    }
}

fn shift_pt(v: &mut Value, dx: f64, dy: f64) {
    if let Some(a) = v.as_array_mut() {
        if let (Some(x), Some(y)) = (a.first().and_then(Value::as_f64), a.get(1).and_then(Value::as_f64)) {
            a[0] = num(x + dx);
            a[1] = num(y + dy);
        }
    }
}

fn shift_all(v: Option<&mut Value>, dx: f64, dy: f64) {
    if let Some(a) = v.and_then(Value::as_array_mut) {
        for p in a {
            shift_pt(p, dx, dy);
        }
    }
}

/// [it] moved by (dx, dy) content px.
pub fn translated(it: &Value, dx: f64, dy: f64) -> Value {
    let mut it = it.clone();
    match kind(&it).to_string().as_str() {
        "stroke" => {
            shift_all(it.get_mut("samples"), dx, dy);
            shift_all(it.get_mut("cuts"), dx, dy);
        }
        "text" => {
            if let Some(p) = it.get_mut("pos") {
                shift_pt(p, dx, dy);
            }
        }
        "image" | "audio" => {
            if let Some(r) = it.get_mut("rect") {
                shift_pt(r, dx, dy);
            }
        }
        "tape" => shift_all(it.get_mut("points"), dx, dy),
        "shape" | "glyphs" | "fill" => {
            for k in ["start", "end", "rect"] {
                if let Some(p) = it.get_mut(k) {
                    shift_pt(p, dx, dy);
                }
            }
            shift_all(it.get_mut("points"), dx, dy);
            if let Some(c) = it.get_mut("connector").and_then(Value::as_object_mut) {
                for end in ["from", "to"] {
                    if let Some(at) = c.get_mut(end).and_then(|e| e.get_mut("at")) {
                        shift_pt(at, dx, dy);
                    }
                }
                shift_all(c.get_mut("waypoints"), dx, dy);
                // Elbow coordinates alternate between axes: xnotes rebuilds them from the moved
                // stand-in outline (DocumentCodec.buildConnector).
                c.remove("coords");
                c.remove("axis");
            }
        }
        _ => {}
    }
    it
}

/// An image item showing [asset] in [rect] `[x, y, w, h]`; [src_w] × [src_h] is its pixel size.
pub fn image_item(asset: &str, rect: [f64; 4], src_w: u32, src_h: u32) -> Value {
    json!({ "kind": "image", "asset": asset, "rect": rect.map(num), "src_w": src_w, "src_h": src_h })
}

/// A text box at [pos] wrapping at [width] content px. Sans, as text typed on a desktop.
pub fn text_item(pos: [f64; 2], width: f64, text: &str, point_size: f64, rgba: [u8; 4]) -> Value {
    json!({ "kind": "text", "pos": pos.map(num), "width": num(width), "text": text, "rgba": rgba, "point_size": num(point_size), "font_face": "sans" })
}

/// [it] (an image) with its box set to [rect].
pub fn with_rect(it: &Value, rect: [f64; 4]) -> Value {
    let mut it = it.clone();
    it["rect"] = json!(rect.map(num));
    it
}

/// [it] (a text box) with new text.
pub fn with_text(it: &Value, text: &str) -> Value {
    let mut it = it.clone();
    it["text"] = Value::from(text);
    it
}
