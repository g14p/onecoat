// SPDX-License-Identifier: GPL-3.0-or-later
// Portions ported from the xnotes app (shardulvs/xnotes-android, MIT License,
// Copyright (c) 2026 Shardul Vikram Singh); see THIRD-PARTY-NOTICES.txt.
//! The window: folders and pages on the left, the open note on the right, editable, and kept in
//! step with its file whenever the folder changes on disk (through src/sync, and only through it).

use crate::browse::{self, Entry};
use crate::draw::{Brush, Kind};
use crate::icons::Icon;
use crate::editor::{Gesture, Selection, Tool, Typing};
use crate::ink;
use crate::inkwork::Pages;
use crate::settings::{Action, Settings};
use crate::sync::{Choice, FileStore, History, Mode as SyncMode, Outcome, SaveDone, Session};
use crate::recent::Recent;
use crate::view::View;
use crate::library::{scan, Folder};
use crate::note::{Item, Note, Pattern, Rgba};
use crate::watch::{Mode, Watch};
use eframe::egui::{self, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod customize;
mod settingsui;
mod metricsui;
mod helpui;
mod shareui;
mod twinsui;
mod panekeys;
mod splitui;
mod deskui;
use metricsui::MetricsChart;

/// Screen points per content px at 100 %: xnotes content is 150 dpi, a screen point 96 dpi.
const BASE: f32 = 96.0 / 150.0;
/// The zoom a new canvas opens at: its title and lines a quarter larger than a page's at 100 %.
const NEW_CANVAS_ZOOM: f32 = 1.25;
/// Memory kept for rendered PDF pages, of every note (see pagepool.rs).
const PDF_MEMORY: usize = 1 << 30;
/// Notes kept as they were shown, for going back to them at once.
const KEPT_NOTES: usize = 8;
/// How long a click waits for its note before the window goes on and shows it when it is read.
const OPEN_WAIT: Duration = Duration::from_millis(40);
/// How long the mouse rests on a note (or folder) before the note is opened ahead of the click.
const POINT_DWELL: Duration = Duration::from_millis(120);
/// Pages preloaded of each note in the folder shown, and of every other note in the root opened.
const PRELOAD_FOLDER_PAGES: usize = 4;
const PRELOAD_OTHER_PAGES: usize = 1;
const PAGE_GAP: f32 = 28.0;
const ACCENT: Color32 = Color32::from_rgb(0x77, 0x19, 0xaa);

pub struct Options {
    pub root: PathBuf,
    pub open: Option<PathBuf>,
    pub mode: Mode,
    pub poll: Duration,
    pub screenshot: Option<PathBuf>,
    pub screenshot_delay: Duration,
    /// Start with the built-in folder browser open.
    pub browse: bool,
    /// False when [root] is only where browsing starts: nothing is scanned, watched or
    /// remembered until a folder is chosen.
    pub chosen: bool,
}

/// A translucent stroke's coverage: the pixel size it was built at, its texture and where it goes.
type CovTex = (f32, egui::TextureHandle, Rect);

/// A note as shown and edited: its session (which loads and saves it), what is drawn of it, its
/// ink shaped once per page, its pictures uploaded once.
struct Shown {
    path: PathBuf,
    /// A canvas's page origin when last drawn: when it moves (the page grew left or up), the view
    /// moves with it.
    canvas_origin: [f64; 2],
    session: Session,
    note: Note,
    /// Per page, per item: the ink's centreline and widths (None for non-ink items).
    ink: Pages<Option<ink::Ribbon>>,
    /// Per page, per item: drawn translucent (its coverage image) rather than as a mesh.
    translucent: Pages<bool>,
    /// Per page, per item: a pen stroke drawn as pencil (pencil.rs).
    pencil: Pages<bool>,
    /// The pixel size shapes were last asked for, and the first build generation of this note
    /// (shapes from older generations belong to a note shown before).
    ink_px: f32,
    first_gen: u64,
    /// Per page: shapes built before this generation are of the page as it was before an edit.
    page_gen: Vec<u64>,
    /// Per page, per item: the ink's bounding box `[x0, y0, x1, y1]` in content px, so strokes
    /// outside the visible area are skipped while drawing.
    ink_bounds: Vec<Vec<[f32; 4]>>,
    /// Per page, per item: the anti-aliased mesh and the pixel size it was built for.
    aa: Vec<Vec<Option<(f32, ink::AaMesh)>>>,
    textures: HashMap<String, Option<egui::TextureHandle>>,
    /// Names this note's PDF renders (`pdfwork::note_key`; changes when the file or its pages do).
    /// The renders themselves are in [App::pdf_pool].
    pdf_key: u64,
    /// Painted page templates by page: what they were painted from (see `template_id`) and the
    /// texture; and what was last asked for.
    tpl_tex: HashMap<usize, (u64, egui::TextureHandle)>,
    tpl_asked: HashMap<usize, u64>,
    /// Translucent strokes' coverage textures, by (page, item): the pixel size they were built for,
    /// the texture and the content area it covers.
    cov: HashMap<(usize, usize), Option<CovTex>>,
    /// Pencil strokes' images by (page, item), kept to composite where they overlap.
    pencil_img: HashMap<(usize, usize), Arc<crate::layering::PencilImage>>,
    /// Per page: its clusters of overlapping pencil strokes, each drawn as one image.
    layers: HashMap<usize, Vec<Cluster>>,
    /// Pages whose pencil images changed since their clusters were made, and when.
    layers_dirty: HashMap<usize, Instant>,
    /// The text of the PDF's pages, for searching: read on a thread the first time it is needed.
    pdf_text: Option<Arc<Vec<crate::search::PageText>>>,
    pdf_text_rx: Option<Receiver<Vec<crate::search::PageText>>>,
    /// The PDF's links, page by page (INTENTIONS 127), read on a thread when the note is shown.
    pdf_links: Option<Arc<Vec<Vec<crate::pdf::PdfLink>>>>,
    pdf_links_rx: Option<Receiver<Vec<Vec<crate::pdf::PdfLink>>>>,
    /// The note's flow (its rich text) laid out on its pages, and what it was laid out from.
    flow: Option<Arc<crate::flowlayout::FlowFrame>>,
    flow_text: Option<Arc<crate::flow::TextFlow>>,
    flow_key: Option<crate::flowview::FlowKey>,
    /// A save running on its own thread (INTENTIONS 176): its result, when done.
    saving: Option<Receiver<SaveDone>>,
}

/// Overlapping pencil strokes drawn as one image (layering.rs).
/// The device that last wrote a note and when (ms since the epoch), from the lineage.
type Writer = crate::tribe::Writer;

struct Cluster {
    /// Its strokes in drawing order: item, and the image it was made from (its address).
    members: Vec<(usize, usize)>,
    tex: egui::TextureHandle,
    /// In content px.
    area: Rect,
}

/// A page's ink: ribbons, which are translucent, and their bounds.
type PageInk = (Vec<Option<ink::Ribbon>>, Vec<bool>, Vec<[f32; 4]>, Vec<bool>);

/// A note read and its ink shaped on the opener's thread, so showing it takes no time.
struct Prepared(crate::note::Note, Vec<PageInk>);

/// What [Shown::prepared] takes, made on the opener's thread.
fn prepare_note(s: &Session) -> Box<dyn std::any::Any + Send> {
    let note = s.doc().note();
    let built = note.pages.iter().map(page_ink).collect();
    Box::new(Prepared(note, built))
}

fn page_ink(p: &crate::note::Page) -> PageInk {
    let ribbons: Vec<Option<ink::Ribbon>> = p.items.iter().map(|it| if let Item::Stroke(s) = it { Some(ink::ribbon(s)) } else { None }).collect();
    let translucent = p.items.iter().map(|it| matches!(it, Item::Stroke(s) if s.highlighter_alpha.unwrap_or(1.0) * s.rgba[3] as f64 / 255.0 < 0.999)).collect();
    let bounds = ribbons
        .iter()
        .map(|r| match r {
            Some(r) => r.centre.iter().zip(&r.half).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, (c, h)| [b[0].min(c[0] - h), b[1].min(c[1] - h), b[2].max(c[0] + h), b[3].max(c[1] + h)]),
            None => [0.0; 4],
        })
        .collect();
    let pencil = p.items.iter().map(|it| matches!(it, Item::Stroke(s) if crate::pencil::is_pencil(s))).collect();
    (ribbons, translucent, bounds, pencil)
}

impl Shown {
    /// With [ready], the note and its ink made on the opener's thread ([prepare_note]).
    fn prepared(path: &Path, session: Session, gen: u64, ready: Option<Box<dyn std::any::Any + Send>>) -> Shown {
        let ready = ready.and_then(|b| b.downcast::<Prepared>().ok());
        let note = match &ready {
            Some(r) => r.0.clone(),
            None => session.doc().note(),
        };
        let pdf_key = crate::pdfwork::note_key(path, &note);
        let mut s = Shown {
            canvas_origin: note.pages.first().map_or([0.0; 2], |p| p.origin),
            path: path.to_path_buf(),
            session,
            note,
            ink: Arc::new(vec![]),
            translucent: Arc::new(vec![]),
            pencil: Arc::new(vec![]),
            ink_px: 0.0,
            first_gen: gen,
            page_gen: vec![],
            ink_bounds: vec![],
            aa: vec![],
            textures: HashMap::new(),
            pdf_key,
            tpl_tex: HashMap::new(),
            tpl_asked: HashMap::new(),
            cov: HashMap::new(),
            pencil_img: HashMap::new(),
            layers: HashMap::new(),
            layers_dirty: HashMap::new(),
            pdf_text: None,
            pdf_text_rx: None,
            pdf_links: None,
            pdf_links_rx: None,
            flow: None,
            saving: None,
            flow_text: None,
            flow_key: None,
        };
        s.reshape_with(None, gen, ready.map(|r| r.1));
        s
    }

    /// Take the session's note again after a change: [pages] are the pages that changed (None: any
    /// may have). Their ink is shaped again and their old shapes are dropped.
    fn reshape(&mut self, pages: Option<&[usize]>, gen: u64) {
        self.reshape_with(pages, gen, None);
    }

    fn reshape_with(&mut self, pages: Option<&[usize]>, gen: u64, built: Option<Vec<PageInk>>) {
        let note = if built.is_some() { self.note.clone() } else { self.session.doc().note() };
        let all = pages.is_none() || note.pages.len() != self.note.pages.len();
        if all {
            self.textures.clear(); // a reloaded file may reuse a picture's name for another picture
            let built: Vec<PageInk> = built.unwrap_or_else(|| note.pages.iter().map(page_ink).collect());
            self.ink = Arc::new(built.iter().map(|b| Arc::new(b.0.clone())).collect());
            self.translucent = Arc::new(built.iter().map(|b| Arc::new(b.1.clone())).collect());
            self.pencil = Arc::new(built.iter().map(|b| Arc::new(b.3.clone())).collect());
            self.ink_bounds = built.into_iter().map(|b| b.2).collect();
            self.aa = self.ink.iter().map(|p| p.iter().map(|_| None).collect()).collect();
            self.page_gen = vec![gen; note.pages.len()];
            self.cov.clear();
            self.pencil_img.clear();
            self.layers.clear();
            self.layers_dirty.clear();
            // Pages added or removed give the renders new names (the key covers the page order).
            let key = crate::pdfwork::note_key(&self.path, &note);
            if key != self.pdf_key {
                self.pdf_key = key;
                self.pdf_text = None;
                self.pdf_text_rx = None;
                self.pdf_links = None;
                self.pdf_links_rx = None;
            }
        } else {
            let mut ink = (*self.ink).clone();
            let mut tr = (*self.translucent).clone();
            let mut pen = (*self.pencil).clone();
            for &p in pages.unwrap_or(&[]) {
                let Some(page) = note.pages.get(p) else { continue };
                let (r, t, b, pc) = page_ink(page);
                // Items that did not change keep their finished ink, also when items before them
                // were deleted or added and they only moved up or down the list: deleting one
                // pencil stroke draws no other stroke again (layering::carried).
                let old_items = self.note.pages.get(p).map(|q| q.items.as_slice()).unwrap_or(&[]);
                let from = crate::layering::carried(old_items, &page.items);
                let mut to_new: HashMap<usize, usize> = HashMap::new();
                for (i, o) in from.iter().enumerate() {
                    if let Some(o) = o {
                        to_new.insert(*o, i);
                    }
                }
                let mut old_aa = std::mem::take(&mut self.aa[p]);
                self.aa[p] = (0..r.len()).map(|i| from.get(i).copied().flatten().and_then(|o| old_aa.get_mut(o).and_then(Option::take))).collect();
                let cov: Vec<_> = self.cov.iter().filter(|((cp, _), _)| *cp == p).map(|(k, _)| *k).collect();
                let mut moved_cov = vec![];
                for k in cov {
                    if let Some(v) = self.cov.remove(&k) {
                        if let Some(&i) = to_new.get(&k.1) {
                            moved_cov.push(((p, i), v));
                        }
                    }
                }
                self.cov.extend(moved_cov);
                let imgs: Vec<_> = self.pencil_img.keys().filter(|(cp, _)| *cp == p).copied().collect();
                let mut moved_img = vec![];
                for k in imgs {
                    if let Some(v) = self.pencil_img.remove(&k) {
                        if let Some(&i) = to_new.get(&k.1) {
                            moved_img.push(((p, i), v));
                        }
                    }
                }
                self.pencil_img.extend(moved_img);
                self.layers.remove(&p);
                self.layers_dirty.insert(p, Instant::now());
                ink[p] = Arc::new(r);
                tr[p] = Arc::new(t);
                pen[p] = Arc::new(pc);
                self.ink_bounds[p] = b;
                self.page_gen[p] = gen;
            }
            self.ink = Arc::new(ink);
            self.translucent = Arc::new(tr);
            self.pencil = Arc::new(pen);
        }
        self.note = note;
        self.ink_px = 0.0; // ask the worker again
        self.relayout_flow();
    }

    /// Show [flow], laid out as [frame].
    fn set_flow_laid_out(&mut self, flow: &crate::flow::TextFlow, frame: crate::flowlayout::FlowFrame) {
        self.flow = Some(Arc::new(frame));
        self.flow_text = Some(Arc::new(flow.clone()));
        self.flow_key = crate::flowview::flow_key(&self.note);
    }

    /// Lay the flow out again when its text or the pages changed.
    fn relayout_flow(&mut self) {
        let key = crate::flowview::flow_key(&self.note);
        if key == self.flow_key {
            return;
        }
        self.flow_key = key;
        let fonts = crate::flowview::shared_fonts();
        let text = crate::flowview::note_flow(&self.note);
        self.flow = text.as_ref().map(|f| Arc::new(crate::flowview::layout_note(f, &self.note, fonts)));
        self.flow_text = text.map(Arc::new);
    }
}

pub struct App {
    root: PathBuf,
    lib: Folder,
    folder: PathBuf,
    open: Option<Shown>,
    selected: Option<PathBuf>,
    /// The notes picked in the notes list (one or several), see notepick.rs.
    picks: crate::notepick::Picks,
    /// The notes list's own order and subnotes, `.onecoat/note-display-order.json` (INTENTIONS 66).
    display: crate::noteorder::DisplayOrder,
    /// [display] as last loaded or saved: what another device's changes are told apart from.
    display_base: crate::noteorder::DisplayOrder,
    /// The notes-list row being dragged (an index into all rows, folded ones too).
    note_drag: Option<usize>,
    /// The folder list has the keyboard (INTENTIONS 85).
    folder_focus: bool,
    /// Shortcuts of several presses under way (Ctrl+W H, Ctrl+B A, C I W), [crate::keyseq].
    key_seq: crate::keyseq::Sequencer,
    /// A new shortcut being pressed in the settings.
    recorder: crate::keyseq::Recorder,
    /// What those asked of the notes list, done in [App::list_keys].
    list_cmds: Vec<crate::panes::ListCmd>,
    /// The folder being dragged in the folder list.
    folder_drag: Option<PathBuf>,
    /// The notes list was clicked last: arrow keys, Ctrl+C/X/V and Delete are its.
    list_focus: bool,
    /// Where the notes list is on screen.
    list_rect: Rect,
    /// Notes copied (false) or cut (true) from the list, with the clipboard text that names them.
    note_clip: Option<(String, bool)>,
    /// Where the title above the note's content is on screen.
    title_rect: Option<Rect>,
    /// Scroll position, zoom and their motion.
    view: View,
    /// Where the page view was last drawn, for zooming about its centre from the buttons.
    canvas_rect: Rect,
    /// A new upright note waiting to be zoomed to its width once shown (INTENTIONS 120).
    fit_new: Option<PathBuf>,
    /// A desk was loaded: this note is fitted to the width (Ctrl+Shift+Plus) once shown (INTENTIONS 160).
    fit_desk: Option<PathBuf>,
    /// Where the first page's white paper was drawn this frame.
    paper_top: f32,
    /// The white papers drawn this frame, as screen rects (for the markers between pages).
    papers: Vec<Rect>,
    /// The dialog for a new page marker: its name and page (1-based) (INTENTIONS 128).
    new_marker: Option<(String, usize)>,
    /// The list of the page markers that did not fit is open.
    marker_list: bool,
    /// A note just opened: shown at its "Most Recent View" page once laid out (INTENTIONS 128).
    resume_at: Option<PathBuf>,
    changed: Arc<AtomicBool>,
    /// None until a folder is open.
    watch: Option<Watch>,
    status: String,
    refreshed: String,
    /// Who of the tribe last wrote the open note, as the lineage says (INTENTIONS 178): for the
    /// file version (hash) it was read for, and when it was read (refreshed every few seconds, as
    /// other devices' lineage files may arrive after the note).
    writer: Option<(u64, Instant, Option<Writer>)>,
    /// The alias being typed in the avatar's menu: (device id, text).
    alias_edit: Option<(String, String)>,
    retry_at: Option<Instant>,
    screenshot: Option<(PathBuf, u32)>,
    screenshot_at: Instant,
    mode: Mode,
    poll: Duration,
    recent: Recent,
    /// The system file dialog while it is open on its own thread: what it picked, how long it was
    /// open, and whether a note (rather than a folder) was asked for.
    dialog: Option<(Receiver<Picked>, bool)>,
    /// The built-in folder browser, while it is open.
    browser: Option<Browser>,
    /// Renders PDF pages off the UI thread, and preloads the first pages of other notes.
    pdf: crate::pdfwork::PdfWorker,
    /// Rendered PDF pages of every note, kept within a memory budget (see pagepool.rs).
    pdf_pool: crate::pagepool::Pool<egui::TextureHandle>,
    /// PDF pages asked for and not back yet: (note key, note page, pixel width).
    pdf_inflight: std::collections::HashSet<(u64, usize, usize)>,
    /// The scale (pixels per PDF unit) the pages on screen were last drawn at, while not zooming:
    /// the pages around the one in view are rendered ahead at it ([App::render_ahead]).
    ahead_px: Option<f32>,
    /// Debug mode's "Show detected drawings": the drawings of the shown note, for its path, its
    /// version and the clearance (md/stroke-text-overlap.md).
    drawings_seen: Option<((PathBuf, u64, u32), Vec<crate::inkfollow::Drawing>)>,
    /// The debug view of what ink belongs to: the mark drawings with the character each follows.
    parents_seen: Option<((PathBuf, u64), Vec<crate::inkfollow::Parented>)>,
    /// What the stroke-text overlap handler remembers between edits of the open note (never
    /// saved; INTENTIONS 174).
    ink_memory: Option<(PathBuf, crate::inkfollow::Memory)>,
    /// What the pages ahead were last asked for: (note's PDF key, page in view, scale).
    ahead_for: Option<(u64, usize, u32)>,
    /// Pages on screen asked for a quick low-res render, not done yet: (key, note page).
    pdf_low_asked: std::collections::HashSet<(u64, usize)>,
    /// The PDF pages drawn this frame: asks for other pages are dropped (INTENTIONS 80).
    pdf_on_screen: std::collections::HashSet<(u64, usize)>,
    /// Notes shown before, kept as they were (newest last), so going back to one is instant.
    kept: Vec<Shown>,
    /// What was last preloaded: the root opened (first pages of every note) and the folder shown
    /// (the first pages of its notes).
    preloaded_root: PathBuf,
    preloaded_folder: PathBuf,
    /// When the shown note was clicked, until its first PDF page is drawn (debug output).
    opened_at: Option<Instant>,
    templates: crate::templatework::TemplateWorker,
    /// Builds stroke shapes off the UI thread.
    ink_worker: crate::inkwork::InkWorker,
    /// The pencil stroke being drawn, built live as graphite on its own thread.
    wet_worker: crate::inkwork::WetWorker,
    wet: Wet,
    ink_gen: u64,
    /// Shapes the ink worker finished, not yet turned into textures (pencil for the graphics card
    /// is drawn a few at a time, so a frame never waits long).
    ink_pending: std::collections::VecDeque<crate::inkwork::Done>,
    /// Strokes drawn on the graphics card ("Use GPU for strokes").
    gpu: crate::gpupencil::GpuStrokes,
    /// The toolbar pencil's stroke, drawn by the pencil (penicon): for which lead and scale, the
    /// picture and where it lies on the icon's grid.
    pencil_icon: Option<(([u8; 3], u32), egui::TextureHandle, Rect)>,
    /// The flow being typed into with the Text tool, the note it belongs to, the session's
    /// version after its last change (typing on joins that undo step), and a drag selecting.
    flow_typing: Option<crate::flowtype::FlowTyping>,
    /// Vim keys while typing (INTENTIONS 64): the flow's mode and register, and a text box's
    /// (with its own undo: vim's `u` takes back a whole command or a whole insert).
    flow_vim: crate::vimkeys::Vim<crate::flowtype::FlowClip>,
    box_vim: crate::vimkeys::Vim<String>,
    box_undo: BoxUndo,
    flow_note: PathBuf,
    flow_version: Option<u64>,
    flow_drag: bool,
    /// A drag that moves the selected flow text (INTENTIONS 49), and where it would land now.
    flow_moving: bool,
    flow_drop: Option<(usize, crate::flowlayout::Rect)>,
    /// Shift was held for the click being handled (it extends the flow's selection).
    click_shift: bool,
    /// Ctrl (or Cmd) held at the last click on the page.
    click_ctrl: bool,
    /// The phone's font files registered with egui for the flow text.
    flow_faces: crate::flowdraw::FlowFaces,

    /// Touchpad pinches, where the window system reports them (see pinch.rs).
    pinch: Option<(std::sync::mpsc::Receiver<crate::pinch::PinchEvent>, crate::pinch::Pinch)>,
    // --- editing ---
    tool: Tool,
    /// The ribbon tab shown under the tab row.
    ribbon: Ribbon,
    /// Toolbar icons drawn for the screen, by icon and pixel size.
    /// Drawn icons by icon, size in pixels, line colour and drawing colour.
    icon_tex: HashMap<(Icon, u32, [u8; 3], [u8; 3]), egui::TextureHandle>,
    /// Each icon's drawing: its file in the icon folder, else OneCoat's own (INTENTIONS 89).
    icon_svgs: HashMap<Icon, String>,
    /// C was pressed: the colour menu opens with the next frame.
    open_colors: bool,
    /// The colour menu's popup and its tool, as last drawn (its keys work while it is open).
    colors_popup: Option<(egui::Id, Kind)>,
    /// A colour and a width typed in the open colour menu (the highlighter's waits for both).
    color_typed: (bool, bool),
    /// Notes marked with s for the split view (INTENTIONS 118).
    split_marks: crate::splitmarks::SplitMarks,
    /// A PDF export under way: its news (INTENTIONS 96).
    exporting: Option<std::sync::mpsc::Receiver<ExportNews>>,
    /// The colour and width each drawing tool draws with next: pen, pencil, highlighter.
    brushes: [Brush; 3],
    sel: Option<Selection>,
    /// Items copied or cut (INTENTIONS 141), for either note side by side, with what went onto
    /// the system clipboard for them: a paste of that pastes these.
    clip: Option<(crate::clip::Clip, ClipMark)>,
    /// Ctrl held while a selection is dragged: it is copied rather than moved.
    drag_copy: bool,
    /// Shift+E held: the eraser, until its key is let go (owner).
    held_tool: crate::editor::HeldTool,
    gesture: Option<Gesture>,
    typing: Option<Typing>,
    /// The text box was just opened: give it the keyboard.
    typing_focus: bool,
    /// When to write the unsaved edits (shortly after the last one).
    save_at: Option<Instant>,
    /// The conflict the pointer is over in the conflict panel.
    hot_conflict: Option<usize>,
    /// Settings (Ctrl+,), the settings window while it is open, and the action waiting for its
    /// new shortcut there.
    settings: Settings,
    /// The customize mode ("Neu hier") while open.
    customize: Option<customize::Customize>,
    /// The log of shortcuts used (reminders).
    usage: crate::usage::Usage,
    /// How often each OneCoat event was used, while the usage metrics are on.
    metrics: crate::metrics::Metrics,
    /// The usage metrics chart window is open (debug mode).
    metrics_chart: Option<MetricsChart>,
    /// The help's question window (F1).
    ask: Option<helpui::Ask>,
    /// The Share window, while open.
    share: Option<shareui::ShareWindow>,
    /// Opens notes on a thread, for a click and before it (INTENTIONS 82).
    opener: crate::opener::Opener,
    /// The note clicked, while it is being opened.
    opening: Option<PathBuf>,
    /// The note the mouse rests on in the lists, and since when.
    hover_note: Option<(PathBuf, Instant)>,
    /// Two files that may be one note, asked about (INTENTIONS 81).
    twin_ask: Option<twinsui::TwinAsk>,
    /// Pairs the user keeps apart ("keep both"), kept on this machine.
    twins_kept: crate::sync::twins::Kept,
    /// Pairs not asked about again until OneCoat starts anew.
    twins_later: twinsui::Later,
    /// The help showing the way to an answer, click by click.
    walk: Option<helpui::Walk>,
    /// A walk just ended: its pointer leaves in the next pass.
    walk_over: bool,
    /// The flow's caret as last seen, and since when: it shows steadily after a change, then blinks.
    caret_seen: (String, Instant),
    reminder_shown: Option<Action>,
    reminder_checked: Option<Instant>,
    /// The last key, click, pointer move, scroll or touch: due reminders wait 5 s after it.
    last_input: Instant,
    settings_dialog: Option<Receiver<(Option<PathBuf>, Duration)>>,
    /// A message the user should see whatever the debug setting: what came of something they
    /// asked for (a file written, and where).
    notice: Option<Notice>,
    settings_open: bool,
    /// What the settings window's search field holds, and whether it takes the keyboard next.
    settings_query: String,
    /// The settings window shows its About tab (INTENTIONS 103).
    settings_about: bool,
    /// Two notes side by side (INTENTIONS 111): which has the keys, and the other one parked.
    split: Option<(crate::split::Split, Box<splitui::Parked>)>,
    /// The parked note is being drawn: it only shows, the keys and the edits are the other's.
    passive: bool,
    /// The parked note was clicked: it gets the keys.
    want_swap: bool,
    /// The note shown before the one shown now: `v` on the shown note opens it beside.
    last_note: Option<PathBuf>,
    /// The first g of gg.
    gg: crate::settings::PressedTwice,
    /// Digits typed before a vim page key, and the count of the action being run.
    count: crate::settings::Count,
    run_count: Option<u32>,
    settings_focus: bool,
    /// The Ctrl+P palette over every setting, while open.
    palette: Option<settingsui::Palette>,
    /// The help window (F1).
    help_open: bool,
    /// Tab presses kept from egui's focus moving, for the flow (INTENTIONS 53).
    tabs: Vec<egui::Event>,
    alt_tap: crate::focuskeys::AltTap,
    /// The pointer samples of the stroke being drawn (INTENTIONS 54).
    ink_capture: crate::inkcapture::Capture,
    /// While drawing: where the pointer was and when (ms since pen-down), for the speed pen.
    draw_clock: Vec<(f64, [f64; 2])>,
    draw_start: Option<Instant>,
    /// Drawing after a tap on a touchpad (INTENTIONS 102), and the clock it runs on.
    tap_draw: crate::tapdraw::TapDraw,
    tap_clock: Instant,
    /// Pointer moves since the button went down, before egui calls it a drag: the start of a
    /// fast stroke.
    press_moves: Vec<Pos2>,
    /// The File menu's button, which a tap on Alt focuses.
    file_menu_id: Option<egui::Id>,
    help_page: usize,
    rebinding: Option<Action>,
    /// Manual saving: what to do once the user said what happens to the unsaved edits.
    pending: Option<Pending>,
    /// The window may close: the unsaved edits were saved or given up.
    may_close: bool,
    /// The search bar (Ctrl+F, /), while it is open.
    search: Option<Search>,
    renaming: Option<Renaming>,
    /// Notes and subfolders deleted, newest last, each with when (Ctrl+Z puts them back).
    lib_undo: Vec<(Instant, Vec<crate::files::Trashed>)>,
    /// What Ctrl+Z put back, for Ctrl+Y to delete again.
    lib_redo: Vec<(Instant, Vec<PathBuf>)>,
    /// When the note shown was last changed (Ctrl+Z undoes whichever came last).
    last_edit: Option<Instant>,
    /// A note to show next frame (put back by Ctrl+Z).
    pending_select: Option<PathBuf>,
    /// The file dialog for Insert picture, while it is open.
    picture_dialog: Option<Receiver<(Option<PathBuf>, Duration)>>,
    /// Import PDF: the desktop's file dialog, answering on a thread.
    pdf_dialog: Option<Receiver<(Option<PathBuf>, Duration)>>,
    /// The folder and note lists are shown (the books in the rail).
    sidebar: bool,
    /// Finding notes in a folder (the magnifier in the rail), in place of the lists.
    find: Option<Find>,
    finder: crate::finder::Finder,
    /// Each page's content box on screen as last drawn, and screen points per content px.
    layout: Vec<Rect>,
    scale: f32,
    /// Where the top left of the content (header and pages) was drawn on screen.
    content_origin: Pos2,
    /// Debug mode's input log (Settings → Debug).
    input_log: crate::inputlog::InputLog,
}


/// What to do once the user said what happens to unsaved edits (manual saving).
#[derive(Debug, Clone)]
enum Pending {
    Select(PathBuf),
    Folder(PathBuf),
    Note(PathBuf),
    Close,
}

/// A match of the search: on note page [page], its box in content px.
#[derive(Debug, Clone, Copy)]
struct Hit {
    page: usize,
    rect: [f64; 4],
}

/// The search bar (Ctrl+F, /).
struct Search {
    text: String,
    /// Give the field the keyboard on the next frame.
    focus: bool,
    hits: Vec<Hit>,
    current: usize,
    /// What [hits] were found for: the text, the note's version, and whether the PDF's text was in.
    found_for: Option<(String, u64, bool)>,
    /// Bring the current hit into view on the next frame.
    reveal: bool,
    /// Set from a found note: show its first match once the matches are found.
    fresh: bool,
}

/// Finding notes in a folder by name, text or PDF text.
struct Find {
    text: String,
    focus: bool,
    /// Where the search looks: the whole vault, or [here] when only that is asked for.
    scope: PathBuf,
    /// The folder chosen when the search opened.
    here: PathBuf,
    only_here: bool,
    hits: Vec<crate::finder::Hit>,
    /// What [hits] were found for: the text and the index's version.
    found_for: Option<(String, usize)>,
}

/// The line around the name being edited in the lists, and its selection (OneNote's).
const RENAME_LINE: Color32 = Color32::from_rgb(0x7a, 0x7a, 0x7a);
const RENAME_SELECTED: Color32 = Color32::from_rgb(0x99, 0xc9, 0xef);

/// A row of the folder list: depth, name, path, colour shown, its first note, a subfolder.
type FolderRow = (usize, String, PathBuf, Option<[u8; 4]>, Option<PathBuf>, bool);

/// Colours offered for folders (like OneNote's section colours), with their names.
const FOLDER_COLORS: [([u8; 4], &str, &str); 10] = [
    ([0x1e, 0x88, 0xe5, 255], "Blue", "Blau"),
    ([0x00, 0xac, 0xc1, 255], "Turquoise", "Türkis"),
    ([0x43, 0xa0, 0x47, 255], "Green", "Grün"),
    ([0xfd, 0xd8, 0x35, 255], "Yellow", "Gelb"),
    ([0xfb, 0x8c, 0x00, 255], "Orange", "Orange"),
    ([0xe5, 0x39, 0x35, 255], "Red", "Rot"),
    ([0xd8, 0x1b, 0x60, 255], "Magenta", "Magenta"),
    ([0x8e, 0x24, 0xaa, 255], "Purple", "Lila"),
    ([0x6d, 0x4c, 0x41, 255], "Brown", "Braun"),
    ([0x75, 0x75, 0x75, 255], "Grey", "Grau"),
];


/// A note or folder being renamed in the side panels.
struct Renaming {
    path: PathBuf,
    folder: bool,
    /// Typed over the title above the note's content, not in the notes list.
    heading: bool,
    text: String,
    focus: bool,
}

/// Wait this long after the last edit before writing the note.
/// How long a notice ([App::tell]) stays: long enough to read a path in peace.
const NOTICE_TIME: Duration = Duration::from_secs(15);

/// A notice at the bottom of the window.
struct Notice {
    text: String,
    folder: Option<PathBuf>,
    until: Instant,
    /// A small green all-is-well message (`:w`), no buttons.
    ok: bool,
}

const SAVE_DELAY: Duration = Duration::from_millis(800);

/// What the system file dialog picked (none: cancelled or unavailable), and how long it was open.
type Picked = (Option<PathBuf>, Duration);

/// The built-in folder browser's state.
/// What the built-in browser is for.
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    /// A folder or a note to open (File → Open).
    Library,
    /// A PDF to import as a new note.
    Pdf,
    /// A picture to put on the page.
    Picture,
    /// A settings.json to import.
    Settings,
}

impl Pick {
    fn exts(self) -> &'static [&'static str] {
        match self {
            Pick::Library => &[],
            Pick::Pdf => &["pdf"],
            Pick::Picture => &["png", "jpg", "jpeg", "webp"],
            Pick::Settings => &["json"],
        }
    }
}

struct Browser {
    pick: Pick,
    dir: PathBuf,
    dirs: Vec<Entry>,
    notes: usize,
    /// The notes in [dir], each openable on its own.
    files: Vec<(String, PathBuf)>,
}

impl Browser {
    fn at(dir: PathBuf) -> Browser {
        Browser::picking(dir, Pick::Library)
    }

    /// The browser at [dir] for [pick]: its files are the notes there, or the PDFs or pictures.
    fn picking(dir: PathBuf, pick: Pick) -> Browser {
        let files = if pick == Pick::Library { browse::list_notes(&dir) } else { browse::list_files(&dir, pick.exts()) };
        Browser { pick, dirs: browse::list_dirs(&dir), notes: browse::notes_here(&dir), files, dir }
    }
}

/// `ONECOAT_DEBUG=1`: print input and file-dialog events to stderr, for bug reports.
fn debug_env() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ONECOAT_DEBUG").is_some_and(|v| !v.is_empty() && v != "0"))
}

fn clock() -> String {
    crate::when::clock()
}

fn color(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// Debug output on the terminal: `ONECOAT_DEBUG=1`, or debug mode in the settings.
static DEBUG: AtomicBool = AtomicBool::new(false);

fn debug() -> bool {
    debug_env() || DEBUG.load(Ordering::Relaxed)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, o: Options) -> App {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        // The line between the lists (and menu separators) as light as OneNote's.
        cc.egui_ctx.all_styles_mut(|s| s.visuals.widgets.noninteractive.bg_stroke.color = LIST_LINE);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let changed = Arc::new(AtomicBool::new(false));
        let watch = o.chosen.then(|| Self::watcher(&cc.egui_ctx, &o.root, o.mode, o.poll, &changed));
        let mut app = App {
            lib: if o.chosen { scan(&o.root) } else { Folder { name: String::new(), path: o.root.clone(), color: None, notes: vec![], children: vec![] } },
            folder: o.root.clone(),
            root: o.root.clone(),
            open: None,
            selected: None,
            picks: Default::default(),
            display: if o.chosen { crate::noteorder::DisplayOrder::load(&o.root) } else { Default::default() },
            display_base: if o.chosen { crate::noteorder::DisplayOrder::load(&o.root) } else { Default::default() },
            note_drag: None,
            folder_focus: false,
            key_seq: Default::default(),
            recorder: Default::default(),
            list_cmds: vec![],
            folder_drag: None,
            list_focus: false,
            list_rect: Rect::NOTHING,
            note_clip: None,
            title_rect: None,
            view: View::new(),
            canvas_rect: Rect::NOTHING,
            fit_new: None,
            fit_desk: None,
            paper_top: 0.0,
            papers: Vec::new(),
            new_marker: None,
            marker_list: false,
            resume_at: None,
            changed,
            status: String::new(),
            refreshed: clock(),
            writer: None,
            alias_edit: None,
            retry_at: None,
            screenshot: o.screenshot.map(|p| (p, 0)),
            screenshot_at: Instant::now() + o.screenshot_delay,
            watch,
            mode: o.mode,
            poll: o.poll,
            recent: Recent::default_file().map(|f| Recent::load(&f)).unwrap_or_default(),
            dialog: None,
            browser: None,
            pdf: crate::pdfwork::PdfWorker::start(cc.egui_ctx.clone(), crate::pdfwork::threads()),
            pdf_pool: crate::pagepool::Pool::new(PDF_MEMORY),
            pdf_inflight: Default::default(),
            ahead_px: None,
            drawings_seen: None,
            parents_seen: None,
            ink_memory: None,
            ahead_for: None,
            pdf_low_asked: Default::default(),
            pdf_on_screen: Default::default(),
            kept: vec![],
            preloaded_root: PathBuf::new(),
            preloaded_folder: PathBuf::new(),
            opened_at: None,
            templates: crate::templatework::TemplateWorker::start(cc.egui_ctx.clone()),
            finder: {
                let c = cc.egui_ctx.clone();
                crate::finder::Finder::start(crate::finder::Index::default_file(), move || c.request_repaint())
            },
            pdf_dialog: None,
            sidebar: true,
            find: None,
            wet_worker: {
                let c = cc.egui_ctx.clone();
                crate::inkwork::WetWorker::start(move || c.request_repaint())
            },
            wet: Wet::default(),
            ink_worker: {
                let c = cc.egui_ctx.clone();
                crate::inkwork::InkWorker::start(move || c.request_repaint())
            },
            ink_gen: 0,
            ink_pending: Default::default(),
            gpu: Default::default(),
            pencil_icon: None,
            flow_faces: Default::default(),
            flow_typing: None,
            flow_vim: crate::vimkeys::Vim::new(),
            box_vim: crate::vimkeys::Vim::new(),
            box_undo: BoxUndo::default(),
            flow_note: PathBuf::new(),
            flow_version: None,
            flow_drag: false,
            flow_moving: false,
            flow_drop: None,
            click_shift: false,
            click_ctrl: false,
            pinch: {
                let c = cc.egui_ctx.clone();
                crate::pinch::listen(cc, move || c.request_repaint()).map(|rx| (rx, crate::pinch::Pinch::default()))
            },
            tool: Tool::Hand,
            clip: None,
            drag_copy: false,
            held_tool: Default::default(),
            // The very first start shows the "New here" tab, where the customize mode starts.
            ribbon: if Settings::default_file().is_some_and(|f| !f.exists()) { Ribbon::NewHere } else { Ribbon::Draw },
            icon_tex: HashMap::new(),
            open_colors: false,
            colors_popup: None,
            color_typed: (false, false),
            split_marks: Default::default(),
            exporting: None,
            icon_svgs: {
                // Missing icons are written into the icon folder; what is there stays.
                let dir = crate::icons::find_dir();
                if let Some(d) = &dir {
                    if let Err(e) = crate::icons::ensure_dir(d) {
                        eprintln!("onecoat: icons not written to {}: {e}", d.display());
                    }
                }
                Icon::ALL.iter().map(|&i| (i, crate::icons::svg_for(dir.as_deref(), i).0)).collect()
            },
            brushes: [Kind::Pen.default_brush(), Kind::Pencil.default_brush(), Kind::Highlighter.default_brush()],
            sel: None,
            gesture: None,
            typing: None,
            typing_focus: false,
            save_at: None,
            hot_conflict: None,
            settings: Settings::default_file().map(|f| Settings::load(&f)).unwrap_or_default(),
            customize: None,
            usage: crate::usage::Usage::default_file().map(|f| crate::usage::Usage::load(&f)).unwrap_or_default(),
            metrics: crate::metrics::Metrics::default_file().map(|f| crate::metrics::Metrics::load(&f)).unwrap_or_default(),
            metrics_chart: None,
            ask: None,
            share: None,
            opener: Default::default(),
            opening: None,
            hover_note: None,
            twin_ask: None,
            twins_kept: crate::sync::twins::Kept::load(),
            twins_later: Default::default(),
            walk: None,
            walk_over: false,
            caret_seen: (String::new(), Instant::now()),
            reminder_shown: None,
            reminder_checked: None,
            last_input: Instant::now(),
            settings_dialog: None,
            notice: None,
            settings_query: String::new(),
            settings_about: false,
            split: None,
            passive: false,
            want_swap: false,
            last_note: None,
            gg: Default::default(),
            count: Default::default(),
            run_count: None,
            settings_focus: false,
            palette: None,
            settings_open: false,
            help_open: false,
            tabs: Vec::new(),
            alt_tap: Default::default(),
            ink_capture: Default::default(),
            draw_clock: Vec::new(),
            draw_start: None,
            tap_draw: Default::default(),
            tap_clock: Instant::now(),
            press_moves: Vec::new(),
            file_menu_id: None,
            help_page: 0,
            rebinding: None,
            pending: None,
            may_close: false,
            search: None,
            renaming: None,
            lib_undo: vec![],
            lib_redo: vec![],
            last_edit: None,
            pending_select: None,
            picture_dialog: None,
            layout: vec![],
            scale: BASE,
            content_origin: Pos2::ZERO,
            input_log: crate::inputlog::InputLog::new(50_000),
        };
        let wake = cc.egui_ctx.clone();
        app.opener.on_done(move || wake.request_repaint());
        app.opener.prepare_with(prepare_note);
        if o.chosen {
            app.show_root(&cc.egui_ctx, o.open);
        }
        app.carry_over_usage();
        if o.browse {
            app.browser = Some(Browser::at(app.root.clone()));
        }
        app
    }

    fn watcher(ctx: &egui::Context, root: &Path, mode: Mode, poll: Duration, changed: &Arc<AtomicBool>) -> Watch {
        let (flag, ctx) = (changed.clone(), ctx.clone());
        Watch::start(root, mode, poll, move || {
            flag.store(true, Ordering::SeqCst);
            ctx.request_repaint();
        })
    }

    /// File → Open folder: view [dir] from now on, watching it for changes.
    fn open_folder(&mut self, ctx: &egui::Context, dir: PathBuf) {
        if self.ask_before_leaving(Pending::Folder(dir.clone())) {
            return;
        }
        self.leave_note();
        self.open_folder_at(ctx, dir, None);
    }

    /// Open the folder a single note is in, showing that note.
    fn open_note(&mut self, ctx: &egui::Context, note: PathBuf) {
        let note = note.canonicalize().unwrap_or(note);
        if self.open.as_ref().is_none_or(|s| s.path != note) && self.ask_before_leaving(Pending::Note(note.clone())) {
            return;
        }
        match note.parent() {
            Some(dir) => self.open_folder_at(ctx, dir.to_path_buf(), Some(note.clone())),
            None => self.status = format!("{} is not in a folder", note.display()),
        }
    }

    fn open_folder_at(&mut self, ctx: &egui::Context, dir: PathBuf, note: Option<PathBuf>) {
        let dir = dir.canonicalize().unwrap_or(dir);
        if !dir.is_dir() {
            self.status = format!("{} is not a folder", dir.display());
            return;
        }
        self.finish_saving(); // a save still running belongs to the old folder's note
        self.watch = Some(Self::watcher(ctx, &dir, self.mode, self.poll, &self.changed));
        self.root = dir.clone();
        self.lib = scan(&dir);
        self.display = crate::noteorder::DisplayOrder::load(&dir);
        self.display_base = self.display.clone();
        self.open = None;
        self.selected = None;
        self.status.clear();
        self.refreshed = clock();
        self.view.reset();
        self.show_root(ctx, note);
    }

    /// Pick the folder and note to show in a freshly opened root, and remember the root.
    fn show_root(&mut self, ctx: &egui::Context, open: Option<PathBuf>) {
        // Twins first, before a note is opened and so known here (INTENTIONS 81).
        self.find_twins();
        self.folder = open
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| first_with_notes(&self.lib).unwrap_or(&self.lib).path.clone());
        let first = open.or_else(|| self.listed(&self.folder).into_iter().next());
        if let Some(p) = first {
            self.select(ctx, p);
        }
        self.recent.add(self.root.clone());
        if let Some(f) = Recent::default_file() {
            let _ = self.recent.save(&f); // a read-only home just means no recent list
        }
    }

    /// The desktop's own file dialog (xdg-desktop-portal), on a thread so the window keeps drawing.
    /// [note]: pick one .xnote file rather than a folder. Without a session bus there is no portal
    /// to ask, so the built-in browser opens instead; a dialog that comes back empty at once (the
    /// portal has no file chooser) is answered the same way, see [App::ui].
    fn ask(&mut self, note: bool) {
        // Every file dialog starts in the home folder (INTENTIONS 68).
        let start = crate::platform::dialog_start(crate::platform::home(), &self.root);
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() || std::env::var_os("ONECOAT_NO_PORTAL").is_some() {
            self.browser = Some(Browser::at(start));
            return;
        }
        if debug() {
            eprintln!("onecoat: asking the desktop for a {} (DBUS_SESSION_BUS_ADDRESS is set)", if note { "note" } else { "folder" });
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let t = Instant::now();
            let d = rfd::FileDialog::new().set_directory(start);
            let picked = if note {
                d.set_title("Open note").add_filter("xnotes note or canvas", &["xnote", "XNOTE", "xcanvas", "XCANVAS"]).pick_file()
            } else {
                d.set_title("Open a OneCoat vault (the folder with your notes)").pick_folder()
            };
            if debug() {
                eprintln!("onecoat: file dialog returned {picked:?} after {:?}", t.elapsed());
            }
            let _ = tx.send((picked, t.elapsed()));
        });
        self.status = "Waiting for the file dialog…".into();
        self.dialog = Some((rx, note));
    }

    fn select(&mut self, _ctx: &egui::Context, path: PathBuf) {
        if !self.picks.is_marked(&path) {
            self.picks.only(path.clone());
        }
        if self.open.as_ref().is_some_and(|s| s.path == path) {
            self.selected = Some(path);
            return; // already open: keep its edits and their undo history
        }
        if self.ask_before_leaving(Pending::Select(path.clone())) {
            return;
        }
        if self.selected.as_ref() != Some(&path) {
            if let Some(o) = self.open.as_ref().filter(|o| o.path != path) {
                self.last_note = Some(o.path.clone());
            }
            // Left first: its page in view is kept as "Most Recent View" (INTENTIONS 128).
            self.leave_note();
            self.view.reset();
            self.keep_open();
            // Kept notes come back without install_prepared, so it is armed here.
            if self.settings.remember_place {
                self.resume_at = Some(path.clone());
            }
        }
        let fresh = self.selected.as_ref() != Some(&path);
        self.selected = Some(path.clone());
        self.opened_at = Some(Instant::now());
        let t = Instant::now();
        let kept = self.reopen_kept(&path);
        if !kept {
            self.open_soon(&path);
        }
        if debug() {
            eprintln!("onecoat: {} {:.0} ms on the click ({})", path.file_name().unwrap_or_default().to_string_lossy(), t.elapsed().as_secs_f64() * 1000.0, if kept { "kept" } else { "read" });
        }
        if fresh {
            self.view_canvas_content();
        }
    }

    /// A canvas just opened: its drawing in view, rather than the room left around it.
    fn view_canvas_content(&mut self) {
        let Some(page) = self.open.as_ref().filter(|s| s.note.canvas).and_then(|s| s.note.pages.first()) else { return };
        let Some([cx, cy, _, _]) = page.content else { return };
        let s = BASE * self.view.zoom;
        let z = self.view.zoom;
        let x = ((cx - page.origin[0]) as f32 * s + 40.0 * z - 60.0).max(0.0);
        let y = ((cy - page.origin[1]) as f32 * s + 96.0 * z - 60.0).max(0.0);
        self.view.set_offset([x, y]);
    }

    fn sync_mode(&self) -> SyncMode {
        if self.settings.smart_sync { SyncMode::Smart } else { SyncMode::Manual }
    }

    /// Manual saving with unsaved edits: ask first what happens to them (Save / Discard /
    /// Cancel), then do [then]. Returns whether it asked.
    fn ask_before_leaving(&mut self, then: Pending) -> bool {
        let unsaved = self.open.as_ref().is_some_and(|s| s.session.mode() == SyncMode::Manual && s.session.dirty());
        if unsaved {
            self.commit_typing();
            self.pending = Some(then);
        }
        unsaved
    }

    /// Before another note is shown: finish typing and write what is unsaved (smart sync).
    fn leave_note(&mut self) {
        self.commit_typing();
        self.mark_view();
        self.save_now();
        self.sel = None;
        self.gesture = None;
        self.search = None;
    }

    /// (Re)open the selected note. A file that does not parse while it is being synced keeps the
    /// old picture on screen and is tried again shortly.
    fn load(&mut self, _ctx: &egui::Context, path: &Path) {
        self.opening = None;
        let opened = Session::open_with(Box::new(FileStore::new(path)), History::for_note(path), self.sync_mode());
        self.install(path, opened);
    }

    /// Open the clicked note on a thread: shown at once when it is small (or was opened while
    /// pointed at), else as soon as it is read; the window goes on meanwhile.
    fn open_soon(&mut self, path: &Path) {
        if !self.opener.busy_with(path) {
            self.opener.ask(path, self.sync_mode());
        }
        match self.opener.wait_for(path, OPEN_WAIT) {
            Some(opened) => {
                self.opening = None;
                self.install_prepared(path, opened.session, opened.prepared);
            }
            None => {
                self.open = None;
                self.opening = Some(path.to_path_buf());
            }
        }
    }

    /// Notes opened on a thread: the clicked one is shown, ones pointed at are kept for the
    /// click.
    fn take_opened(&mut self, ctx: &egui::Context) {
        for o in self.opener.finished() {
            if self.split.as_ref().is_some_and(|(_, p)| p.opening.as_ref() == Some(&o.path)) && self.opening.as_ref() != Some(&o.path) {
                self.with_parked(|app| {
                    app.opening = None;
                    if app.selected.as_ref() == Some(&o.path) {
                        app.install_prepared(&o.path, o.session, o.prepared);
                    }
                });
                ctx.request_repaint();
                continue;
            }
            if self.opening.as_ref() == Some(&o.path) {
                self.opening = None;
                if self.selected.as_ref() == Some(&o.path) {
                    self.install_prepared(&o.path, o.session, o.prepared);
                    ctx.request_repaint();
                }
                continue;
            }
            let Ok(session) = o.session else { continue };
            let open = self.open.as_ref().is_some_and(|s| s.path == o.path);
            if open || self.kept.iter().any(|k| k.path == o.path) || session.mode() != self.sync_mode() {
                continue;
            }
            self.ink_gen += 1;
            self.kept.push(Shown::prepared(&o.path, session, self.ink_gen, o.prepared));
            if self.kept.len() > KEPT_NOTES {
                self.kept.remove(0);
            }
        }
    }

    /// The mouse rests on the row of the note at [path] (or of a folder whose first note it is):
    /// after a moment it is opened ahead of the click.
    fn pointed_at(&mut self, ctx: &egui::Context, path: &Path) {
        let known = self.open.as_ref().is_some_and(|s| s.path == path) || self.kept.iter().any(|k| k.path == path) || self.opener.busy_with(path);
        if known {
            return;
        }
        match &self.hover_note {
            Some((p, since)) if p == path => {
                if since.elapsed() >= POINT_DWELL {
                    self.opener.ask(path, self.sync_mode());
                }
            }
            _ => {
                self.hover_note = Some((path.to_path_buf(), Instant::now()));
                ctx.request_repaint_after(POINT_DWELL);
            }
        }
    }

    /// Show the note [opened] from [path] (or say why it cannot be).
    fn install(&mut self, path: &Path, opened: Result<Session, String>) {
        self.install_prepared(path, opened, None);
    }

    fn install_prepared(&mut self, path: &Path, opened: Result<Session, String>, ready: Option<Box<dyn std::any::Any + Send>>) {
        match opened {
            Ok(mut session) => {
                // Which version grew from which, kept in the vault for every device (§5.4).
                if self.settings.name_device() {
                    self.save_settings();
                }
                session.set_lineage(crate::sync::Lineage::in_vault(&self.root, &self.settings.device));
                // Conflict copies a sync client left next to the note are merged in (§7).
                let merged = if session.mode() == SyncMode::Smart { session.merge_copies() } else { vec![] };
                self.ink_gen += 1;
                // What the thread made is of the note before conflict copies were merged in.
                let ready = if merged.is_empty() { ready } else { None };
                // A note OneCoat must not change says so when it opens (§11).
                let locked = session.read_only().or_else(|| session.flow_locked());
                self.open = Some(Shown::prepared(path, session, self.ink_gen, ready));
                self.status = locked.unwrap_or_default();
                self.retry_at = None;
                self.sel = None;
                if !merged.is_empty() {
                    self.status = format!("Merged in the conflict copies {} (they are kept in the history)", merged.join(", "));
                    self.save_at = Some(Instant::now() + SAVE_DELAY);
                    self.lib = scan(&self.root);
                }
                self.show_notices();
            }
            Err(e) => {
                let same = self.open.as_ref().is_some_and(|s| s.path == path);
                if same {
                    self.status = format!("{} is being updated… ({e})", path.file_name().unwrap_or_default().to_string_lossy());
                    self.retry_at = Some(Instant::now() + Duration::from_secs(1));
                } else {
                    self.open = None;
                    self.status = format!("Cannot open {}: {e}", path.display());
                }
            }
        }
    }

    /// Whether the user is in the middle of something a change from disk should not cut into.
    fn busy(&self) -> bool {
        self.gesture.is_some() || self.typing.is_some()
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.lib = scan(&self.root);
        // One note come back in two places is made one again first (INTENTIONS 81).
        self.find_twins();
        if self.open.is_none() && self.opening.is_none() && self.selected.as_ref().is_some_and(|p| p.exists()) {
            let p = self.selected.clone().unwrap();
            self.load(ctx, &p);
        }
        // Another computer's order arrives with the vault.
        self.display = crate::noteorder::DisplayOrder::load(&self.root);
        self.display_base = self.display.clone();
        // Kept current even while the magnifier is closed (only changed notes are read again).
        self.finder.update(&self.root);
        self.refreshed = clock();
        if self.lib.find(&self.folder).is_none() {
            self.folder = first_with_notes(&self.lib).unwrap_or(&self.lib).path.clone();
        }
        let Some(sel) = self.selected.clone() else { return };
        if self.opening.as_ref() == Some(&sel) {
            return; // being opened from the file as it is now
        }
        if self.busy() {
            // Checked once the stroke or the text box is finished (§8.2).
            self.retry_at = Some(Instant::now() + Duration::from_millis(300));
            return;
        }
        if !sel.exists() {
            let Some(shown) = self.open.as_mut().filter(|s| s.path == sel) else {
                self.open = None;
                self.selected = None;
                return;
            };
            // Renamed or moved elsewhere: a note with this one's content took its place.
            let mut notes = vec![];
            all_notes(&self.lib, &mut notes);
            if let Some(p) = shown.session.find_moved(&notes) {
                shown.session.moved(Box::new(FileStore::new(&p)));
                shown.path = p.clone();
                self.selected = Some(p.clone());
                self.folder = p.parent().map(Path::to_path_buf).unwrap_or_else(|| self.folder.clone());
                self.status = format!("This note was renamed or moved to \"{}\" elsewhere; it is shown from there now", p.file_stem().unwrap_or_default().to_string_lossy());
                return;
            }
            if shown.session.dirty() {
                // Kept on screen; the bar above the page offers to save it again (§8.3).
                let outcome = shown.session.check();
                self.after_sync(outcome);
                return;
            }
            self.open = None;
            self.selected = self.listed(&self.folder).into_iter().next();
            if let Some(p) = self.selected.clone() {
                self.load(ctx, &p);
            }
            return;
        }
        match self.open.as_ref().is_some_and(|s| s.path == sel) {
            true => self.check_open(),
            false => self.load(ctx, &sel),
        }
    }

    /// PDF pages rendered since the last frame become textures in the pool; preloaded ones only if
    /// there is room for them.
    fn take_pdf_pages(&mut self, ctx: &egui::Context) {
        self.pdf_pool.frame();
        for done in self.pdf.finished() {
            let bytes = done.width * done.height * 4;
            self.pdf_inflight.remove(&(done.key, done.page, done.width));
            if done.low {
                self.pdf_low_asked.remove(&(done.key, done.page));
                // A quick low-res render only fills a page that has nothing yet.
                if self.pdf_pool.width(done.key, done.page).is_some() {
                    continue;
                }
            }
            // A page ahead of the open note takes room like one on screen: ahead_count keeps them
            // to half the pool. A preload of another note only takes room that is free.
            if done.preload && !self.pdf_pool.takes(done.key, done.page, bytes) {
                continue;
            }
            let tex = ctx.load_texture(format!("pdf-{}-{}", done.key, done.page), done.image, egui::TextureOptions::LINEAR);
            if done.preload {
                self.pdf_pool.offer(done.key, done.page, done.width, bytes, tex);
            } else {
                self.pdf_pool.put(done.key, done.page, done.width, bytes, tex);
            }
        }
    }

    /// Asks for pages no longer on screen are dropped (paging fast, the renderer stays with the
    /// page in view; the pages ahead cover the rest).
    fn drop_pages_scrolled_past(&mut self) {
        let on_screen = std::mem::take(&mut self.pdf_on_screen);
        if self.pdf_inflight.iter().all(|f| on_screen.contains(&(f.0, f.1))) && self.pdf_low_asked.iter().all(|f| on_screen.contains(f)) {
            return;
        }
        for (key, page, width) in self.pdf.keep_shown(&on_screen) {
            self.pdf_inflight.remove(&(key, page, width));
            self.pdf_low_asked.remove(&(key, page));
        }
    }

    /// Render the pages of the open note around the one in view ahead, so paging on (J, Page
    /// Down, scrolling) shows them at once: the next 10, then 3 back, then the rest of the PDF
    /// outward, as far as half the pool holds (pdfwork::ahead_order, ahead_count). Asked again
    /// when the page in view, the note or the zoom changes; never while zooming.
    fn render_ahead(&mut self) {
        let pdf = self.open.as_ref().filter(|s| s.note.pdf.is_some());
        let (Some(px), Some(shown)) = (self.ahead_px, pdf) else {
            // No PDF in view (closed, another note): what was asked ahead is dropped.
            if self.ahead_for.take().is_some() {
                self.pdf.set_ahead(vec![]);
            }
            return;
        };
        let Some(bytes) = &shown.note.pdf else { return };
        let (key, current) = (shown.pdf_key, self.current_page());
        let wanted = (key, current, px.to_bits());
        if self.ahead_for == Some(wanted) {
            return;
        }
        self.ahead_for = Some(wanted);
        let pages = &shown.note.pages;
        let size = |p: &crate::note::Page| {
            let (sw, sh) = p.source_size();
            crate::pdfwork::render_size(sw, sh, px)
        };
        let page_bytes = pages.get(current).map_or(1, |p| {
            let (w, h) = size(p);
            w * h * 4
        });
        let max = crate::pdfwork::ahead_count(page_bytes, PDF_MEMORY);
        // The nearest pages low-res first, then sharp (pdfwork::ahead_plan).
        let jobs = crate::pdfwork::ahead_plan(current, pages.len(), max)
            .into_iter()
            .filter_map(|(i, low)| {
                let page = &pages[i];
                let pdf_page = page.pdf_page?;
                let have = self.pdf_pool.width(key, i);
                let (width, height) = if low {
                    let (sw, sh) = page.source_size();
                    crate::pdfwork::low_size(sw, sh, px)
                } else {
                    size(page)
                };
                let wanted = if low { have.is_none() } else { have != Some(width) };
                wanted.then(|| crate::pdfwork::Job { key, bytes: bytes.clone(), note_page: i, pdf_page, turn: page.pdf_turn, width, height, low })
            })
            .collect();
        self.pdf.share_held(self.pdf_pool.held());
        self.pdf.set_ahead(jobs);
    }

    /// Render ahead the first pages of the notes about to be opened: when a root is opened, the first
    /// page of every note in it; when a folder is shown, the first pages of its notes, before anything
    /// else waiting. They render at the current zoom, only while no page on screen waits.
    fn preload(&mut self, ctx: &egui::Context) {
        let px_per_pt = BASE * self.view.zoom * ctx.pixels_per_point();
        if self.preloaded_root != self.root {
            self.preloaded_root = self.root.clone();
            self.preloaded_folder = PathBuf::new();
            self.pdf.share_held(self.pdf_pool.held());
            self.pdf.clear_preloads();
            let mut notes = vec![];
            all_notes(&self.lib, &mut notes);
            self.pdf.preload_later(notes.into_iter().map(|p| crate::pdfwork::Preload::new(p, PRELOAD_OTHER_PAGES, px_per_pt)).collect());
        }
        if self.preloaded_folder != self.folder {
            self.preloaded_folder = self.folder.clone();
            let notes: Vec<PathBuf> = self.listed(&self.folder);
            self.pdf.preload_first(notes.into_iter().map(|p| crate::pdfwork::Preload::new(p, PRELOAD_FOLDER_PAGES, px_per_pt)).collect());
        }
    }

    /// Bring the open note up to date with its file: changes made elsewhere and conflict copies a
    /// sync client left next to it are merged in (smart sync), or offered (manual saving).
    fn check_open(&mut self) {
        let Some(shown) = self.open.as_mut() else { return };
        let mut outcome = shown.session.check();
        if shown.session.mode() == SyncMode::Smart && !matches!(outcome, Outcome::Busy(_) | Outcome::Gone) {
            let merged = shown.session.merge_copies();
            if !merged.is_empty() {
                self.lib = scan(&self.root);
                self.save_at = Some(Instant::now() + SAVE_DELAY);
                if outcome == Outcome::Unchanged {
                    outcome = Outcome::Merged(shown.session.conflicts().len());
                }
            }
        }
        self.after_sync(outcome);
    }

    /// Keep the note being left, as it is, for going back to it (see [App::kept]). Notes with
    /// unsaved edits or open conflicts are not kept: they are read again from the file.
    fn keep_open(&mut self) {
        let Some(shown) = self.open.take() else { return };
        if shown.session.dirty() || !shown.session.conflicts().is_empty() || shown.session.mode() != self.sync_mode() {
            return;
        }
        self.kept.retain(|k| k.path != shown.path);
        self.kept.push(shown);
        if self.kept.len() > KEPT_NOTES {
            self.kept.remove(0);
        }
    }

    /// Show the note at [path] again from [App::kept], brought up to date with its file. False when
    /// it is not kept (or its file is gone).
    fn reopen_kept(&mut self, path: &Path) -> bool {
        let Some(i) = self.kept.iter().position(|k| k.path == path) else { return false };
        let mut shown = self.kept.remove(i);
        if !path.exists() {
            return false;
        }
        // Its stroke shapes are built again for this showing; ones still on their way from before are
        // dropped (they carry an older generation).
        self.ink_gen += 1;
        shown.first_gen = self.ink_gen;
        shown.ink_px = 0.0;
        self.open = Some(shown);
        self.status.clear();
        self.retry_at = None;
        self.sel = None;
        self.check_open();
        true
    }

    /// Smart sync: write the open note's unsaved edits now. (Manual saving writes only on Ctrl+S.)
    fn save_now(&mut self) {
        self.save_at = None;
        self.finish_saving();
        if let Some(shown) = self.open.as_mut() {
            if shown.session.mode() == SyncMode::Smart && shown.session.dirty() {
                let outcome = shown.session.save();
                self.after_sync(outcome);
            }
        }
    }

    /// Smart sync, shortly after the last edit: write the open note on another thread, so a big
    /// note does not hold up the pen (INTENTIONS 176). [poll_saving] puts it in place when done.
    fn save_in_background(&mut self, ctx: &egui::Context) {
        self.save_at = None;
        let Some(shown) = self.open.as_mut() else { return };
        // One at a time: when the one running is done, a note still unsaved is saved again.
        if shown.saving.is_some() || shown.session.mode() != SyncMode::Smart || !shown.session.dirty() {
            return;
        }
        match shown.session.begin_save() {
            Err(outcome) => self.after_sync(outcome),
            Ok(job) => {
                let checked = job.checked().clone();
                let (tx, rx) = channel();
                let c = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(job.run());
                    c.request_repaint();
                });
                shown.saving = Some(rx);
                // What catching up merged in is shown now; the save itself is reported when done.
                if checked != Outcome::Unchanged {
                    self.after_sync(checked);
                }
            }
        }
    }

    /// Put a save running in the background in place once it is done.
    fn poll_saving(&mut self) {
        let Some(shown) = self.open.as_mut() else { return };
        let Some(rx) = &shown.saving else { return };
        let done = match rx.try_recv() {
            Ok(done) => Some(done),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        shown.saving = None;
        if let Some(done) = done {
            let outcome = Self::finished(shown.session.finish_save(done));
            self.after_sync(outcome);
        }
        self.save_again();
    }

    /// Wait for a save running in the background and put it in place (before a save that must be
    /// done now: leaving the note, closing the window, Ctrl+S).
    fn finish_saving(&mut self) {
        let Some(shown) = self.open.as_mut() else { return };
        let Some(rx) = shown.saving.take() else { return };
        if let Ok(done) = rx.recv() {
            let outcome = Self::finished(shown.session.finish_save(done));
            self.after_sync(outcome);
        }
    }

    /// A merge found when the save began was shown then already.
    fn finished(outcome: Outcome) -> Outcome {
        match outcome {
            Outcome::Merged(_) => Outcome::Saved,
            o => o,
        }
    }

    /// Edits made while the save ran, or a save thrown away because the file changed meanwhile:
    /// the note is saved again soon (catching up with the file first).
    fn save_again(&mut self) {
        let Some(shown) = self.open.as_ref() else { return };
        if self.save_at.is_none() && shown.session.mode() == SyncMode::Smart && shown.session.dirty() {
            self.save_at = Some(Instant::now() + SAVE_DELAY);
        }
    }

    /// Ctrl+S: smart sync saves now; manual saving writes the note over whatever the file holds.
    fn save_key(&mut self) {
        self.commit_typing();
        self.finish_saving();
        let Some(shown) = self.open.as_mut() else { return };
        let outcome = match shown.session.mode() {
            SyncMode::Smart => shown.session.save(),
            SyncMode::Manual => shown.session.force_save(),
        };
        self.after_sync(outcome);
    }

    /// Show [text] at the bottom of the window for a while; with [folder], a button opens it.
    fn tell(&mut self, text: String, folder: Option<PathBuf>) {
        self.notice = Some(Notice { text, folder, until: Instant::now() + NOTICE_TIME, ok: false });
    }

    /// A small green message at the bottom of the window that goes by itself.
    fn tell_ok(&mut self, text: String) {
        self.notice = Some(Notice { text, folder: None, until: Instant::now() + Duration::from_millis(2500), ok: true });
    }

    /// The notice [tell] gave, at the bottom of the window, until its time is up or it is closed.
    fn notice_box(&mut self, ctx: &egui::Context) {
        let Some(n) = self.notice.as_ref() else { return };
        let left = n.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.notice = None;
            return;
        }
        ctx.request_repaint_after(left);
        let (text, folder) = (n.text.clone(), n.folder.clone());
        if n.ok {
            egui::Area::new(egui::Id::unique("onecoat-ok")).anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -28.0)).order(egui::Order::Foreground).interactable(false).show(ctx, |ui| {
                egui::Frame::new().fill(Color32::from_rgb(0xe6, 0xf4, 0xe8)).stroke(egui::Stroke::new(1.0, Color32::from_rgb(0x7c, 0xc2, 0x8a))).corner_radius(6.0).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                    ui.label(egui::RichText::new(text).size(13.0).color(Color32::from_rgb(0x1e, 0x7a, 0x34)));
                });
            });
            return;
        }
        let open = self.tr("Open folder", "Ordner öffnen").to_string();
        let mut close = false;
        egui::Area::new(egui::Id::unique("onecoat-notice")).anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -28.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.add(egui::Label::new(egui::RichText::new(text).size(15.0).color(Color32::from_gray(30))).wrap());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if let Some(f) = &folder {
                        if ui.button(&open).clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(crate::platform::file_url(f)));
                        }
                    }
                    if ui.button(self.tr("Close", "Schließen")).clicked() {
                        close = true;
                    }
                });
            });
        });
        if close {
            self.notice = None;
        }
    }

    /// The sync notices of the open note (what a merge did) go into the status line.
    fn show_notices(&mut self) {
        let Some(shown) = self.open.as_mut() else { return };
        let n = shown.session.take_notices();
        if !n.is_empty() {
            self.status = n.join(" · ");
        }
    }

    /// Show what a check or a save found.
    fn after_sync(&mut self, outcome: Outcome) {
        let Some(shown) = self.open.as_mut() else { return };
        match outcome {
            Outcome::Unchanged | Outcome::Saved => {
                if self.status.starts_with("Cannot save") || self.status.contains("being updated") || self.status.contains("is gone") {
                    self.status.clear();
                }
            }
            Outcome::Reloaded | Outcome::Merged(_) => {
                self.ink_gen += 1;
                shown.reshape(None, self.ink_gen);
                self.sel = None;
                self.gesture = None;
                self.flow_version = None;
                if let Some(t) = self.flow_typing.as_mut() {
                    // Type on in the flow as the other device left it.
                    t.flow = shown.flow_text.as_deref().cloned().unwrap_or_default();
                    t.caret = crate::flowedit::clamp(&t.flow, t.caret);
                    t.anchor = crate::flowedit::clamp(&t.flow, t.anchor);
                    t.take_changed();
                }
                // A box being typed into follows its item, wherever the change put it.
                if let Some(t) = &mut self.typing {
                    let found = t.original.as_ref().and_then(|o| crate::ops::locate(shown.session.doc().items(t.page), t.index.unwrap_or(0), o));
                    if found.is_none() {
                        t.original = None;
                    }
                    t.index = found;
                }
                self.status = match outcome {
                    Outcome::Merged(n) if n > 0 => format!("Changes from another device were merged in; {n} item(s) were changed on both and are shown twice (panel on the right)"),
                    Outcome::Merged(_) => "Changes from another device were merged in".into(),
                    _ => String::new(),
                };
                if matches!(outcome, Outcome::Merged(_)) && shown.session.dirty() {
                    self.save_at = Some(Instant::now() + SAVE_DELAY);
                }
                self.refreshed = clock();
                self.search_stale();
            }
            Outcome::ChangedOnDisk => {
                self.status = "The file was changed elsewhere. Save writes your version over it, Reload shows the file's (bar above the page).".into();
            }
            Outcome::Gone => {
                self.status = format!("{} is gone (deleted or moved elsewhere); your version is still shown here", shown.path.file_name().unwrap_or_default().to_string_lossy());
            }
            Outcome::Busy(e) => {
                self.status = format!("{} is being updated… ({e})", shown.path.file_name().unwrap_or_default().to_string_lossy());
                self.retry_at = Some(Instant::now() + Duration::from_secs(1));
            }
            Outcome::Error(e) => {
                self.status = format!("Cannot save: {e}");
                if shown.session.mode() == SyncMode::Smart {
                    self.save_at = Some(Instant::now() + Duration::from_secs(5));
                }
            }
        }
        self.show_notices();
    }

    /// Make an edit to the open note.
    fn edit(&mut self, ops: Vec<crate::ops::Op>) -> bool {
        if self.open.is_none() {
            return false;
        }
        if ops.is_empty() {
            return true;
        }
        let in_view = self.current_page();
        let Some(shown) = self.open.as_mut() else { return false };
        match shown.session.edit(ops) {
            Ok(()) => {
                // Every change marks its page as "Most Recent Edit" (INTENTIONS 128).
                if self.settings.remember_place {
                    shown.session.mark_edited(in_view);
                }
                self.ink_gen += 1;
                let touched = shown.session.touched().to_vec();
                shown.reshape(Some(&touched), self.ink_gen);
                self.save_at = Some(Instant::now() + SAVE_DELAY);
                self.last_edit = Some(Instant::now());
                true
            }
            Err(e) => {
                self.status = e;
                false
            }
        }
    }

    fn undo_redo(&mut self, back: bool) {
        self.commit_typing();
        // A delete in the lists is undone when it came after the last change to the note, or
        // when the lists have the keyboard.
        let lib_time = if back { self.lib_undo.last().map(|x| x.0) } else { self.lib_redo.last().map(|x| x.0) };
        let note_can = self.open.as_ref().is_some_and(|s| if back { s.session.can_undo() } else { s.session.can_redo() });
        if let Some(t) = lib_time {
            if self.list_focus || !note_can || self.last_edit.is_none_or(|e| t > e) {
                if back { self.undo_delete() } else { self.redo_delete() }
                return;
            }
        }
        let Some(shown) = self.open.as_mut() else { return };
        let done = if back { shown.session.undo() } else { shown.session.redo() };
        if done {
            self.ink_gen += 1;
            let touched = shown.session.touched().to_vec();
            shown.reshape(Some(&touched), self.ink_gen);
            self.sel = None;
            self.save_at = Some(Instant::now() + SAVE_DELAY);
            let before = self.flow_typing.as_ref().map(|t| t.flow.clone());
            self.flow_reload();
            // The caret goes to where the undo or redo changed the text.
            if let (Some(old), Some(t)) = (before, self.flow_typing.as_mut()) {
                if let Some(at) = crate::flowedit::changed_end(&old, &t.flow) {
                    t.set_caret(at);
                }
            }
        }
    }
}

/// Every note in [f] and below.
fn all_notes(f: &Folder, out: &mut Vec<PathBuf>) {
    out.extend(f.notes.iter().map(|n| n.path.clone()));
    for c in &f.children {
        all_notes(c, out);
    }
}

/// Start reading the PDF text of [shown] on a thread, unless it is read or being read.
fn read_pdf_text(shown: &mut Shown, ctx: &egui::Context) {
    if shown.pdf_text.is_some() || shown.pdf_text_rx.is_some() {
        return;
    }
    let Some(bytes) = shown.note.pdf.clone() else { return };
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let texts = match crate::pdf::PdfDoc::open(bytes.to_vec()) {
            Ok(d) => (0..d.page_count()).map(|i| d.page_text(i)).collect(),
            Err(_) => vec![],
        };
        let _ = tx.send(texts);
        ctx.request_repaint();
    });
    shown.pdf_text_rx = Some(rx);
}

/// Start reading the links of [shown]'s PDF on a thread, unless they are read or being read;
/// take them in once they are.
fn read_pdf_links(shown: &mut Shown, ctx: &egui::Context) {
    if let Some(rx) = &shown.pdf_links_rx {
        if let Ok(l) = rx.try_recv() {
            shown.pdf_links = Some(Arc::new(l));
            shown.pdf_links_rx = None;
        }
        return;
    }
    if shown.pdf_links.is_some() {
        return;
    }
    let Some(bytes) = shown.note.pdf.clone() else { return };
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let links = match crate::pdf::PdfDoc::open(bytes.to_vec()) {
            Ok(d) => (0..d.page_count()).map(|i| d.page_links(i)).collect(),
            Err(_) => vec![],
        };
        let _ = tx.send(links);
        ctx.request_repaint();
    });
    shown.pdf_links_rx = Some(rx);
}

fn first_with_notes(f: &Folder) -> Option<&Folder> {
    if !f.notes.is_empty() {
        return Some(f);
    }
    f.children.iter().find_map(first_with_notes)
}

impl eframe::App for App {
    /// Before egui reads the input: Tab moves the focus only in a text field; Alt tapped alone
    /// focuses the File menu (INTENTIONS 53).
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.walk_input(ctx, raw_input);
        let focused = ctx.memory(|m| m.focused().is_some());
        self.tabs = crate::focuskeys::take_tabs(&mut raw_input.events, focused);
        let mut events = raw_input.events.clone();
        events.extend(self.tabs.iter().cloned());
        if self.alt_tap.feed_events(&events) {
            if let Some(id) = self.file_menu_id {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let frame_start = Instant::now();
        let clock = ctx.input(|i| i.time);
        self.view.set_clock(clock);
        self.gpu.set_gl(frame.gl());
        // Hover help only in debug mode (INTENTIONS 177).
        let delay = self.settings.tooltip_delay();
        if ctx.global_style().interaction.tooltip_delay != delay {
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = delay);
        }
        self.flow_faces.register(ui.ctx(), crate::flowview::shared_fonts());
        if self.changed.swap(false, Ordering::SeqCst) {
            self.refresh(ctx);
            if self.split.is_some() {
                self.with_parked(|app| app.refresh(ctx));
            }
        }
        if let Some(t) = self.retry_at {
            if Instant::now() >= t {
                self.retry_at = None;
                self.refresh(ctx);
            } else {
                ctx.request_repaint_after(t - Instant::now());
            }
        }
        self.take_opened(ctx);
        self.take_pdf_pages(ctx);
        self.preload(ctx);
        self.render_ahead();
        self.drop_pages_scrolled_past();
        // Write the edits shortly after the last one, but not in the middle of a gesture; the
        // writing itself runs on another thread.
        self.poll_saving();
        if self.split.as_ref().is_some_and(|(_, p)| p.open.as_ref().is_some_and(|s| s.saving.is_some())) {
            self.with_parked(|app| app.poll_saving());
        }
        if let Some(t) = self.save_at {
            if Instant::now() >= t && self.gesture.is_none() {
                self.save_in_background(ctx);
            } else {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()).max(Duration::from_millis(50)));
            }
        }
        // The note beside it too: items dragged into it are written though it has no keys.
        if let Some(t) = self.split.as_ref().and_then(|(_, p)| p.save_at) {
            if Instant::now() >= t {
                self.with_parked(|app| app.save_in_background(ctx));
            } else {
                ctx.request_repaint_after(t.saturating_duration_since(Instant::now()).max(Duration::from_millis(50)));
            }
        }
        if let Some(rx) = self.picture_dialog.take() {
            match self.dialog_answer(ctx, &rx, Pick::Picture) {
                None => self.picture_dialog = Some(rx),
                Some(Some(p)) => self.insert_picture_file(&p, None),
                Some(None) => {}
            }
        }
        if let Some(rx) = self.pdf_dialog.take() {
            match self.dialog_answer(ctx, &rx, Pick::Pdf) {
                None => self.pdf_dialog = Some(rx),
                Some(Some(p)) => self.import_pdf(ctx, &p),
                Some(None) => {}
            }
        }
        self.settings_dialogs(ctx);
        if let Some((rx, note)) = &self.dialog {
            let note = *note;
            match rx.try_recv() {
                Ok((Some(p), _)) => {
                    self.dialog = None;
                    self.status.clear();
                    if note { self.open_note(ctx, p) } else { self.open_folder(ctx, p) }
                }
                // Back empty almost at once: nobody was asked (the desktop's portal has no file
                // chooser, as on many Sway/Hyprland setups). Use the built-in browser.
                Ok((None, took)) if took < Duration::from_millis(700) => {
                    self.dialog = None;
                    self.status = "The desktop file dialog is not available (xdg-desktop-portal has no file chooser here), so the built-in browser opened.".into();
                    self.browser = Some(Browser::at(crate::platform::dialog_start(crate::platform::home(), &self.root)));
                }
                Ok((None, _)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.dialog = None; // cancelled
                    self.status.clear();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if debug() {
            ctx.input(|i| {
                for e in &i.events {
                    match e {
                        egui::Event::Key { key, pressed: true, modifiers, .. } => eprintln!("onecoat: key {key:?} {modifiers:?}"),
                        egui::Event::MouseWheel { unit, delta, modifiers, .. } => eprintln!("onecoat: wheel {unit:?} {delta:?} {modifiers:?}"),
                        _ => {}
                    }
                }
            });
        }
        // Ctrl+Shift+O and Ctrl+O (changeable).
        let (open_note, open_vault) = (self.settings.binding(Action::OpenNote), self.settings.binding(Action::OpenVault));
        if ctx.input_mut(|i| crate::keyseq::take(&mut i.events, &open_note)) {
            self.ask(true);
        } else if ctx.input_mut(|i| crate::keyseq::take(&mut i.events, &open_vault)) {
            self.ask(false);
        }
        // A folder or a note dropped onto the window opens; a picture goes onto the page.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        let drop_at = ctx.input(|i| i.pointer.hover_pos());
        for p in dropped {
            if crate::editor::is_picture(&p) {
                self.insert_picture_file(&p, drop_at);
            } else if p.is_dir() {
                self.open_folder(ctx, p);
                break;
            } else if crate::library::is_note(&p) {
                self.open_note(ctx, p);
                break;
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                self.import_pdf(ctx, &p);
                break;
            } else {
                self.status = format!("{} is not a folder, an .xnote file or a picture", p.display());
            }
        }
        self.export_news();
        self.palette_close_keys(ctx);
        self.color_keys(ctx);
        self.colon_key(ctx);
        self.other_page_keys(ctx);
        self.pane_keys(ctx);
        self.list_keys(ctx);
        self.flow_check();
        self.flow_keys(ctx);
        self.shortcuts(ctx);
        if let Some(p) = self.pending_select.take() {
            self.select(ctx, p);
        }
        self.edit_keys(ctx);
        let quit = self.settings.binding(Action::Quit);
        if ctx.input_mut(|i| crate::keyseq::take(&mut i.events, &quit)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Manual saving: closing with unsaved edits asks first.
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close && self.ask_before_leaving(Pending::Close) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.apply_settings();
        self.top_bar(ui);
        self.search_bar(ui);
        self.rail(ui);
        if self.find.is_some() {
            self.find_panel(ui);
        } else if self.sidebar && self.split.is_none() {
            self.folders(ui);
            self.pages(ui);
        }
        self.sync_bar(ui);
        self.conflict_panel(ui);
        self.canvas(ui);
        self.heading_rename(ctx);
        self.typing_box(ctx);
        self.browser_window(ctx);
        self.new_marker_window(ctx);
        self.settings_window(ctx);
        self.metrics_chart_window(ctx);
        self.share_window(ctx);
        self.twin_window(ctx);
        self.help_window(ctx);
        self.notice_box(ctx);
        self.palette_ui(ctx);
        self.ask_ui(ctx);
        self.walk_ui(ctx);
        self.customize_window(ctx);
        self.reminder(ctx);
        self.pending_dialog(ctx);
        self.screenshot(ctx);
        if debug() {
            let t = ctx.input(|i| i.time);
            let last_cpu = frame.info().cpu_usage.unwrap_or(0.0) * 1000.0;
            eprintln!("onecoat: frame t={t:.3} ui={:.2}ms prev_cpu={last_cpu:.2}ms y={:.1} zoom={:.3}", frame_start.elapsed().as_secs_f64() * 1000.0, self.view.offset[1], self.view.zoom);
        }
    }

    /// Closing the window writes what is unsaved (smart sync; manual saving asked before).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.commit_typing();
        self.mark_view();
        self.save_now();
        self.with_parked(|app| {
            app.commit_typing();
            app.mark_view();
            app.save_now();
        });
        self.gpu.destroy();
    }
}

impl App {
    /// The top bar, laid out as OneNote's: a row of tabs (File, Draw, Insert, View) and under it
    /// the ribbon of the tab chosen, its commands as icon buttons. Undo and Redo lead every ribbon.
    /// Only what works is offered; hovering a button names it and its shortcut.
    fn top_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let bar = Color32::from_rgb(0xf3, 0xf2, 0xf1);
        egui::Panel::top("tabs").exact_size(34.0).frame(egui::Frame::new().fill(bar).inner_margin(egui::Margin { left: 12, right: 12, top: 4, bottom: 0 })).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(egui::RichText::new("OneCoat").strong().color(ACCENT).size(15.0));
                ui.add_space(10.0);
                // File opens its menu but looks like the tabs beside it, as in OneNote.
                let file = egui::RichText::new(self.tr("File", "Datei")).size(14.0).color(Color32::from_gray(70));
                let w = &mut ui.visuals_mut().widgets;
                (w.inactive.weak_bg_fill, w.inactive.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
                w.hovered.weak_bg_fill = Color32::from_black_alpha(10);
                w.hovered.bg_stroke = Stroke::NONE;
                ui.spacing_mut().button_padding = Vec2::new(11.0, 5.0);
                let file_menu = ui.menu_button(file, |ui| {
                    if helpui::mark("file.open_vault", ui.button("Open vault…    Ctrl+O")).clicked() {
                        self.count("open_vault", false);
                        ui.close();
                        self.ask(false);
                    }
                    if helpui::mark("file.open_note", ui.button("Open note…    Ctrl+Shift+O")).clicked() {
                        self.count("open_note", false);
                        ui.close();
                        self.ask(true);
                    }
                    if ui.button("Browse for a vault or note…").on_hover_text("The built-in browser (works without a desktop file dialog, e.g. without xdg-desktop-portal)").clicked() {
                        self.count("open_vault", false);
                        ui.close();
                        self.browser = Some(Browser::at(crate::platform::dialog_start(crate::platform::home(), &self.root)));
                    }
                    let recent: Vec<PathBuf> = self.recent.folders.iter().filter(|f| f.is_dir() && **f != self.root).cloned().collect();
                    ui.add_enabled_ui(!recent.is_empty(), |ui| {
                        ui.menu_button("Open recent", |ui| {
                            for f in recent {
                                if ui.button(f.display().to_string()).clicked() {
                                    self.count("open_recent", false);
                                    ui.close();
                                    self.open_folder(ctx, f);
                                }
                            }
                        });
                    });
                    let export = format!("{}    {}", self.tr("Export as PDF…", "Als PDF exportieren…"), self.settings.binding(Action::ExportPdf).label());
                    if helpui::mark("file.export_pdf", ui.add_enabled(self.open.is_some(), egui::Button::new(export))).on_hover_text(self.tr("The open note as a PDF in Downloads, its text selectable", "Die offene Notiz als PDF in Downloads, ihr Text auswählbar")).clicked() {
                        ui.close();
                        self.export_pdf(ctx, None);
                    }
                    if helpui::mark("file.settings", ui.button(format!("Settings…    {}", self.settings.binding(Action::Settings).label()))).clicked() {
                        self.count("settings", false);
                        ui.close();
                        self.open_settings(None);
                    }
                    if helpui::mark("file.palette", ui.button(format!("Search settings…    {}", self.settings.binding(Action::Palette).label()))).clicked() {
                        self.count("palette", false);
                        ui.close();
                        self.toggle_palette();
                    }
                    if ui.button(format!("{}    {}", self.tr("Help: ask a question…", "Hilfe: eine Frage stellen…"), self.settings.binding(Action::Help).label())).clicked() {
                        self.count("help", false);
                        ui.close();
                        self.toggle_ask();
                    }
                    if helpui::mark("file.help_pages", ui.button(self.tr("Help pages", "Hilfeseiten"))).clicked() {
                        self.count("help_pages", false);
                        ui.close();
                        self.help_open = true;
                    }
                    ui.separator();
                    if ui.button("Quit    Ctrl+Q").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                self.file_menu_id = Some(file_menu.response.id);
                helpui::mark("top.file", file_menu.response);
                ui.add_space(4.0);
                for (r, en, de) in [(Ribbon::Draw, "Draw", "Zeichnen"), (Ribbon::Insert, "Insert", "Einfügen"), (Ribbon::View, "View", "Ansicht"), (Ribbon::NewHere, "New here", "Neu hier")] {
                    let name = match r {
                        Ribbon::Draw => "tab.draw",
                        Ribbon::Insert => "tab.insert",
                        Ribbon::View => "tab.view",
                        Ribbon::NewHere => "tab.newhere",
                    };
                    if helpui::mark(name, ribbon_tab(ui, self.tr(en, de), self.ribbon == r)).clicked() {
                        self.ribbon = r;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Sharing the vault, at the far right as in OneNote (INTENTIONS 76).
                    if self.watch.is_some() {
                        self.share_button(ui);
                        ui.add_space(14.0);
                    }
                    match &self.watch {
                        Some(w) => {
                            let live = if w.events { "Live" } else { "Live (polling)" };
                            let how = if self.settings.smart_sync { "" } else { " · manual saving" };
                            let r = ui
                                .add(egui::Label::new(egui::RichText::new(format!("{live} · updated {}{how}", self.refreshed)).color(Color32::from_rgb(16, 124, 16))).sense(Sense::click()))
                                .on_hover_text(format!("{}\nRight-click: sync settings", self.root.display()));
                            let r = helpui::mark("top.live", r);
                            r.context_menu(|ui| {
                                let mut smart = self.settings.smart_sync;
                                if helpui::mark("live.smart", ui.checkbox(&mut smart, "Smart sync")).on_hover_text("Save on its own and merge what other devices change. Off: save with Ctrl+S, over what the file holds").changed() {
                                    self.set_smart(smart);
                                    ui.close();
                                }
                                if ui.button(format!("Settings…    {}", self.settings.binding(Action::Settings).label())).clicked() {
                                    self.count("settings", false);
                                    self.open_settings(None);
                                    ui.close();
                                }
                            });
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, Color32::from_rgb(16, 160, 16));
                        }
                        None => {
                            ui.label(egui::RichText::new("No vault open").color(Color32::from_gray(110)));
                        }
                    }
                    if let Some(s) = self.open.as_ref() {
                        ui.add_space(14.0);
                        let (text, c) = if s.session.dirty() { ("Unsaved", Color32::from_gray(120)) } else { ("Saved", Color32::from_rgb(16, 124, 16)) };
                        let r = ui.label(egui::RichText::new(text).size(12.0).color(c));
                        if !self.settings.smart_sync {
                            r.on_hover_text(format!("Manual saving: {} writes the note", self.settings.binding(Action::Save).label()));
                        }
                        ui.add_space(6.0);
                        self.writer_avatar(ui);
                    }
                });
            });
        });
        egui::Panel::top("ribbon").exact_size(RIBBON_H).frame(egui::Frame::new().fill(bar).inner_margin(egui::Margin { left: 10, right: 12, top: 4, bottom: 6 })).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let has_note = self.open.is_some();
                let can_undo = self.open.as_ref().is_some_and(|s| s.session.can_undo()) || !self.lib_undo.is_empty();
                let can_redo = self.open.as_ref().is_some_and(|s| s.session.can_redo()) || !self.lib_redo.is_empty();
                if self.icon_button(ui, Icon::Undo, false, can_undo, None, format!("Undo ({})", self.settings.binding(Action::Undo).label())).clicked() {
                    self.count("undo", false);
                    self.undo_redo(true);
                }
                if self.icon_button(ui, Icon::Redo, false, can_redo, None, format!("Redo ({})", self.settings.binding(Action::Redo).label())).clicked() {
                    self.count("redo", false);
                    self.undo_redo(false);
                }
                ribbon_gap(ui);
                match self.ribbon {
                    Ribbon::Draw => {
                        let tools = [
                            (Tool::Text, Icon::Text, "Type: click to write a text box, or click into one to change it", Action::Text),
                            (Tool::Lasso, Icon::Lasso, "Lasso select: draw a loop round items to select them", Action::Lasso),
                            (Tool::Hand, Icon::Hand, "Hand: scroll by dragging; click an item to select it, drag the selection to move it", Action::Hand),
                            (Tool::Erase, Icon::Eraser, "Stroke eraser: wipe over strokes to remove them whole (pictures and text stay)", Action::Eraser),
                        ];
                        for (t, icon, tip, key) in tools {
                            let tip = format!("{tip} ({})", self.settings.binding(key).label());
                            if helpui::mark(format!("draw.{}", key.id()), self.icon_button(ui, icon, self.tool == t, has_note, None, tip)).clicked() {
                                self.count(key.id(), false);
                                self.commit_typing();
                                self.tool = t;
                            }
                        }
                        ribbon_gap(ui);
                        let pens = [
                            (Kind::Pen, Icon::Pen, "Speed fountain pen: thinner where you write fast (xnotes' Speed pen)", Action::Pen),
                            (Kind::Pencil, Icon::Pencil, "Pencil: grey graphite on the paper's grain", Action::Pencil),
                            (Kind::Highlighter, Icon::Highlighter, "Highlighter", Action::Highlighter),
                        ];
                        ui.add_space(PEN_GAP);
                        for (k, icon, tip, key) in pens {
                            let b = self.brushes[k as usize];
                            let tip = format!("{tip} ({})", self.settings.binding(key).label());
                            if helpui::mark(format!("draw.{}", key.id()), self.pen_button(ui, icon, self.tool == Tool::Draw(k), has_note, swatch_color(k, [b.rgba[0], b.rgba[1], b.rgba[2]]), tip)).clicked() {
                                self.count(key.id(), false);
                                self.commit_typing();
                                self.tool = Tool::Draw(k);
                            }
                        }
                        if let Tool::Draw(kind) = self.tool {
                            ui.add_space(4.0);
                            self.brush_menu(ui, kind);
                        }
                        if self.sel.is_some() {
                            ribbon_gap(ui);
                            if self.icon_button(ui, Icon::Trash, false, true, None, "Delete the selection (Delete)".into()).clicked() {
                                self.count("delete_selection", false);
                                self.delete_selection();
                            }
                        }
                    }
                    Ribbon::Insert => {
                        let tip = format!("Insert a picture from a file ({}). You can also paste one (Ctrl+V) or drop a file onto the page", self.settings.binding(Action::InsertPicture).label());
                        if helpui::mark("insert.picture", self.labelled_button(ui, Icon::Picture, self.tr("Picture", "Bild"), has_note, tip)).clicked() {
                            self.count("insert_picture", false);
                            self.ask_picture();
                        }
                        let paged = has_note && !self.open.as_ref().is_some_and(|s| s.note.canvas);
                        if paged {
                            ribbon_gap(ui);
                            let tip = format!("Insert an empty page after the one in view ({})", self.settings.binding(Action::InsertPage).label());
                            if helpui::mark("insert.page", self.labelled_button(ui, Icon::NewPage, self.tr("New page", "Neue Seite"), true, tip)).clicked() {
                                self.count("insert_page", false);
                                self.insert_page();
                            }
                            let tip = format!("Delete the page in view ({}); Undo brings it back", self.settings.binding(Action::DeletePage).label());
                            if helpui::mark("insert.delete_page", self.labelled_button(ui, Icon::DeletePage, self.tr("Delete page", "Seite löschen"), true, tip)).clicked() {
                                self.count("delete_page", false);
                                self.delete_page();
                            }
                        }
                    }
                    Ribbon::View => {
                        let mid = [self.canvas_rect.width() / 2.0, 0.0]; // Firefox: zoom keeps the top
                        if helpui::mark("view.zoom_out", self.icon_button(ui, Icon::ZoomOut, false, has_note, None, "Zoom out (Ctrl −)".into())).clicked() {
                            self.count("zoom_out", false);
                            self.view.zoom_step(-1, mid);
                        }
                        let pct = egui::Button::new(egui::RichText::new(format!("{:.0} %", self.view.zoom * 100.0)).size(13.0)).frame(false).min_size(Vec2::new(54.0, 32.0));
                        if helpui::mark("view.zoom_reset", ui.add_enabled(has_note, pct).on_hover_text("Back to 100 % (Ctrl 0)")).clicked() {
                            self.count("zoom_reset", false);
                            self.view.zoom_reset(mid);
                        }
                        let tip = self.tr("The page in view fills the width (Ctrl+Shift+Plus)", "Die Seite im Blick füllt die Breite (Strg+Umschalt+Plus)");
                        if helpui::mark("view.fit_width", self.icon_button(ui, Icon::FitWidth, false, has_note, None, tip.into())).clicked() {
                            self.count("fit_width", false);
                            if let Some(l) = self.page_layout() {
                                let a = self.canvas_rect;
                                let (z, o) = crate::pagefit::fit_width(&l, self.view.rest(), [a.width(), a.height()]);
                                self.view.fly_to(z, o);
                            }
                        }
                        if helpui::mark("view.zoom_in", self.icon_button(ui, Icon::ZoomIn, false, has_note, None, "Zoom in (Ctrl +, Ctrl+wheel)".into())).clicked() {
                            self.count("zoom_in", false);
                            self.view.zoom_step(1, mid);
                        }
                        ribbon_gap(ui);
                        let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                        if helpui::mark("view.fullscreen", self.icon_button(ui, Icon::Fullscreen, full, true, None, format!("Full screen ({})", self.settings.binding(Action::Fullscreen).label()))).clicked() {
                            self.count("fullscreen", false);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
                        }
                        if helpui::mark("view.sidebar", self.icon_button(ui, Icon::Sidebar, self.sidebar, true, None, format!("Show or hide the folder and note lists ({})", self.settings.binding(Action::ToggleSidebar).label()))).clicked() {
                            self.count("toggle_sidebar", false);
                            self.toggle_sidebar();
                        }
                        ribbon_gap(ui);
                        self.desks_menu(ui, ctx);
                    }
                    Ribbon::NewHere => self.new_here_ribbon(ui, ctx),
                }
            });
        });
    }

    /// A ribbon button: [icon] on a square that shades on hover and stays shaded while [on]
    /// (the tool in use). [bar]: a colour strip under the icon (a pen's colour, as OneNote shows it).
    fn icon_button(&mut self, ui: &mut egui::Ui, icon: Icon, on: bool, enabled: bool, bar: Option<Color32>, tip: String) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 32.0), if enabled { Sense::click() } else { Sense::hover() });
        self.paint_icon(ui, rect, icon, on, enabled, &resp, bar, Vec2::ZERO);
        resp.on_hover_text(tip)
    }

    /// A pen, the pencil or the highlighter: tall, as big as the toolbar allows, in the colour it
    /// draws in (INTENTIONS 108). The picture is drawn from its SVG at this size, so it is sharp.
    fn pen_button(&mut self, ui: &mut egui::Ui, icon: Icon, on: bool, enabled: bool, ink: Color32, tip: String) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(PEN_W, PEN_H), if enabled { Sense::click() } else { Sense::hover() });
        let p = ui.painter();
        if enabled && resp.hovered() && !on {
            p.rect_filled(rect, 4.0, Color32::from_black_alpha(if resp.is_pointer_button_down_on() { 26 } else { 14 }));
        }
        // Drawing tools keep black outlines, in use or not (INTENTIONS 117): the lowered pen shows it.
        let line = Color32::from_gray(20);
        // The SVG is square with the pen upright in its middle third: a square as tall as the button.
        // The pen in use is lowered onto the page and has just drawn a short stroke (the owner's
        // sketches, INTENTIONS 114); it stays inside the ribbon.
        // Resting pens sit higher, so the one in use sinks and its stroke stays inside the ribbon.
        let at = Rect::from_center_size(rect.center() + Vec2::new(0.0, if on { PEN_DOWN - PEN_LIFT } else { -PEN_LIFT }), Vec2::splat(PEN_H));
        if on {
            let painter = ui.painter().clone();
            let u = |x: f32, y: f32| at.min + Vec2::new(x, y) * (PEN_H / 24.0);
            let (pts, width, color) = match icon {
                Icon::Highlighter => ([u(-2.5, 21.4), u(1.0, 21.0), u(4.0, 21.3), u(7.5, 21.0)], 7.0, ink.gamma_multiply(0.7)),
                Icon::Pencil => ([u(5.5, 22.0), u(7.0, 20.6), u(9.0, 23.6), u(12.0, 22.4)], 1.4, ink.gamma_multiply(0.8)),
                _ => ([u(5.0, 22.6), u(7.0, 20.8), u(9.0, 24.0), u(12.0, 22.2)], 1.8, ink),
            };
            if icon == Icon::Pencil {
                // Drawn by the pencil itself, so it looks like a pencil line (INTENTIONS 170).
                let scale = PEN_H / 24.0 * ui.ctx().pixels_per_point();
                let key = ([ink.r(), ink.g(), ink.b()], scale.to_bits());
                if self.pencil_icon.as_ref().map(|(k, _, _)| *k) != Some(key) {
                    self.pencil_icon = crate::penicon::pencil_stroke(key.0, scale).map(|s| {
                        let pixels: Vec<Color32> = s.rgba.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
                        let tex = ui.ctx().load_texture("pencil-icon-stroke", egui::ColorImage::new([s.width, s.height], pixels), egui::TextureOptions::LINEAR);
                        let r = Rect::from_min_size(Pos2::new(s.x0, s.y0), Vec2::new(s.width as f32, s.height as f32) / s.scale);
                        (key, tex, r)
                    });
                }
                if let Some((_, tex, r)) = &self.pencil_icon {
                    let place = Rect::from_min_max(u(r.min.x, r.min.y), u(r.max.x, r.max.y));
                    painter.image(tex.id(), place, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
            } else {
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(pts, false, Color32::TRANSPARENT, Stroke::new(width, color)));
            }
            self.draw_icon_on(&painter, ui.ctx(), at, icon, line, ink, enabled);
        } else {
            self.draw_icon(ui, at, icon, line, ink, enabled);
        }
        // The pencil wears its lead's grade on its body (6B, HB, 2H, 4H), as real pencils do.
        if icon == Icon::Pencil {
            if let Some(grade) = pencil_grade([ink.r(), ink.g(), ink.b()]) {
                let c = at.min + Vec2::new(12.0, 6.7) * (PEN_H / 24.0);
                // Small and white between the two edge lines, along the pencil (reading upwards), as
                // printed on a real pencil.
                let galley = ui.painter().layout_no_wrap(grade.to_string(), FontId::proportional(9.0), Color32::WHITE);
                let size = galley.size();
                // Rotated a quarter turn back: the galley's top left goes to the bottom left of the text.
                let pos = c + Vec2::new(-size.y / 2.0, size.x / 2.0);
                ui.painter().add(egui::epaint::TextShape::new(pos, galley, Color32::WHITE).with_angle(-std::f32::consts::FRAC_PI_2));
            }
        }
        resp.on_hover_text(tip)
    }

    /// A ribbon button with a word beside its icon (OneNote's Insert tab).
    fn labelled_button(&mut self, ui: &mut egui::Ui, icon: Icon, label: &str, enabled: bool, tip: String) -> egui::Response {
        let font = FontId::proportional(13.0);
        let w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), Color32::BLACK).size().x);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0 + w + 8.0, 32.0), if enabled { Sense::click() } else { Sense::hover() });
        self.paint_icon(ui, rect, icon, false, enabled, &resp, None, Vec2::new(-(w + 8.0) / 2.0, 0.0));
        let c = if enabled { Color32::from_gray(50) } else { Color32::from_gray(165) };
        ui.painter().text(Pos2::new(rect.min.x + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, label, font, c);
        resp.on_hover_text(tip)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_icon(&mut self, ui: &egui::Ui, rect: Rect, icon: Icon, on: bool, enabled: bool, resp: &egui::Response, ink: Option<Color32>, shift: Vec2) {
        let p = ui.painter();
        if on {
            p.rect_filled(rect, 4.0, Color32::from_rgb(0xdc, 0xd9, 0xe6));
            p.rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_rgb(0xb9, 0xa6, 0xcc)), StrokeKind::Inside);
        } else if enabled && resp.hovered() {
            p.rect_filled(rect, 4.0, Color32::from_black_alpha(if resp.is_pointer_button_down_on() { 26 } else { 14 }));
        }
        let line = if on { Color32::from_rgb(0x4b, 0x10, 0x6c) } else { Color32::from_gray(60) };
        // The pens show the colour they draw in, in the icon itself (as OneNote's).
        let at = Rect::from_center_size(rect.center() + shift, Vec2::splat(20.0));
        self.draw_icon(ui, at, icon, line, ink.unwrap_or(Color32::BLACK), enabled);
    }

    /// [icon] drawn into [at] with the line colour [line] and the drawing colour [ink]; faded
    /// when not [enabled].
    fn draw_icon(&mut self, ui: &egui::Ui, at: Rect, icon: Icon, line: Color32, ink: Color32, enabled: bool) {
        let painter = ui.painter().clone();
        self.draw_icon_on(&painter, ui.ctx(), at, icon, line, ink, enabled);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_icon_on(&mut self, painter: &egui::Painter, ctx: &egui::Context, at: Rect, icon: Icon, line: Color32, ink: Color32, enabled: bool) {
        let px = (at.width() * ctx.pixels_per_point()).round().max(8.0) as u32;
        let (line, ink) = ([line.r(), line.g(), line.b()], [ink.r(), ink.g(), ink.b()]);
        if self.icon_tex.len() > 400 {
            self.icon_tex.clear();
        }
        let svgs = &self.icon_svgs;
        let tex = self.icon_tex.entry((icon, px, line, ink)).or_insert_with(|| {
            let svg = svgs.get(&icon).cloned().unwrap_or_else(|| crate::icons::default_svg(icon));
            let drawn = crate::icons::render(&svg, px, line, ink).unwrap_or_else(|| vec![[0; 4]; (px * px) as usize]);
            let pixels: Vec<Color32> = drawn.iter().map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3])).collect();
            ctx.load_texture(format!("icon-{icon:?}-{px}"), egui::ColorImage::new([px as usize, px as usize], pixels), egui::TextureOptions::LINEAR)
        });
        let fade = if enabled { Color32::WHITE } else { Color32::from_rgba_premultiplied(100, 100, 100, 100) };
        painter.image(tex.id(), at, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), fade);
    }

    fn folders(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::left("folders").default_size(230.0).frame(egui::Frame::new().fill(LIST_BG)).show(root, |ui| {
            ui.add_space(6.0);
            let add = helpui::mark("folders.add", add_row(ui, self.tr("Add folder", "Ordner hinzufügen")));
            if add.on_hover_text(format!("{} ({})", self.tr("A new folder in the vault (OneNote: a section)", "Ein neuer Ordner im Tresor (OneNote: ein Abschnitt)"), self.settings.binding(Action::NewFolder).label())).clicked() {
                self.count("new_folder", false);
                self.new_folder();
            }
            ui.add_space(4.0);
            self.list_rect = ui.max_rect();
            egui::ScrollArea::vertical().show(ui, |ui| {
                // The vault's own notes, outside every folder, show as "Quick notes" (as in
                // OneNote); the row is left out while there are none and folders exist.
                let quick = self.tr("Quick notes", "Schnellnotizen").to_string();
                // Folders in the order they were dragged into (INTENTIONS 84).
                let (display, root) = (&self.display, &self.root);
                let order = |f: &Folder| {
                    let names: Vec<String> = f.children.iter().map(|c| c.name.clone()).collect();
                    display.arrange_folders(&crate::noteorder::DisplayOrder::key(root, &f.path), &names)
                };
                let rows: Vec<FolderRow> = crate::library::rows_ordered(&self.lib, &order)
                    .into_iter()
                    .filter(|r| r.depth > 0 || !r.folder.notes.is_empty() || r.folder.children.is_empty() || self.folder == r.folder.path)
                    .map(|r| {
                        let f = r.folder;
                        (r.depth, if r.depth == 0 { quick.clone() } else { f.name.clone() }, f.path.clone(), r.color, self.listed(&f.path).into_iter().next(), r.sub)
                    })
                    .collect();
                let clip = self.clipboard_notes();
                let mut picked: Option<(PathBuf, Option<PathBuf>)> = None;
                let mut help_marked = false;
                // Where each folder row is, for dragging folders.
                let mut placed: Vec<(PathBuf, Rect)> = vec![];
                let mut move_up: Option<(PathBuf, Option<[u8; 4]>)> = None;
                for (depth, name, path, col, first, sub) in rows {
                    let sel = path == self.folder;
                    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), if depth > 0 { Sense::click_and_drag() } else { Sense::click() });
                    placed.push((path.clone(), rect));
                    if depth > 0 && resp.drag_started() {
                        self.folder_drag = Some(path.clone());
                    }
                    // The help shows folder steps on the first folder that is not the shown one.
                    if depth > 0 && !sel && !help_marked {
                        help_marked = true;
                        resp = helpui::mark("folders.row", resp);
                    }
                    // Being renamed: no shade behind the name field, as in OneNote (INTENTIONS 86).
                    let in_rename = self.renaming.as_ref().is_some_and(|r| r.path == path && !r.heading);
                    if in_rename {
                    } else if sel {
                        ui.painter().rect_filled(rect, 0.0, if self.folder_focus { LIST_FOCUSED } else { LIST_SHOWN });
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, LIST_HOVER);
                    }
                    let bar = col.map(color).unwrap_or(Color32::from_gray(180));
                    let indent = 14.0 + 14.0 * depth.saturating_sub(1) as f32;
                    if sub {
                        // A subfolder (made by another client): its colour mark tilted 30° and
                        // indented with its name (INTENTIONS 60).
                        ui.painter().add(folder_mark(Pos2::new(rect.min.x + indent - 9.0, rect.center().y), bar, 30f32.to_radians()));
                    } else {
                        ui.painter().rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 6.0), Vec2::new(4.0, 20.0)), 2.0, bar);
                    }
                    if self.renaming.as_ref().is_some_and(|r| r.path == path) {
                        self.rename_box(ui, Rect::from_min_max(rect.min + Vec2::new(indent - 4.0, 6.0), rect.max - Vec2::new(10.0, 6.0)));
                        continue;
                    }
                    // Only the name: the notes it holds show in the list beside it (INTENTIONS 56).
                    let ink = if self.folder_drag.as_ref() == Some(&path) { Color32::from_gray(150) } else { LIST_TEXT };
                    ui.painter().text(rect.left_center() + Vec2::new(indent, 0.0), egui::Align2::LEFT_CENTER, &name, FontId::proportional(14.0), ink);
                    if depth == 0 && !clip.0.is_empty() {
                        resp.context_menu(|ui| {
                            if ui.button(self.paste_label(clip.0.len())).clicked() {
                                self.count("paste_notes", false);
                                self.paste_notes(ctx, &clip.0, clip.1, &path);
                                ui.close();
                            }
                        });
                    }
                    // The opened folder itself is not renamed from here: it is where the library starts.
                    if depth > 0 {
                        if resp.double_clicked() {
                            self.start_rename(path.clone(), true, &name);
                        }
                        resp.context_menu(|ui| {
                            if helpui::mark("folder.rename", ui.button(self.tr("Rename…", "Umbenennen…"))).clicked() {
                                self.count("rename_folder", false);
                                self.start_rename(path.clone(), true, &name);
                                ui.close();
                            }
                            if sub && helpui::mark("folder.top", ui.button(self.tr("Move to the vault's top level", "Auf die oberste Ebene des Tresors"))).clicked() {
                                self.count("folder_to_top", false);
                                move_up = Some((path.clone(), col));
                                ui.close();
                            }
                            if sub {
                                ui.add_enabled(false, egui::Button::new(self.tr("Colour: the folder's above", "Farbe: die des Ordners darüber")))
                                    .on_disabled_hover_text(self.tr("A subfolder has the colour of the folder it is in", "Ein Unterordner hat die Farbe des Ordners, in dem er liegt"));
                            } else {
                            let colour = ui.menu_button(self.tr("Colour", "Farbe"), |ui| {
                                for (c, en, de) in FOLDER_COLORS {
                                    if swatch_row(ui, color(c), self.tr(en, de), col == Some(c)).clicked() {
                                        self.count("folder_colour", false);
                                        self.color_folder(&path, Some(c));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.selectable_label(col.is_none(), self.tr("No colour", "Keine Farbe")).clicked() {
                                    self.count("folder_colour", false);
                                    self.color_folder(&path, None);
                                    ui.close();
                                }
                            });
                            helpui::mark("folder.colour", colour.response);
                            }
                            if !clip.0.is_empty() && helpui::mark("folder.paste", ui.button(self.paste_label(clip.0.len()))).clicked() {
                                self.count("paste_notes", false);
                                self.paste_notes(ctx, &clip.0, clip.1, &path);
                                ui.close();
                            }
                            ui.separator();
                            if helpui::mark("folder.delete", ui.button(self.tr("Delete", "Löschen"))).clicked() {
                                self.count("delete_folder", false);
                                self.trash_paths(vec![path.clone()]);
                                ui.close();
                            }
                        });
                    }
                    if resp.hovered() {
                        if let Some(n) = &first {
                            self.pointed_at(ctx, n);
                        }
                    }
                    if resp.clicked() {
                        self.count("show_folder", false);
                        picked = Some((path.clone(), first));
                        self.list_focus = true; // Ctrl+V right after pastes into this subfolder
                        self.folder_focus = true; // j k browse the folders (INTENTIONS 85)
                    }
                }
                self.drag_folders(ui, &placed);
                if let Some((p, col)) = move_up {
                    self.move_folder_up(&p, col);
                }
                if let Some((folder, note)) = picked {
                    self.picks.clear();
                    self.folder = folder;
                    if let Some(n) = note {
                        self.select(ctx, n);
                    }
                }
            });
        });
    }

    /// Which parts of the notes list's own arrangement are switched on (INTENTIONS 66).
    fn note_features(&self) -> crate::noteorder::Features {
        crate::noteorder::Features { order: self.settings.note_order, subnotes: self.settings.subnotes }
    }

    /// The notes of [folder] in the list's order, folded subnotes too.
    fn listed(&self, folder: &Path) -> Vec<PathBuf> {
        let Some(f) = self.lib.find(folder) else { return vec![] };
        let key = crate::noteorder::DisplayOrder::key(&self.root, folder);
        self.display.arrange(&key, &f.notes, self.note_features()).iter().map(|r| f.notes[r.note].path.clone()).collect()
    }

    /// Write `.onecoat/note-display-order.json`.
    /// Dragging a folder: a line where it would go among the folders beside it; let go, it goes
    /// there. Only the order changes: a folder is never put into another (INTENTIONS 84).
    fn drag_folders(&mut self, ui: &egui::Ui, placed: &[(PathBuf, Rect)]) {
        let Some(from_path) = self.folder_drag.clone() else { return };
        let released = ui.input(|i| i.pointer.any_released() || !i.pointer.any_down());
        let Some(p) = ui.ctx().pointer_interact_pos() else {
            if released {
                self.folder_drag = None;
            }
            return;
        };
        let parent = from_path.parent().map(Path::to_path_buf).unwrap_or_default();
        // The folders beside it, as shown, each with the rows it covers (its subfolders too).
        let mut sibs: Vec<(PathBuf, Rect)> = vec![];
        for (path, r) in placed {
            if path.parent() == Some(parent.as_path()) {
                sibs.push((path.clone(), *r));
            } else if let Some(last) = sibs.last_mut().filter(|(s, _)| path.starts_with(s)) {
                last.1 = last.1.union(*r);
            }
        }
        let Some(from) = sibs.iter().position(|(s, _)| *s == from_path) else {
            self.folder_drag = None;
            return;
        };
        if !ui.clip_rect().expand(24.0).contains(p) {
            if released {
                self.folder_drag = None;
            }
            return;
        }
        let to = sibs.iter().position(|(_, r)| p.y < r.center().y).unwrap_or(sibs.len());
        let y = sibs.get(to).map(|(_, r)| r.top()).or_else(|| sibs.last().map(|(_, r)| r.bottom()));
        if let Some(y) = y {
            ui.painter().hline(ui.max_rect().left() + 8.0..=ui.max_rect().right() - 8.0, y, egui::Stroke::new(2.0, Color32::from_rgb(0x7a, 0x3e, 0xb8)));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if released {
            self.folder_drag = None;
            let key = crate::noteorder::DisplayOrder::key(&self.root, &parent);
            let names: Vec<String> = self.lib.find(&parent).map(|f| f.children.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
            let shown: Vec<String> = sibs.iter().map(|(s, _)| s.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
            // Positions as shown map to the order kept (the same, unless the vault changed).
            let order = self.display.arrange_folders(&key, &names);
            if order.iter().map(|&i| &names[i]).eq(shown.iter()) && self.display.drag_folder(&key, &names, from, to) {
                self.count("drag_folder", false);
                self.save_display();
            }
        }
    }

    /// Right-click → "Move to the vault's top level" on a subfolder: it goes to the top, right
    /// after the folder it was in, keeping the colour it showed (INTENTIONS 84).
    fn move_folder_up(&mut self, path: &Path, shown_color: Option<[u8; 4]>) {
        let top_names: Vec<String> = self.lib.children.iter().map(|c| c.name.clone()).collect();
        let Some(top_parent) = path.strip_prefix(&self.root).ok().and_then(|r| r.components().next()).map(|c| c.as_os_str().to_string_lossy().into_owned()) else { return };
        let follows_open = self.open.as_ref().is_some_and(|s| s.path.starts_with(path));
        if follows_open {
            self.commit_typing();
            self.save_now();
        }
        match crate::files::move_folder_to_top(path, &self.root) {
            Ok(new) => {
                let moved = |p: &Path| p.strip_prefix(path).ok().map(|rest| if rest.as_os_str().is_empty() { new.clone() } else { new.join(rest) });
                if let Some(p) = self.selected.as_deref().and_then(moved) {
                    self.selected = Some(p);
                }
                if let Some(p) = moved(&self.folder) {
                    self.folder = p;
                }
                if let Some(shown) = self.open.as_mut() {
                    if let Some(p) = moved(&shown.path) {
                        shown.session.moved(Box::new(FileStore::new(&p)));
                        shown.path = p;
                    }
                }
                let (old, now) = (crate::noteorder::DisplayOrder::key(&self.root, path), crate::noteorder::DisplayOrder::key(&self.root, &new));
                self.display.folder_renamed(&old, &now);
                self.display.folder_moved_up(&top_names, &top_parent, &now);
                self.save_display();
                if let Some(c) = shown_color {
                    let _ = crate::files::set_color(&new, Some(c));
                }
                self.lib = scan(&self.root);
                self.status.clear();
            }
            Err(e) => self.status = format!("Cannot move the folder: {e}"),
        }
    }

    fn save_display(&mut self) {
        match self.display.save_over(&self.display_base, &self.root) {
            Ok(saved) => {
                self.display = saved;
                self.display_base = self.display.clone();
            }
            Err(e) => self.status = format!("Cannot keep the order of the notes: {e}"),
        }
    }

    /// Rows [which] of the shown folder's notes list a level deeper (Tab), or higher.
    fn indent_notes(&mut self, which: &[usize], more: bool) {
        let notes = self.lib.find(&self.folder).map(|f| f.notes.clone()).unwrap_or_default();
        let key = crate::noteorder::DisplayOrder::key(&self.root, &self.folder);
        if self.display.indent(&key, &notes, self.settings.note_order, which, more, crate::noteorder::now_ms()) {
            self.save_display();
        }
    }

    /// The rows of the picked notes, in the list's order.
    fn picked_rows(&self) -> Vec<usize> {
        self.listed(&self.folder).iter().enumerate().filter(|(_, p)| self.picks.is_marked(p)).map(|(k, _)| k).collect()
    }

    /// After a click on row [at]: its subnotes are picked (or let go) with it.
    fn spread_pick(&mut self, at: usize) {
        if !self.settings.subnotes {
            return;
        }
        let notes = self.lib.find(&self.folder).map(|f| f.notes.clone()).unwrap_or_default();
        let key = crate::noteorder::DisplayOrder::key(&self.root, &self.folder);
        let rows = self.display.arrange(&key, &notes, self.note_features());
        let list: Vec<PathBuf> = rows.iter().map(|r| notes[r.note].path.clone()).collect();
        self.picks.spread(&list, at, crate::noteorder::subtree(&rows, at));
    }

    /// The sort button right of "Add note" (row [add]): a click picks how the folder's notes are
    /// listed, by name, as made, or as dragged (INTENTIONS 88).
    fn sort_button(&mut self, ui: &mut egui::Ui, add: Rect) {
        use crate::noteorder::Sort;
        let rect = Rect::from_min_size(Pos2::new(add.right(), add.top()), Vec2::new(SORT_W - 6.0, add.height()));
        let resp = helpui::mark("notes.sort", ui.interact(rect, ui.scope_id().with("note-sort"), Sense::click()));
        if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, LIST_HOVER);
        }
        self.draw_icon(ui, Rect::from_center_size(rect.center(), Vec2::splat(20.0)), Icon::Sort, Color32::from_gray(60), Color32::BLACK, true);
        let f = self.note_features();
        let key = crate::noteorder::DisplayOrder::key(&self.root, &self.folder);
        let now = self.display.sort_of(&key, f);
        let names = [
            (Sort::Name, self.tr("Alphabetical", "Alphabetisch")),
            (Sort::Created, self.tr("Date created", "Erstellungsdatum")),
            (Sort::Custom, self.tr("Custom order (as dragged)", "Eigene Reihenfolge (wie gezogen)")),
        ];
        let resp = resp.on_hover_text(self.tr("Sort the notes", "Notizen sortieren"));
        let mut picked = None;
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(200.0);
            for (s, name) in names {
                // Custom order needs dragging, which a profile can switch off.
                if s == Sort::Custom && !f.order {
                    continue;
                }
                if ui.add(egui::Button::selectable(now == s, name)).clicked() {
                    picked = Some(s);
                    ui.close();
                }
            }
        });
        if let Some(s) = picked {
            self.count("sort_notes", false);
            if s != now {
                self.display.set_sort(&key, s);
                self.save_display();
            }
        }
    }

    /// A button in the rail: an icon, marked by a bar and the accent colour while what it opens shows.
    fn rail_button(&mut self, ui: &mut egui::Ui, icon: Icon, active: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(14));
        }
        if active {
            ui.painter().rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 6.0), Vec2::new(3.0, rect.height() - 12.0)), 1.5, ACCENT);
        }
        let col = if active { ACCENT } else { Color32::from_gray(60) };
        self.draw_icon(ui, Rect::from_center_size(rect.center(), Vec2::splat(22.0)), icon, col, Color32::BLACK, true);
        resp
    }

    fn pages(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let notes = self.lib.find(&self.folder).map(|f| f.notes.clone()).unwrap_or_default();
        // Its width is the settings' (INTENTIONS 94): exactly that, so nothing else (a panel
        // opening beside it, a narrow window for a moment) can change it; its edge is dragged
        // by [notes_edge].
        let panel = egui::Panel::left("pages").exact_size(self.settings.notes_width).resizable(false)
           .frame(egui::Frame::new().fill(LIST_BG)).show(root, |ui| {
            ui.add_space(6.0);
            let add = helpui::mark("notes.add", add_row_w(ui, self.tr("Add note", "Notiz hinzufügen"), ui.available_width() - SORT_W));
            self.sort_button(ui, add.rect);
            let tip = format!(
                "{} {}. {} ({})",
                self.tr("A new note:", "Eine neue Notiz:"),
                self.settings.new_note.label(self.de()),
                self.tr("Right-click: the other kinds, or import a PDF", "Rechtsklick: die anderen Arten oder PDF importieren"),
                self.settings.binding(Action::NewNote).label()
            );
            add.context_menu(|ui| {
                if ui.button(self.tr("New note (A4 landscape)", "Neue Notiz (A4 quer)")).clicked() {
                    self.count("new_note", false);
                    ui.close();
                    self.new_note(ctx, true);
                }
                if helpui::mark("add.upright", ui.button(self.tr("New note (A4 upright)", "Neue Notiz (A4 hochkant)"))).clicked() {
                    self.count("new_note_upright", false);
                    ui.close();
                    self.new_note(ctx, false);
                }
                if helpui::mark("add.canvas", ui.button(self.tr("New canvas (no typed text)", "Neue Leinwand (ohne getippten Text)"))).clicked() {
                    self.count("new_canvas", false);
                    ui.close();
                    self.new_canvas(ctx);
                }
                if helpui::mark("add.import_pdf", ui.button(self.tr("Import PDF…", "PDF importieren…"))).clicked() {
                    self.count("import_pdf", false);
                    ui.close();
                    self.ask_pdf();
                }
            });
            if add.on_hover_text(tip).clicked() {
                self.count("new_note", false);
                self.new_default_note(ctx);
            }
            ui.add_space(4.0);
            if notes.is_empty() {
                ui.label(egui::RichText::new(format!("   {}", self.tr("No notes in this folder", "Keine Notizen in diesem Ordner"))).color(Color32::from_gray(110)));
            }
            // The list's own order and subnotes (INTENTIONS 66); entries of notes renamed or
            // deleted since are brought up to date first.
            let f = self.note_features();
            let key = crate::noteorder::DisplayOrder::key(&self.root, &self.folder);
            if self.display.tidy(&key, &notes, crate::noteorder::now_ms()) {
                self.save_display();
            }
            let rows = self.display.arrange(&key, &notes, f);
            let list: Vec<PathBuf> = rows.iter().map(|r| notes[r.note].path.clone()).collect();
            self.picks.keep(&list);
            let clip = self.clipboard_notes();
            let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
            let picked_rows: Vec<usize> = list.iter().enumerate().filter(|(_, p)| self.picks.is_marked(p)).map(|(k, _)| k).collect();
            let mut indent: Option<bool> = None;
            let mut split_to: Option<PathBuf> = None;
            let mut fold: Option<usize> = None;
            let mut spread: Option<usize> = None;
            let mut drop: Option<(usize, usize)> = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut placed: Vec<(usize, Rect)> = Vec::new();
                for (i, row) in rows.iter().enumerate() {
                    if row.hidden {
                        continue;
                    }
                    let n = &notes[row.note];
                    let marked = self.picks.is_marked(&n.path);
                    let shown = self.selected.as_ref() == Some(&n.path);
                    let sense = if f.order { Sense::click_and_drag() } else { Sense::click() };
                    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), sense);
                    // The help shows note steps on the shown note (else the first), and making a
                    // subnote on the second.
                    if i == 0 || shown {
                        resp = helpui::mark("notes.row", resp);
                    }
                    if i == 1 {
                        resp = helpui::mark("notes.second", resp);
                    }
                    placed.push((i, rect));
                    if (marked || shown) && !self.renaming.as_ref().is_some_and(|r| r.path == n.path && !r.heading) {
                        // Picked or shown: OneNote's grey, a little darker while the list has the
                        // keyboard; no bar before it, which would make it look like a folder.
                        ui.painter().rect_filled(rect, 0.0, if marked && self.list_focus && !self.folder_focus { LIST_FOCUSED } else { LIST_SHOWN });
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, LIST_HOVER);
                    }
                    let inset = 18.0 * row.level as f32;
                    let text_x = rect.left() + 14.0 + inset + if f.subnotes { 14.0 } else { 0.0 };
                    if self.renaming.as_ref().is_some_and(|r| r.path == n.path && !r.heading) {
                        self.rename_box(ui, Rect::from_min_max(Pos2::new(text_x - 4.0, rect.top() + 6.0), rect.max - Vec2::new(10.0, 6.0)));
                        continue;
                    }
                    if f.subnotes && row.parent {
                        // A triangle that folds the subnotes away, as in OneNote.
                        let c = Pos2::new(rect.left() + 13.0 + inset, rect.center().y);
                        let hit = ui.interact(Rect::from_center_size(c, Vec2::splat(18.0)), ui.scope_id().with(("note-fold", i)), Sense::click());
                        let col = if hit.hovered() { Color32::from_gray(40) } else { Color32::from_gray(110) };
                        let pts = if row.collapsed {
                            vec![c + Vec2::new(-3.0, -5.0), c + Vec2::new(4.0, 0.0), c + Vec2::new(-3.0, 5.0)]
                        } else {
                            vec![c + Vec2::new(-5.0, -3.0), c + Vec2::new(5.0, -3.0), c + Vec2::new(0.0, 4.0)]
                        };
                        ui.painter().add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
                        let tip = if row.collapsed { self.tr("Show the subnotes", "Unterseiten zeigen") } else { self.tr("Fold the subnotes away", "Unterseiten einklappen") };
                        if hit.on_hover_text(tip).clicked() {
                            self.count("fold_subnotes", false);
                            fold = Some(i);
                        }
                    }
                    let dragged = self.note_drag == Some(i);
                    let ink = if dragged { Color32::from_gray(150) } else { LIST_TEXT };
                    ui.painter().text(Pos2::new(text_x, rect.center().y), egui::Align2::LEFT_CENTER, &n.title, FontId::proportional(14.0), ink);
                    if let Some(side) = self.split_marks.side_of(&n.path) {
                        split_mark_icon(ui.painter(), Pos2::new(rect.right() - 26.0, rect.center().y), side);
                    }
                    if f.order && resp.drag_started() {
                        self.note_drag = Some(i);
                    }
                    if resp.double_clicked() && !ctrl && !shift {
                        self.start_rename(n.path.clone(), false, &n.title);
                    }
                    if resp.secondary_clicked() {
                        self.list_focus = true;
                        if !marked {
                            self.picks.click(&list, i, crate::notepick::How::Only);
                            spread = Some(i);
                        }
                    }
                    let picked = self.picks.marked.clone();
                    let (can_in, can_out) = (f.subnotes && i > 0, f.subnotes && (row.level > 0 || picked_rows.iter().any(|&k| rows[k].level > 0)));
                    resp.context_menu(|ui| {
                        let many = picked.len() > 1;
                        if !many && helpui::mark("note.rename", ui.button(self.tr("Rename…", "Umbenennen…"))).clicked() {
                            self.count("rename_note", false);
                            self.start_rename(n.path.clone(), false, &n.title);
                            ui.close();
                        }
                        if !many && helpui::mark("note.export_pdf", ui.button(self.tr("Export as PDF…", "Als PDF exportieren…"))).clicked() {
                            self.export_pdf(ctx, Some(n.path.clone()));
                            ui.close();
                        }
                        let k = if many { format!(" ({})", picked.len()) } else { String::new() };
                        if helpui::mark("note.copy", ui.button(format!("{}{k}    Ctrl+C", self.tr("Copy", "Kopieren")))).clicked() {
                            self.count("copy_notes", false);
                            self.copy_notes(ctx, false);
                            ui.close();
                        }
                        if helpui::mark("note.cut", ui.button(format!("{}{k}    Ctrl+X", self.tr("Cut", "Ausschneiden")))).clicked() {
                            self.count("cut_notes", false);
                            self.copy_notes(ctx, true);
                            ui.close();
                        }
                        if !clip.0.is_empty() && ui.button(format!("{}    Ctrl+V", self.paste_label(clip.0.len()))).clicked() {
                            self.count("paste_notes", false);
                            let here = self.folder.clone();
                            self.paste_notes(ctx, &clip.0, clip.1, &here);
                            ui.close();
                        }
                        if !many && helpui::mark("note.split", ui.button(format!("{}    v", self.tr("Split vertical left: open beside", "Links daneben öffnen")))).on_hover_text(self.tr("Opens this note on the left beside the one shown; :q closes it again", "Öffnet diese Notiz links neben der gezeigten; :q schließt sie wieder")).clicked() {
                            split_to = Some(n.path.clone());
                            ui.close();
                        }
                        if can_in || can_out {
                            ui.separator();
                        }
                        if can_in && helpui::mark("note.subnote", ui.button(format!("{}    Tab", self.tr("Make subnote", "Zur Unterseite machen")))).clicked() {
                            self.count("make_subnote", false);
                            indent = Some(true);
                            ui.close();
                        }
                        if can_out && ui.button(format!("{}    {}", self.tr("Make it less of a subnote", "Eine Ebene höher"), self.tr("Shift+Tab", "Umschalt+Tab"))).clicked() {
                            self.count("less_subnote", false);
                            indent = Some(false);
                            ui.close();
                        }
                        ui.separator();
                        if helpui::mark("note.delete", ui.button(format!("{}{k}    {}", self.tr("Delete", "Löschen"), self.tr("Del", "Entf")))).clicked() {
                            self.count("delete_notes", false);
                            self.delete_picked();
                            ui.close();
                        }
                    });
                    let hint = match (f.order, f.subnotes) {
                        (true, true) => self.tr("Double-click to rename. Ctrl+click or Shift+click picks several. Drag to sort; Tab makes a subnote.", "Doppelklick: umbenennen. Strg+Klick oder Umschalt+Klick wählt mehrere. Ziehen zum Sortieren; Tab macht eine Unterseite."),
                        (true, false) => self.tr("Double-click to rename. Ctrl+click or Shift+click picks several. Drag to sort.", "Doppelklick: umbenennen. Strg+Klick oder Umschalt+Klick wählt mehrere. Ziehen zum Sortieren."),
                        (false, true) => self.tr("Double-click to rename. Ctrl+click or Shift+click picks several. Tab makes a subnote.", "Doppelklick: umbenennen. Strg+Klick oder Umschalt+Klick wählt mehrere. Tab macht eine Unterseite."),
                        (false, false) => self.tr("Double-click to rename. Ctrl+click or Shift+click picks several.", "Doppelklick: umbenennen. Strg+Klick oder Umschalt+Klick wählt mehrere."),
                    };
                    if resp.hovered() {
                        self.pointed_at(ctx, &n.path);
                    }
                    if resp.on_hover_text(format!("{}\n{hint}", n.path.display())).clicked() {
                        self.count("show_note", false);
                        self.list_focus = true;
                        let how = crate::notepick::How::from(ctrl, shift);
                        self.picks.click(&list, i, how);
                        if how != crate::notepick::How::Range {
                            spread = Some(i);
                        }
                        if how == crate::notepick::How::Only {
                            self.select(ctx, n.path.clone());
                        }
                    }
                }
                // Dragging a note: a line where it would go; let go, it goes there (with its
                // subnotes).
                if let (Some(from), Some(p)) = (self.note_drag, ui.ctx().pointer_interact_pos()) {
                    // Let go outside the list: nothing moves.
                    if !ui.clip_rect().expand(24.0).contains(p) {
                        if ui.input(|i| i.pointer.any_released()) {
                            self.note_drag = None;
                        }
                        return;
                    }
                    let to = placed.iter().find(|(_, r)| p.y < r.center().y).map(|(k, _)| *k).unwrap_or(rows.len());
                    let y = placed.iter().find(|(k, _)| *k == to).map(|(_, r)| r.top()).or_else(|| placed.last().map(|(_, r)| r.bottom()));
                    if let Some(y) = y {
                        let x = placed.iter().find(|(k, _)| *k == to).map_or(0.0, |(k, _)| 18.0 * rows[*k].level as f32);
                        ui.painter().hline(ui.max_rect().left() + 8.0 + x..=ui.max_rect().right() - 8.0, y, egui::Stroke::new(2.0, Color32::from_rgb(0x7a, 0x3e, 0xb8)));
                    }
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if ui.input(|i| i.pointer.any_released()) {
                        drop = Some((from, to));
                    }
                } else if self.note_drag.is_some() && ui.input(|i| !i.pointer.any_down()) {
                    self.note_drag = None;
                }
            });
            if let Some(i) = spread {
                self.spread_pick(i);
            }
            if let Some(i) = fold {
                if self.display.toggle_collapsed(&key, &notes, f.order, i, crate::noteorder::now_ms()) {
                    self.save_display();
                }
            }
            if let Some(p) = split_to {
                self.count("split_open", false);
                self.open_beside(ctx, p);
            }
            if let Some(more) = indent {
                let which = self.picked_rows();
                self.indent_notes(&which, more);
            }
            if let Some((from, to)) = drop {
                self.note_drag = None;
                self.count("drag_note", false);
                if self.display.drag(&key, &notes, f, from, to, crate::noteorder::now_ms()) {
                    self.save_display();
                }
            }
            self.list_rect = self.list_rect.union(ui.max_rect());
        });
        self.notes_edge(ctx, panel.response.rect);
    }

    /// The right edge of the notes list [list]: dragged, it sets the list's width, kept in the
    /// settings when let go (INTENTIONS 94).
    fn notes_edge(&mut self, ctx: &egui::Context, list: Rect) {
        let edge = Rect::from_min_max(Pos2::new(list.right() - 3.0, list.top()), Pos2::new(list.right() + 3.0, list.bottom()));
        let mut drag = 0.0;
        let mut done = false;
        egui::Area::new(egui::Id::unique("notes-edge")).fixed_pos(edge.min).order(egui::Order::Background).show(ctx, |ui| {
            let r = ui.interact(edge, ui.scope_id().with("drag"), Sense::drag());
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                ui.painter().line_segment([Pos2::new(list.right(), list.top()), Pos2::new(list.right(), list.bottom())], Stroke::new(2.0, Color32::from_gray(170)));
            }
            drag = r.drag_delta().x;
            done = r.drag_stopped();
        });
        if drag != 0.0 {
            let r = crate::settings::NOTES_WIDTH_RANGE;
            self.settings.notes_width = (self.settings.notes_width + drag).clamp(*r.start(), *r.end());
        }
        if done {
            self.count("notes_width", false);
            self.save_settings();
        }
    }

    /// The notes on the clipboard (copied here or in a file manager), and whether they were cut
    /// here (moved when pasted).
    fn clipboard_notes(&self) -> (Vec<PathBuf>, bool) {
        match &self.note_clip {
            Some((text, cut)) => (crate::notepick::from_clipboard(text), *cut),
            None => (vec![], false),
        }
    }

    fn paste_label(&self, n: usize) -> String {
        match (n, self.settings.language == crate::when::Language::German) {
            (1, false) => "Paste the note here".into(),
            (1, true) => "Notiz hier einfügen".into(),
            (n, false) => format!("Paste the {n} notes here"),
            (n, true) => format!("Die {n} Notizen hier einfügen"),
        }
    }

    /// Ctrl+C / Ctrl+X in the notes list: the picked notes onto the clipboard, as `file://` lines.
    fn copy_notes(&mut self, ctx: &egui::Context, cut: bool) {
        if self.picks.marked.is_empty() {
            return;
        }
        let text = crate::notepick::to_clipboard(&self.picks.marked);
        ctx.copy_text(text.clone());
        let n = self.picks.marked.len();
        self.note_clip = Some((text, cut));
        self.status = match (cut, self.settings.language == crate::when::Language::German) {
            (false, false) => format!("{n} note{} copied: choose a folder and press Ctrl+V", if n == 1 { "" } else { "s" }),
            (false, true) => format!("{n} {} kopiert: Ordner wählen und Strg+V drücken", if n == 1 { "Notiz" } else { "Notizen" }),
            (true, false) => format!("{n} note{} cut: choose a folder and press Ctrl+V to move {}", if n == 1 { "" } else { "s" }, if n == 1 { "it" } else { "them" }),
            (true, true) => format!("{n} {} ausgeschnitten: Ordner wählen und mit Strg+V verschieben", if n == 1 { "Notiz" } else { "Notizen" }),
        };
    }

    /// Copy (or move, [cut]) the notes [paths] into the subfolder [dir]; they end up picked.
    fn paste_notes(&mut self, ctx: &egui::Context, paths: &[PathBuf], cut: bool, dir: &Path) {
        let mut made = Vec::new();
        let mut problem = None;
        for p in paths {
            let r = if cut {
                let shown = self.open.as_ref().is_some_and(|s| &s.path == p);
                if shown {
                    self.commit_typing();
                    self.save_now(); // the note is written before it moves
                }
                let r = crate::files::move_note(p, dir);
                if let (Ok(new), true) = (&r, shown) {
                    if let Some(s) = self.open.as_mut() {
                        s.session.moved(Box::new(FileStore::new(new)));
                        s.path = new.clone();
                    }
                    self.selected = Some(new.clone());
                }
                r
            } else {
                crate::files::copy_note(p, dir)
            };
            match r {
                Ok(n) => made.push(n),
                Err(e) => problem = Some(e),
            }
        }
        if cut {
            self.note_clip = None; // moved: pasting again has nothing left to move
        }
        self.lib = scan(&self.root);
        self.finder.update(&self.root);
        self.folder = dir.to_path_buf();
        self.picks.clear();
        let n = made.len();
        if let Some(first) = made.first().cloned() {
            let list: Vec<PathBuf> = self.listed(dir);
            for (i, p) in list.iter().enumerate() {
                if made.contains(p) {
                    self.picks.click(&list, i, crate::notepick::How::Toggle);
                }
            }
            self.list_focus = true;
            if !made.iter().any(|m| self.selected.as_ref() == Some(m)) {
                self.select(ctx, first);
            }
        }
        self.status = match problem {
            Some(e) => format!("Cannot paste: {e}"),
            None => match (cut, self.settings.language == crate::when::Language::German) {
                (false, false) => format!("{n} note{} pasted", if n == 1 { "" } else { "s" }),
                (false, true) => format!("{n} {} eingefügt", if n == 1 { "Notiz" } else { "Notizen" }),
                (true, false) => format!("{n} note{} moved", if n == 1 { "" } else { "s" }),
                (true, true) => format!("{n} {} verschoben", if n == 1 { "Notiz" } else { "Notizen" }),
            },
        };
    }

    /// Delete for the picked notes (Ctrl+Z brings them back).
    fn delete_picked(&mut self) {
        let picked = self.picks.marked.clone();
        let Some(first) = picked.first().cloned() else { return };
        let _ = first;
        self.trash_paths(picked);
    }

    /// The notes list's keys, while it was clicked last: arrows (with Shift or Ctrl to pick
    /// several), Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V, Delete and F2.
    fn list_keys(&mut self, ctx: &egui::Context) {
        // A press anywhere else gives the keys back to the note.
        if ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !self.list_rect.contains(p)) {
            self.list_focus = false;
        }
        let cmds = std::mem::take(&mut self.list_cmds);
        if !self.list_focus || self.folder_focus || !self.sidebar || self.find.is_some() || ctx.memory(|m| m.focused().is_some()) || self.renaming.is_some() {
            return;
        }
        let notes = self.lib.find(&self.folder).map(|f| f.notes.clone()).unwrap_or_default();
        let key = crate::noteorder::DisplayOrder::key(&self.root, &self.folder);
        let rows = self.display.arrange(&key, &notes, self.note_features());
        let list: Vec<PathBuf> = rows.iter().map(|r| notes[r.note].path.clone()).collect();
        // The arrows step over folded subnotes.
        let seen: Vec<PathBuf> = rows.iter().filter(|r| !r.hidden).map(|r| notes[r.note].path.clone()).collect();
        // Tab and Shift+Tab: the picked notes a level deeper or higher, as in OneNote.
        let mut split_to: Option<PathBuf> = None;
        let mut split_pair: Option<(PathBuf, PathBuf)> = None;
        let mut indent: Option<bool> = None;
        if self.settings.subnotes {
            let (ind, out) = (self.settings.binding(Action::ListIndent), self.settings.binding(Action::ListOutdent));
            for (b, deeper) in [(out, false), (ind, true)] {
                if crate::keyseq::take(&mut self.tabs, &b) || ctx.input_mut(|i| crate::keyseq::take(&mut i.events, &b)) {
                    indent = Some(deeper);
                }
            }
            // The release of a Tab taken above.
            self.tabs.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Tab, pressed: false, .. }));
        }
        use egui::{Key, Modifiers as M};
        let mut steps: Vec<(isize, crate::notepick::How)> = Vec::new();
        let (mut all, mut delete, mut rename) = (false, false, false);
        let mut new_note = false;
        let (all_b, delete_b) = (self.settings.binding(Action::ListAll), self.settings.binding(Action::ListDelete));
        let mut clip: Vec<egui::Event> = Vec::new();
        ctx.input_mut(|i| {
            // With Shift or Ctrl first: a key asked for without Shift also takes Shift+key.
            for (m, how) in [(M::SHIFT, crate::notepick::How::Range), (M::COMMAND, crate::notepick::How::Toggle), (M::NONE, crate::notepick::How::Only)] {
                if i.consume_key(m, Key::ArrowDown) {
                    steps.push((1, how));
                }
                if i.consume_key(m, Key::ArrowUp) {
                    steps.push((-1, how));
                }
            }
            all = crate::keyseq::take(&mut i.events, &all_b);
            delete = crate::keyseq::take(&mut i.events, &delete_b);
            // Copy, cut and paste are the list's, not the note's.
            i.events.retain(|e| {
                let mine = matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_));
                if mine {
                    clip.push(e.clone());
                }
                !mine
            });
        });
        // The lists' shortcuts ([crate::panes::live_actions]).
        for c in cmds {
            match c {
                crate::panes::ListCmd::Down => steps.push((1, crate::notepick::How::Only)),
                crate::panes::ListCmd::Up => steps.push((-1, crate::notepick::How::Only)),
                crate::panes::ListCmd::In if self.settings.subnotes => indent = Some(true),
                crate::panes::ListCmd::Out if self.settings.subnotes => indent = Some(false),
                crate::panes::ListCmd::Rename => rename = true,
                crate::panes::ListCmd::New => new_note = true,
                crate::panes::ListCmd::Split => {
                    let cursor = self.picks.cursor.clone().or_else(|| self.selected.clone());
                    match self.split_marks.pair(cursor.as_deref()) {
                        Some(pair) => split_pair = Some(pair),
                        None => split_to = self.selected.clone().or_else(|| self.picks.marked.first().cloned()),
                    }
                }
                crate::panes::ListCmd::MarkSplit => {
                    if let Some(c) = self.picks.cursor.clone().or_else(|| self.selected.clone()) {
                        self.count("split_mark", true);
                        self.split_marks.toggle(c);
                    }
                }
                crate::panes::ListCmd::MarkSelect => {
                    if let Some(i) = self.picks.cursor.as_ref().and_then(|c| list.iter().position(|x| x == c)) {
                        self.picks.click(&list, i, crate::notepick::How::Toggle);
                    }
                }
                crate::panes::ListCmd::SelectDown => steps.push((1, crate::notepick::How::Range)),
                crate::panes::ListCmd::SelectUp => steps.push((-1, crate::notepick::How::Range)),
                _ => {}
            }
        }
        for (d, how) in steps {
            if let Some(p) = self.picks.step(&seen, d, how) {
                if how == crate::notepick::How::Only {
                    if let Some(at) = list.iter().position(|x| *x == p) {
                        self.spread_pick(at);
                    }
                    self.select(ctx, p);
                }
            }
        }
        if let Some(p) = split_to {
            self.count("split_open", true);
            self.open_beside(ctx, p);
        }
        if let Some((l, r)) = split_pair {
            self.count("split_open", true);
            self.split_marks = Default::default();
            self.open_pair(ctx, l, r);
        }
        if let Some(more) = indent {
            let which = self.picked_rows();
            self.indent_notes(&which, more);
        }
        if all {
            for i in 0..list.len() {
                if !self.picks.is_marked(&list[i]) {
                    self.picks.click(&list, i, crate::notepick::How::Toggle);
                }
            }
        }
        for e in clip {
            match e {
                egui::Event::Copy => {
                    self.count("copy_notes", true);
                    self.copy_notes(ctx, false)
                }
                egui::Event::Cut => {
                    self.count("cut_notes", true);
                    self.copy_notes(ctx, true)
                }
                egui::Event::Paste(text) => {
                    self.count("paste_notes", true);
                    let paths = crate::notepick::from_clipboard(&text);
                    if paths.is_empty() {
                        self.status = self.tr("Nothing to paste here: copy notes first (Ctrl+C in the notes list)", "Hier gibt es nichts einzufügen: zuerst Notizen kopieren (Strg+C in der Notizliste)").into();
                    } else {
                        // Cut here (not in a file manager): moved, else copied.
                        let cut = self.note_clip.as_ref().is_some_and(|(t, c)| *c && *t == text);
                        let here = self.folder.clone();
                        self.paste_notes(ctx, &paths, cut, &here);
                    }
                }
                _ => {}
            }
        }
        if delete {
            self.delete_picked();
        }
        if new_note {
            self.count("new_note", true);
            self.new_default_note(ctx);
            return;
        }
        if rename && self.picks.marked.len() == 1 {
            let p = self.picks.marked[0].clone();
            let t = crate::library::title_of(&p.file_name().unwrap_or_default().to_string_lossy());
            self.start_rename(p, false, &t);
        }
    }

    /// A note's name edited in the title above its content, as in OneNote: no box, the name at
    /// its place and size, selected in grey, the line under it kept (INTENTIONS 87).
    fn heading_rename(&mut self, ctx: &egui::Context) {
        let Some(tr) = self.title_rect else { return };
        let Some(r) = self.renaming.as_ref() else { return };
        // Waits for the note to open; the title shown must be this note's.
        if !r.heading || !self.open.as_ref().is_some_and(|s| s.path == r.path) {
            return;
        }
        let (rect, size) = heading_field(tr, self.view.zoom);
        egui::Area::new(egui::Id::unique("heading-rename")).fixed_pos(rect.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let v = &mut ui.style_mut().visuals;
            v.selection.bg_fill = HEADING_SELECTED;
            v.selection.stroke = Stroke::new(1.0, Color32::from_gray(40));
            v.text_cursor.stroke = Stroke::new(1.5, Color32::from_gray(40));
            self.rename_edit(ui, rect, size, false, Color32::from_gray(40));
        });
    }

    fn color_folder(&mut self, path: &Path, c: Option<[u8; 4]>) {
        match crate::files::set_color(path, c) {
            Ok(()) => self.lib = scan(&self.root),
            Err(e) => self.status = e,
        }
    }

    /// Delete from the lists: the notes or subfolders [all] go to the desktop's trash at once (no
    /// question: Ctrl+Z puts them back, see [undo_delete]).
    fn trash_paths(&mut self, all: Vec<PathBuf>) {
        if all.is_empty() {
            return;
        }
        // The note shown goes too: its unsaved edits are written first, then it is closed, so
        // nothing writes it back after it is gone.
        if self.open.as_ref().is_some_and(|s| all.iter().any(|p| s.path.starts_with(p))) {
            self.leave_note();
            self.open = None;
            self.selected = None;
        }
        let mut done = Vec::new();
        let mut problem = None;
        for p in &all {
            match crate::files::trash_undoable(p) {
                Ok(t) => done.push(t),
                Err(e) => problem = Some(e),
            }
        }
        if let Some(gone) = all.iter().find(|p| self.folder.starts_with(p)) {
            self.folder = gone.parent().map(Path::to_path_buf).unwrap_or_else(|| self.root.clone());
        }
        let n = done.len();
        if n > 0 {
            self.lib_undo.push((Instant::now(), done));
            self.lib_redo.clear();
        }
        self.lib = scan(&self.root);
        self.finder.update(&self.root);
        self.picks.clear();
        let undo = self.settings.binding(Action::Undo).label();
        self.status = match problem {
            Some(e) => e,
            None => format!("{n} {} ({undo} {})", self.tr("moved to the trash", "in den Papierkorb verschoben"), self.tr("brings it back", "holt es zurück")),
        };
    }

    /// Ctrl+Z after a delete in the lists: what was deleted comes back from the trash.
    fn undo_delete(&mut self) {
        let Some((_, items)) = self.lib_undo.pop() else { return };
        let mut back = Vec::new();
        let mut problem = None;
        for t in items.iter().rev() {
            match crate::files::restore(t) {
                Ok(p) => back.push(p),
                Err(e) => problem = Some(e),
            }
        }
        back.reverse();
        self.lib = scan(&self.root);
        self.finder.update(&self.root);
        if let Some(first) = back.first().cloned() {
            self.lib_redo.push((Instant::now(), back.clone()));
            self.picks.clear();
            if first.is_dir() {
                self.folder = first;
            } else {
                self.folder = first.parent().map(Path::to_path_buf).unwrap_or_else(|| self.root.clone());
                let list: Vec<PathBuf> = self.listed(&self.folder);
                for (i, p) in list.iter().enumerate() {
                    if back.contains(p) {
                        self.picks.click(&list, i, crate::notepick::How::Toggle);
                    }
                }
                self.selected = None;
                self.pending_select = Some(first);
            }
        }
        self.status = problem.unwrap_or_else(|| self.tr("Brought back from the trash", "Aus dem Papierkorb zurückgeholt").into());
    }

    /// Ctrl+Y after [undo_delete]: deleted again.
    fn redo_delete(&mut self) {
        let Some((_, paths)) = self.lib_redo.pop() else { return };
        let redo = std::mem::take(&mut self.lib_redo);
        self.trash_paths(paths);
        self.lib_redo = redo;
    }

    /// A folder is renamed in its list row; a note, as in OneNote, in the title above its
    /// content: it opens if it isn't open, the page scrolls up to the title, and the notes list
    /// stays as it was (INTENTIONS 87).
    fn start_rename(&mut self, path: PathBuf, folder: bool, name: &str) {
        let heading = renames_in_heading(folder);
        if heading {
            if self.open.as_ref().is_some_and(|s| s.path == path) {
                self.view.to_start();
            } else if self.selected.as_ref() != Some(&path) {
                self.pending_select = Some(path.clone());
            }
        }
        self.renaming = Some(Renaming { path, folder, heading, text: name.to_string(), focus: true });
    }

    /// The name being edited, in place of its row: Enter renames, Escape leaves it as it was.
    /// The name field in the folder and notes lists, as OneNote's for a section: a plain white
    /// box with square corners and a thin grey line, the name in it at its place in the row,
    /// selected in light blue (INTENTIONS 86).
    fn rename_box(&mut self, ui: &mut egui::Ui, rect: Rect) {
        ui.painter().rect(rect, 0.0, Color32::WHITE, Stroke::new(1.0, RENAME_LINE), egui::StrokeKind::Inside);
        ui.scope(|ui| {
            let v = &mut ui.style_mut().visuals;
            v.selection.bg_fill = RENAME_SELECTED;
            v.selection.stroke = Stroke::new(1.0, LIST_TEXT);
            v.text_cursor.stroke = Stroke::new(1.0, LIST_TEXT);
            v.extreme_bg_color = Color32::WHITE;
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
                w.bg_stroke = Stroke::NONE;
                w.corner_radius = egui::CornerRadius::ZERO;
            }
            v.widgets.inactive.bg_stroke = Stroke::NONE;
            self.rename_edit(ui, rect.shrink2(Vec2::new(3.0, 1.0)), 14.0, false, LIST_TEXT);
        });
    }

    fn rename_edit(&mut self, ui: &mut egui::Ui, rect: Rect, size: f32, frame: bool, ink: Color32) {
        let Some(r) = self.renaming.as_mut() else { return };
        let edit = egui::TextEdit::singleline(&mut r.text).font(FontId::proportional(size)).text_color(ink);
        let edit = if frame { edit } else { edit.frame(egui::Frame::NONE).margin(egui::Margin::symmetric(0, 0)) };
        let resp = ui.put(rect, edit);
        // Not in the frame of a click elsewhere (a double-click on a notes row renames in the
        // title): egui would take the focus away again at once.
        let clicking = ui.input(|i| i.pointer.any_pressed() || i.pointer.any_released());
        if r.focus && clicking {
            ui.ctx().request_repaint();
        } else if std::mem::take(&mut r.focus) {
            resp.request_focus();
            // Select the whole name, ready to be typed over.
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), resp.id) {
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(r.text.chars().count()));
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), resp.id);
            }
        }
        if resp.lost_focus() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.renaming = None;
            } else {
                self.commit_rename();
            }
        }
    }

    fn commit_rename(&mut self) {
        let Some(r) = self.renaming.take() else { return };
        if r.heading {
            self.count("rename_heading", false);
        }
        let follows_open = self.open.as_ref().is_some_and(|s| s.path == r.path || (r.folder && s.path.starts_with(&r.path)));
        if follows_open {
            self.commit_typing();
            self.save_now(); // the note is written before it moves
        }
        let result = if r.folder { crate::files::rename_folder(&r.path, &r.text) } else { crate::files::rename_note(&r.path, &r.text) };
        match result {
            Ok(new) => {
                let moved = |p: &Path| p.strip_prefix(&r.path).ok().map(|rest| if rest.as_os_str().is_empty() { new.clone() } else { new.join(rest) });
                if let Some(p) = self.selected.as_deref().and_then(moved) {
                    self.selected = Some(p);
                }
                if let Some(p) = moved(&self.folder) {
                    self.folder = p;
                }
                if !r.folder {
                    self.picks.moved(&r.path, &new);
                }
                // The notes list's order and subnotes follow the new name.
                let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let parent = |p: &Path| p.parent().map(Path::to_path_buf).unwrap_or_default();
                if r.folder {
                    let (old, now) = (crate::noteorder::DisplayOrder::key(&self.root, &r.path), crate::noteorder::DisplayOrder::key(&self.root, &new));
                    self.display.folder_renamed(&old, &now);
                } else {
                    self.display.renamed(&crate::noteorder::DisplayOrder::key(&self.root, &parent(&r.path)), &name(&r.path), &name(&new));
                }
                self.save_display();
                if let Some(shown) = self.open.as_mut() {
                    if let Some(p) = moved(&shown.path) {
                        shown.session.moved(Box::new(FileStore::new(&p)));
                        shown.path = p;
                    }
                }
                self.lib = scan(&self.root);
                // The search shows the new name (and opens the note where it is now).
                self.finder.update(&self.root);
                self.status.clear();
            }
            Err(e) => self.status = format!("Cannot rename: {e}"),
        }
    }

    fn canvas(&mut self, root: &mut egui::Ui) {
        // Infos and warnings ("3 notes pasted", "Cannot rename: …") only in debug mode
        // (Settings → Debug, or ONECOAT_DEBUG=1); otherwise the result is seen in the window itself.
        let status = if debug() { self.status.clone() } else { String::new() };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0xe6, 0xe6, 0xe6))).show(root, |ui| {
            if !status.is_empty() {
                // Confirmations in green, everything else is a problem to see to.
                let bad = ["Cannot", "is gone", "being updated", "could not", "changed elsewhere", "is not a", "not available"].iter().any(|w| status.contains(w));
                let good = !bad;
                ui.label(egui::RichText::new(format!("  {status}")).color(if good { Color32::from_rgb(0x1e, 0x7a, 0x34) } else { Color32::from_rgb(0xa4, 0x26, 0x2c) }));
            }
            if self.split.is_some() {
                self.canvas_split(ui);
            } else {
                self.canvas_body(ui);
            }
        });
    }

    /// One note in the content pane's [ui] (both of them, one after the other, when split).
    pub(super) fn canvas_body(&mut self, ui: &mut egui::Ui) {
        {
            let Some(shown) = self.open.as_ref() else {
                ui.centered_and_justified(|ui| ui.label(egui::RichText::new(if self.watch.is_none() { "Open your OneCoat vault, the folder with your notes and folders: File → Open vault, or Ctrl+O." } else if self.lib.count() == 0 { "No .xnote files in this vault yet.\nThis view updates as soon as one arrives." } else { if self.opening.is_some() { "Opening…" } else { "Pick a page on the left." } }).size(16.0).color(Color32::from_gray(90))));
                return;
            };
            // Everything on the canvas scales with the zoom, so zooming about a point is exact.
            let z = self.view.zoom;
            let s = BASE * z;
            let canvas = shown.note.canvas;
            if canvas {
                let o = shown.note.pages.first().map_or([0.0; 2], |p| p.origin);
                if o != shown.canvas_origin {
                    let d = [((shown.canvas_origin[0] - o[0]) as f32) * s, ((shown.canvas_origin[1] - o[1]) as f32) * s];
                    self.view.shift(d);
                    if let Some(sh) = self.open.as_mut() {
                        sh.canvas_origin = o;
                    }
                }
            }
            if let Some(shown) = self.open.as_mut() {
                read_pdf_links(shown, ui.ctx());
            }
            let Some(shown) = self.open.as_ref() else { return };
            let ppp = ui.ctx().pixels_per_point();
            let (header, margin, gap) = (96.0 * z, 40.0 * z, PAGE_GAP * z);
            let cw = shown.note.pages.iter().map(|p| (p.width + p.insets[0] + p.insets[2]) as f32).fold(0.0, f32::max) * s + 2.0 * margin;
            let ch = header + shown.note.pages.iter().map(|p| (p.height + p.insets[1] + p.insets[3]) as f32 * s + gap).sum::<f32>() + 40.0 * z;
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
            let area = resp.rect;
            self.canvas_rect = area;
            // A link under the pointer, followed with a click (Hand) or Ctrl+click (INTENTIONS 127).
            let over_link = ui.ctx().pointer_hover_pos().filter(|p| area.contains(*p)).filter(|_| self.tool == Tool::Hand || ui.input(|i| i.modifiers.command)).and_then(|p| self.link_at(p)).is_some();
            // Back where it was left (INTENTIONS 128).
            if self.resume_at.as_ref().is_some_and(|p| *p == shown.path) && area.width() > 0.0 {
                self.resume_at = None;
                if let Some(i) = shown.session.bookmark(crate::sync::merge::RECENT_BOOKMARKS[0]).filter(|&i| i > 0 && i < shown.note.pages.len()) {
                    self.scroll_to_page(i, false);
                }
            }
            let Some(shown) = self.open.as_ref() else { return };
            // A new upright note: zoomed in until its page fills the width (INTENTIONS 120).
            if self.fit_new.is_some() && area.width() > 0.0 && (self.fit_new.as_ref() == Some(&shown.path) || std::fs::canonicalize(&shown.path).ok() == self.fit_new) {
                self.fit_new = None;
                if let Some(l) = self.page_layout() {
                    let (z, o) = crate::pagefit::fill_width(&l, 0, [area.width(), area.height()]);
                    self.view.fly_to(z, o);
                }
            }
            // A desk was loaded: as Ctrl+Shift+Plus, after the jump back to its last place (INTENTIONS 160).
            if crate::desks::fit_due(self.fit_desk.as_deref(), &shown.path, area.width()) && self.resume_at.is_none() {
                self.fit_desk = None;
                if let Some(l) = self.page_layout() {
                    let (z, o) = crate::pagefit::fit_width(&l, self.view.rest(), [area.width(), area.height()]);
                    self.view.fly_to(z, o);
                }
            }
            // Editing: selecting, moving, resizing, typing. Decides whether a drag scrolls.
            let passive = self.passive;
            let pan = if passive {
                // The note beside: a click or a drag on it gives it the keys.
                if resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
                    self.want_swap = true;
                }
                true
            } else {
                let pan = self.edit_input(&resp, ui);
                self.selection_menu(&resp);
                self.flow_menu(&resp);
                pan
            };
            // Over a selected picture's handle or while resizing it: the resize arrows; over the
            // selection or moving it: the move cross.
            let edit_cursor = match &self.gesture {
                Some(Gesture::Resize { corner, .. }) => Some(Self::resize_cursor(*corner)),
                Some(Gesture::Move { .. }) => Some(egui::CursorIcon::Move),
                Some(_) => None,
                None if matches!(self.tool, Tool::Draw(_) | Tool::Erase) => None,
                None => resp.hover_pos().and_then(|p| match self.handle_under(p) {
                    Some((_, corner, _)) => Some(Self::resize_cursor(corner)),
                    None => self.in_selection(p).then_some(egui::CursorIcon::Move),
                }),
            };
            let typing = ui.ctx().memory(|m| m.focused().is_some());
            // The zoom is moving: text is drawn scaled and no sharper renders are asked for yet.
            let zooming;
            {
                // Input: wheel and touchpad scroll, Ctrl+wheel and pinch zoom about the pointer,
                // dragging with a fling, and the page keys.
                let now = ui.input(|i| i.time);
                let fit_layout = self.page_layout();
                let view = &mut self.view;
                let log = &mut self.input_log;
                let logging = log.recording();
                let touchpad_zoom = self.settings.touchpad_zoom;
                if logging {
                    let moves: Vec<Pos2> = ui.input(|i| i.events.iter().filter_map(|e| if let egui::Event::PointerMoved(p) = e { Some(*p) } else { None }).collect());
                    for p in moves {
                        log.push(now, format!("pointer {:.1},{:.1}", p.x, p.y));
                    }
                    // Buttons (clicks, and touchpad taps the system turns into clicks) and touches,
                    // then what the page made of them.
                    let raw: Vec<String> = ui.input(|i| i.events.iter().filter_map(crate::inputlog::describe).collect());
                    for l in raw {
                        log.push(now, l);
                    }
                    let clicks = if resp.triple_clicked() { 3 } else if resp.double_clicked() { 2 } else if resp.clicked() || resp.secondary_clicked() || resp.middle_clicked() { 1 } else { 0 };
                    if clicks > 0 {
                        let which = if resp.secondary_clicked() { "right " } else if resp.middle_clicked() { "middle " } else { "" };
                        log.push(now, format!("page: {which}click x{clicks} (tool {:?})", self.tool));
                    }
                    for b in [egui::PointerButton::Primary, egui::PointerButton::Secondary, egui::PointerButton::Middle] {
                        if resp.drag_started_by(b) {
                            log.push(now, format!("page: drag {b:?} starts (tool {:?})", self.tool));
                        }
                        if resp.drag_stopped_by(b) {
                            log.push(now, format!("page: drag {b:?} ends"));
                        }
                    }
                }
                // Pinch events are read every frame; they zoom only over the page (over the side
                // panels the gesture is followed but does nothing).
                let pinch_events: Vec<crate::pinch::PinchEvent> = self.pinch.as_ref().map(|(rx, _)| rx.try_iter().collect()).unwrap_or_default();
                let over_page = resp.hovered() || resp.dragged();
                let pointer = resp.hover_pos().map_or([area.width() / 2.0, area.height() / 2.0], |p| [p.x - area.min.x, p.y - area.min.y]);
                if let Some((_, pinch)) = &mut self.pinch {
                    for e in pinch_events {
                        let f = pinch.feed(e);
                        if logging {
                            log.push(now, format!("pinch {e:?} -> factor {f:?}{}", if over_page { "" } else { " (not over the page)" }));
                        }
                        if let (Some(f), true, true) = (f, over_page, touchpad_zoom) {
                            view.zoom_by(f, pointer);
                        }
                    }
                }
                let wheels: Vec<(egui::MouseWheelUnit, Vec2, egui::Modifiers)> = ui.input(|i| {
                    i.events.iter().filter_map(|e| match e { egui::Event::MouseWheel { unit, delta, modifiers, .. } => Some((*unit, *delta, *modifiers)), _ => None }).collect()
                });
                let zd = ui.input(|i| i.zoom_delta());
                if logging && zd != 1.0 {
                    log.push(now, format!("egui zoom_delta {zd:.5}{}", if over_page { "" } else { " (not over the page)" }));
                }
                for (unit, d, m) in &wheels {
                    let what = if (m.command || m.ctrl) && *unit != egui::MouseWheelUnit::Point {
                        "zoom step (Ctrl)"
                    } else if m.command || m.ctrl {
                        if touchpad_zoom { "touchpad zoom (Ctrl)" } else { "IGNORED: touchpad zoom is off" }
                    } else if !over_page {
                        "not over the page"
                    } else {
                        "scroll"
                    };
                    if logging {
                        log.push(now, format!("wheel {unit:?} dx={:.2} dy={:.2} mods={}{}{}{} -> {what}", d.x, d.y, if m.ctrl { "C" } else { "" }, if m.command { "M" } else { "" }, if m.shift { "S" } else { "" }, if m.alt { "A" } else { "" }));
                    }
                }
                if over_page {
                    // Firefox: a Ctrl+wheel notch is one step along the zoom levels; the touchpad
                    // (pinch, Ctrl+two fingers) zooms smoothly only with its setting on.
                    let notch = wheels.iter().any(|(u, _, m)| (m.command || m.ctrl) && *u != egui::MouseWheelUnit::Point);
                    if touchpad_zoom && !notch && zd != 1.0 {
                        view.zoom_by(zd, pointer);
                    }
                    for (unit, d, m) in wheels {
                        if m.command || m.ctrl {
                            if unit != egui::MouseWheelUnit::Point && d.y != 0.0 {
                                view.zoom_step(if d.y > 0.0 { 1 } else { -1 }, [area.width() / 2.0, 0.0]);
                            }
                            continue;
                        }
                        // egui moves content by delta; we scroll by the opposite. Shift turns the wheel sideways.
                        let mut amt = [-d.x, -d.y];
                        if m.shift && amt[0] == 0.0 {
                            amt = [amt[1], 0.0];
                        }
                        match unit {
                            egui::MouseWheelUnit::Line => view.scroll_lines_at(amt, now),
                            egui::MouseWheelUnit::Point => view.scroll_points(amt, now),
                            egui::MouseWheelUnit::Page => view.page(amt[1]),
                        }
                    }
                }
                if (pan && resp.dragged_by(egui::PointerButton::Primary)) || resp.dragged_by(egui::PointerButton::Middle) {
                    let d = resp.drag_delta();
                    view.drag([d.x, d.y], now);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if over_link && resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                } else if let Some(c) = edit_cursor {
                    ui.ctx().set_cursor_icon(c);
                } else if resp.hovered() {
                    ui.ctx().set_cursor_icon(match self.tool {
                        Tool::Hand => egui::CursorIcon::Grab,
                        Tool::Lasso => egui::CursorIcon::Crosshair,
                        Tool::Text => egui::CursorIcon::Text,
                        Tool::Draw(_) => egui::CursorIcon::Crosshair,
                        Tool::Erase => egui::CursorIcon::None,
                    });
                }
                // The stroke eraser's circle in place of the pointer.
                if self.tool == Tool::Erase && (resp.hovered() || matches!(self.gesture, Some(Gesture::Erase { .. }))) {
                    if let Some(p) = ui.ctx().pointer_latest_pos().filter(|p| area.contains(*p)) {
                        let r = crate::editor::ERASER_RADIUS as f32;
                        let fg = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("eraser"))).with_clip_rect(area);
                        fg.circle(p, r, Color32::from_white_alpha(60), Stroke::new(1.0, Color32::from_gray(90)));
                    }
                }
                if resp.drag_stopped() {
                    view.release(now);
                }
                let mid = [area.width() / 2.0, area.height() / 2.0];
                // The view's keys (changeable); PageDown/PageUp, the arrows and Ctrl+Home/End stay.
                let [screen_down, screen_up, note_start, note_end, zoom_in, zoom_out, zoom_reset, fit_width] =
                    [Action::ScreenDown, Action::ScreenUp, Action::NoteStart, Action::NoteEnd, Action::ZoomIn, Action::ZoomOut, Action::ZoomReset, Action::FitWidth].map(|a| self.settings.binding(a));
                let (zoom_in_default, fit_default) = (zoom_in == Action::ZoomIn.default_binding(), fit_width == Action::FitWidth.default_binding());
                ui.input_mut(|i| {
                    if typing || passive {
                        return; // the keys are the text field's, or the other note's
                    }
                    use egui::{Key, Modifiers as M};
                    use crate::keyseq::take;
                    if i.consume_key(M::NONE, Key::PageDown) || take(&mut i.events, &screen_down) { view.page(1.0) }
                    if i.consume_key(M::NONE, Key::PageUp) || take(&mut i.events, &screen_up) { view.page(-1.0) }
                    if i.consume_key(M::NONE, Key::ArrowDown) { view.scroll_lines([0.0, 1.0]) }
                    if i.consume_key(M::NONE, Key::ArrowUp) { view.scroll_lines([0.0, -1.0]) }
                    if i.consume_key(M::NONE, Key::ArrowRight) { view.scroll_lines([1.0, 0.0]) }
                    if i.consume_key(M::NONE, Key::ArrowLeft) { view.scroll_lines([-1.0, 0.0]) }
                    if take(&mut i.events, &note_start) || i.consume_key(M::COMMAND, Key::Home) { view.to_start() }
                    if take(&mut i.events, &note_end) || i.consume_key(M::COMMAND, Key::End) { view.to_end() }
                    // Ctrl+Shift+Plus: the page in view fills the width (INTENTIONS 126). Before
                    // Ctrl+Plus, which also takes a Shift.
                    // The default also on a German keyboard ([crate::pagefit::fit_width_chord]).
                    let fit = i.events.iter().position(|e| matches!(e, egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } if fit_default && crate::pagefit::fit_width_chord(*key, *physical_key, *modifiers)));
                    if let Some(ix) = fit {
                        i.events.remove(ix);
                    }
                    if fit.is_some() || take(&mut i.events, &fit_width) {
                        if let Some(l) = &fit_layout {
                            let (z, o) = crate::pagefit::fit_width(l, view.rest(), [area.width(), area.height()]);
                            view.fly_to(z, o);
                        }
                    }
                    if take(&mut i.events, &zoom_in) || (zoom_in_default && i.consume_key(M::COMMAND, Key::Equals)) { view.zoom_step(1, mid) }
                    if take(&mut i.events, &zoom_out) { view.zoom_step(-1, mid) }
                    if take(&mut i.events, &zoom_reset) { view.zoom_reset(mid) }
                });
                if let Some(search) = self.search.as_mut().filter(|x| x.reveal) {
                    search.reveal = false;
                    if let (Some(h), Some(r)) = (search.hits.get(search.current), self.layout.get(search.hits.get(search.current).map_or(0, |h| h.page))) {
                        let at = |x: f64, y: f64| Pos2::new(r.min.x + x as f32 * self.scale, r.min.y + y as f32 * self.scale) - self.content_origin;
                        let (a, b) = (at(h.rect[0], h.rect[1]), at(h.rect[2], h.rect[3]));
                        view.reveal([a.x, a.y, b.x, b.y]);
                    }
                }
                view.center = [!canvas, false];
                let moved = view.step(now, [cw, ch], [area.width(), area.height()]);
                zooming = view.zooming() || self.pinch.as_ref().is_some_and(|(_, p)| p.active());
                if logging && moved {
                    let g = view.goal();
                    let dt = ui.input(|i| i.unstable_dt) * 1000.0;
                    log.push(now, format!("view offset={:.1},{:.1} goal={:.1},{:.1} zoom={:.4} -> {:.4} frame={dt:.1}ms", view.offset[0], view.offset[1], g[0], g[1], view.zoom, view.zoom_target()));
                }
                if moved {
                    ui.ctx().request_repaint();
                }
            }
            let caret_on = self.caret_blink(ui.ctx());
            let Some(shown) = self.open.as_mut() else { return };
            let painter = painter.with_clip_rect(area);
            // The zoom and the offset of the same moment: the step above may have zoomed, and
            // pages laid out at the zoom before it but placed at the offset after it seemed to
            // scroll away and back on every key zoom.
            let z = self.view.zoom;
            let s = BASE * z;
            let (margin, gap) = (40.0 * z, PAGE_GAP * z);
            let off = self.view.offset;
            let mut layout = Vec::with_capacity(shown.note.pages.len());
            self.scale = s;
            // The view places the content: a paged note narrower than the window is centred there
            // (a negative offset), a canvas starts at the left (see View::center).
            let x0 = area.min.x - off[0];
            let origin = Pos2::new(x0 + margin, area.min.y - off[1]);
            self.content_origin = Pos2::new(x0, area.min.y - off[1]);
            // Title and date, the way OneNote heads a page.
            {
                let title = shown.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let tr = title_rect_at(origin, z, area.max.x);
                self.title_rect = Some(tr);
                if resp.double_clicked() && resp.interact_pointer_pos().is_some_and(|p| tr.contains(p)) {
                    self.renaming = Some(Renaming { path: shown.path.clone(), folder: false, heading: true, text: title.clone(), focus: true });
                }
                let renaming_here = self.renaming.as_ref().is_some_and(|r| r.heading && r.path == shown.path);
                if !renaming_here {
                zoom_text(&painter, origin + Vec2::new(0.0, 22.0 * z), title, false, 26.0 * z, Color32::from_gray(40), f32::INFINITY, zooming);
                }
                painter.line_segment([origin + Vec2::new(0.0, 60.0 * z), origin + Vec2::new(420.0 * z, 60.0 * z)], Stroke::new(1.0, Color32::from_gray(190)));
                // When the note was made, in local time; else when its file was.
                let lang = self.settings.language;
                let when = shown.note.created.as_deref().and_then(|c| crate::when::heading(c, lang)).or_else(|| {
                    let m = std::fs::metadata(&shown.path).ok()?;
                    Some(crate::when::heading_of(m.created().or_else(|_| m.modified()).ok()?, lang))
                });
                if let Some(w) = when {
                    zoom_text(&painter, origin + Vec2::new(0.0, 66.0 * z), w, false, 12.0 * z, Color32::from_gray(100), f32::INFINITY, zooming);
                }
            }
            {
                let clip = area;
                let mut y = crate::markers::first_paper_top(area.min.y, off[1], z);
                // The page markers stand on this edge (INTENTIONS 128).
                self.paper_top = y;
                self.papers.clear();
                // Stroke shapes: ask for them when the note or the zoom step changes, nearest pages
                // first; collect what the worker has finished.
                let px = quarter_octave(1.0 / (s * ppp));
                let gpu_on = self.gpu.usable(self.settings.gpu_strokes);
                if !passive {
                    wet_step(&mut self.wet, &self.wet_worker, &self.gesture, self.tool, &self.brushes, px, ui.ctx(), &mut self.gpu, gpu_on);
                }
                // While zooming the shapes made for the zoom before are scaled; new ones once it rests.
                if shown.ink_px != px && (!zooming || shown.ink_px == 0.0) {
                    shown.ink_px = px;
                    self.ink_gen += 1;
                    let mut tops = Vec::with_capacity(shown.note.pages.len());
                    let mut yy = crate::markers::first_paper_top(area.min.y, off[1], z);
                    for p in &shown.note.pages {
                        let h = (p.height + p.insets[1] + p.insets[3]) as f32 * s;
                        tops.push((yy + h / 2.0 - area.center().y).abs());
                        yy += h + gap;
                    }
                    let mut pages: Vec<usize> = (0..shown.note.pages.len()).collect();
                    pages.sort_by(|a, b| tops[*a].total_cmp(&tops[*b]));
                    // Shapes already made for this zoom step stay: after an edit only the strokes
                    // it changed are built again, so a stroke just put down is ready at once.
                    let built = |p: usize, i: usize| {
                        shown.aa[p].get(i).is_some_and(|a| a.as_ref().is_some_and(|(bp, _)| *bp == px)) || matches!(shown.cov.get(&(p, i)), Some(Some((bp, _, _))) if *bp == px)
                    };
                    let order = pages.into_iter().flat_map(|p| (0..shown.ink[p].len()).map(move |i| (p, i))).filter(|(p, i)| shown.ink[*p][*i].is_some() && !built(*p, *i)).collect();
                    self.ink_worker.submit(crate::inkwork::Job { gen: self.ink_gen, px, ribbons: shown.ink.clone(), translucent: shown.translucent.clone(), pencil: shown.pencil.clone(), order, gpu: gpu_on });
                }
                self.ink_pending.extend(self.ink_worker.finished());
                // The card draws pencil a few strokes a frame (each is read back at once).
                let budget = Instant::now() + Duration::from_millis(8);
                let mut gpu_failed = false;
                while let Some(d) = self.ink_pending.pop_front() {
                    if matches!(d.built, crate::inkwork::Built::Plan(_)) && Instant::now() > budget {
                        self.ink_pending.push_front(d);
                        ui.ctx().request_repaint();
                        break;
                    }
                    if d.gen < shown.first_gen || d.page >= shown.aa.len() || d.item >= shown.aa[d.page].len() || d.gen < shown.page_gen[d.page] {
                        continue; // made for a note shown before, or for the page before an edit
                    }
                    match d.built {
                        crate::inkwork::Built::Mesh(m) => shown.aa[d.page][d.item] = Some((d.px, m)),
                        crate::inkwork::Built::Plan(plan) => {
                            let rgba = match shown.note.pages.get(d.page).and_then(|p| p.items.get(d.item)) {
                                Some(Item::Stroke(st)) => st.rgba,
                                _ => [0x45, 0x45, 0x45, 179],
                            };
                            let (rgb, opacity) = ([rgba[0], rgba[1], rgba[2]], crate::pencil::shown_opacity(rgba[3]));
                            let image = match self.gpu.draw(&plan, rgb, opacity) {
                                Some(image) => image,
                                None => {
                                    // The card failed: this one on the processor, the rest rebuilt.
                                    gpu_failed = true;
                                    crate::pencil::pencil_rgba(&plan.raster(), rgb, opacity)
                                }
                            };
                            let [w, h] = plan.size();
                            let (x0, y0, ppx) = plan.place();
                            let pixels: Vec<Color32> = image.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
                            shown.pencil_img.insert((d.page, d.item), Arc::new(crate::layering::PencilImage { x0, y0, px: ppx, width: w, height: h, rgba: image }));
                            shown.layers_dirty.insert(d.page, Instant::now());
                            let tex = ui.ctx().load_texture(format!("ink-{}-{}", d.page, d.item), egui::ColorImage::new([w, h], pixels), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR });
                            let area = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(w as f32 * ppx, h as f32 * ppx));
                            shown.cov.insert((d.page, d.item), Some((d.px, tex, area)));
                        }
                        crate::inkwork::Built::Coverage(c) => {
                            // Pencil carries its own colour and the pressed paper's light and
                            // shadow; other translucent ink is a white mask tinted when drawn.
                            let pencil = match shown.note.pages.get(d.page).and_then(|p| p.items.get(d.item)) {
                                Some(Item::Stroke(st)) if shown.pencil[d.page].get(d.item) == Some(&true) => Some(st.rgba),
                                _ => None,
                            };
                            let pixels: Vec<Color32> = match pencil {
                                Some(rgba) => {
                                    let image = crate::pencil::pencil_rgba(&c, [rgba[0], rgba[1], rgba[2]], crate::pencil::shown_opacity(rgba[3]));
                                    let pixels = image.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
                                    shown.pencil_img.insert((d.page, d.item), Arc::new(crate::layering::PencilImage { x0: c.x0, y0: c.y0, px: c.px, width: c.width, height: c.height, rgba: image }));
                                    shown.layers_dirty.insert(d.page, Instant::now());
                                    pixels
                                }
                                None => c.alpha.iter().map(|&a| Color32::from_rgba_premultiplied(a, a, a, a)).collect(),
                            };
                            let tex = ui.ctx().load_texture(format!("ink-{}-{}", d.page, d.item), egui::ColorImage::new([c.width, c.height], pixels), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR });
                            let area = Rect::from_min_size(Pos2::new(c.x0, c.y0), Vec2::new(c.width as f32 * c.px, c.height as f32 * c.px));
                            shown.cov.insert((d.page, d.item), Some((d.px, tex, area)));
                        }
                    }
                }
                if gpu_failed {
                    // Plans waiting for the card are built again as images, by the worker.
                    self.ink_pending.retain(|d| !matches!(d.built, crate::inkwork::Built::Plan(_)));
                    shown.ink_px = 0.0;
                    ui.ctx().request_repaint();
                }
                // Composite overlapping pencil strokes of a page whose images changed (one page a
                // frame, once its strokes stopped arriving for a moment).
                let settled = shown.layers_dirty.iter().filter(|(_, t)| t.elapsed() >= Duration::from_millis(100)).map(|(p, _)| *p).min();
                if !shown.layers_dirty.is_empty() {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                if let Some(p) = settled {
                    shown.layers_dirty.remove(&p);
                    let entries: Vec<crate::layering::Entry> = shown.note.pages.get(p).map_or(&[][..], |pg| pg.items.as_slice()).iter().enumerate().map(|(i, it)| match it {
                        Item::Stroke(_) if shown.pencil[p].get(i) == Some(&true) => match shown.pencil_img.get(&(p, i)) {
                            Some(im) => crate::layering::Entry::Pencil(i, im.area()),
                            None => crate::layering::Entry::Waiting,
                        },
                        _ => crate::layering::Entry::Other,
                    }).collect();
                    let mut made = Vec::new();
                    for members in crate::layering::clusters(&entries) {
                        let imgs: Vec<Arc<crate::layering::PencilImage>> = members.iter().filter_map(|i| shown.pencil_img.get(&(p, *i)).cloned()).collect();
                        let refs: Vec<&crate::layering::PencilImage> = imgs.iter().map(|a| a.as_ref()).collect();
                        let Some(c) = crate::layering::composite(&refs, crate::gpupencil::BETWEEN) else { continue };
                        let pixels: Vec<Color32> = c.rgba.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
                        let tex = ui.ctx().load_texture(format!("layer-{p}-{}", members[0]), egui::ColorImage::new([c.width, c.height], pixels), egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR });
                        let area = Rect::from_min_max(Pos2::new(c.x0, c.y0), Pos2::new(c.x0 + c.width as f32 * c.px, c.y0 + c.height as f32 * c.px));
                        made.push(Cluster { members: members.iter().zip(&imgs).map(|(i, im)| (*i, Arc::as_ptr(im) as usize)).collect(), tex, area });
                    }
                    shown.layers.insert(p, made);
                }
                for done in self.templates.finished() {
                    if shown.tpl_asked.get(&done.page) == Some(&done.key) {
                        let tex = ui.ctx().load_texture(format!("template-{}", done.page), done.image, egui::TextureOptions::LINEAR);
                        shown.tpl_tex.insert(done.page, (done.key, tex));
                    }
                }
                let typing_item = self.typing.as_ref().and_then(|t| t.index.map(|i| (t.page, i)));
                let erasing = match &self.gesture {
                    Some(Gesture::Erase { page, taken, .. }) => Some((*page, taken.as_slice())),
                    _ => None,
                };
                let (mv_page, mv_shift) = match &self.gesture {
                    Some(Gesture::Move { page, delta, .. }) => (Some(*page), Vec2::new(delta[0] as f32 * s, delta[1] as f32 * s)),
                    _ => (None, Vec2::ZERO),
                };
                let resizing = match &self.gesture {
                    Some(Gesture::Resize { page, item, rect, .. }) => Some((*page, *item, *rect)),
                    _ => None,
                };
                let sel_items: Vec<usize> = self.sel.as_ref().map(|x| x.items.clone()).unwrap_or_default();
                let drag_painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("dragged-items"))).with_clip_rect(ui.ctx().content_rect());
                let sel_page = self.sel.as_ref().map(|x| x.page);
                self.ahead_px = (!zooming).then_some(s * ppp);
                // Debug mode: the drawings the stroke-text overlap handler sees.
                let show_drawings = debug() && self.settings.show_drawings;
                if show_drawings {
                    let clearance = self.settings.drawing_clearance_mm;
                    let key = (shown.path.clone(), shown.session.version(), clearance.to_bits());
                    if self.drawings_seen.as_ref().is_none_or(|(k, _)| *k != key) {
                        let (marks, pictures) = crate::inkfollow::ink_of(shown.session.doc());
                        let sheets = crate::inkfollow::sheets_of(&shown.note);
                        let lines = shown.flow.as_deref().map(crate::inkfollow::lines_of).unwrap_or_default();
                        let ink = crate::inkfollow::Ink { marks: &marks, pictures: &pictures, sheets: &sheets, clearance: clearance as f64 * crate::inkfollow::PX_PER_MM };
                        self.drawings_seen = Some((key, crate::inkfollow::drawings(&lines, &ink)));
                    }
                }
                let show_parents = debug() && self.settings.show_parents;
                if show_parents {
                    let key = (shown.path.clone(), shown.session.version());
                    if self.parents_seen.as_ref().is_none_or(|(k, _)| *k != key) {
                        let (marks, pictures) = crate::inkfollow::ink_of(shown.session.doc());
                        let sheets = crate::inkfollow::sheets_of(&shown.note);
                        let (lines, glyphs) = match (shown.flow.as_deref(), shown.flow_text.as_deref()) {
                            (Some(frame), Some(flow)) => (crate::inkfollow::lines_of(frame), crate::inkfollow::glyphs_of(flow, frame)),
                            _ => (Vec::new(), Vec::new()),
                        };
                        let ink = crate::inkfollow::Ink { marks: &marks, pictures: &pictures, sheets: &sheets, clearance: 0.0 };
                        self.parents_seen = Some((key, crate::inkfollow::parents(&lines, &glyphs, &ink)));
                    }
                }
                let seen_parents: &[crate::inkfollow::Parented] = match (&self.parents_seen, show_parents) {
                    (Some((_, p)), true) => p,
                    _ => &[],
                };
                let homes: Vec<(usize, [f64; 4])> = match (&self.ink_memory, show_parents) {
                    (Some((p, m)), true) if *p == shown.path => m.homes.iter().filter_map(|k| Some((k.0, *m.rects.get(k)?))).collect(),
                    _ => Vec::new(),
                };
                let seen_drawings: &[crate::inkfollow::Drawing] = match (&self.drawings_seen, show_drawings) {
                    (Some((_, d)), true) => d,
                    _ => &[],
                };
                for (pi, page) in shown.note.pages.iter().enumerate() {
                    // The paper (the page and its margins) and, inside it, the page's own content box,
                    // where its content and its PDF page are (PageMargins.kt: margins add paper outside).
                    let [ml, mt, mr, mb] = page.insets.map(|v| v as f32);
                    let paper = Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new((page.width as f32 + ml + mr) * s, (page.height as f32 + mt + mb) * s));
                    // Content px (0, 0) is at [rect]'s corner: a canvas page may reach left of and above it.
                    let [ox, oy] = page.origin.map(|v| v as f32);
                    let rect = Rect::from_min_size(paper.min + Vec2::new((ml - ox) * s, (mt - oy) * s), Vec2::new((page.width as f32 + ox) * s, (page.height as f32 + oy) * s));
                    y += paper.height() + gap;
                    layout.push(rect);
                    self.papers.push(paper);
                    if !paper.intersects(clip) {
                        continue;
                    }
                    painter.rect_filled(paper.translate(Vec2::new(2.0, 3.0)), 2.0, Color32::from_black_alpha(30));
                    painter.rect_filled(paper, 0.0, page.style.page_color.map(color).unwrap_or(Color32::WHITE));
                    if let Some((t, spec)) = shown.note.template_page(pi) {
                        // Painted for the paper as shown, in quarter-octave steps so small zoom changes
                        // reuse it, and at most ~12 megapixels.
                        let want = (paper.width() * ppp).max(16.0);
                        let cap = (12_000_000.0 * paper.width() / paper.height()).sqrt();
                        let wpx = 2f32.powf((want.log2() * 4.0).round() / 4.0).min(cap).round() as usize;
                        let id = template_id(&t, &spec, wpx);
                        if shown.tpl_tex.get(&pi).map(|t| t.0) != Some(id) && shown.tpl_asked.get(&pi) != Some(&id) && !(zooming && shown.tpl_tex.contains_key(&pi)) {
                            shown.tpl_asked.insert(pi, id);
                            let scale = wpx as f64 / spec.paper[2];
                            self.templates.ask(crate::templatework::Job { key: id, page: pi, template: t, spec, scale, width: wpx });
                        }
                        // The last painting stays up until the new one is ready.
                        if let Some((_, tex)) = shown.tpl_tex.get(&pi) {
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            painter.with_clip_rect(paper.intersect(clip)).image(tex.id(), paper, uv, Color32::WHITE);
                        }
                    } else {
                        shown.tpl_tex.remove(&pi);
                    }
                    ruling(&painter, paper, s, &page.style, clip);
                    if let (Some(pdf_page), Some(bytes)) = (page.pdf_page, &shown.note.pdf) {
                        let (sw, sh) = page.source_size();
                        // The pixel size wanted: the page as shown (pdfwork::render_size).
                        let (wpx, hpx) = crate::pdfwork::render_size(sw, sh, s * ppp);
                        let key = shown.pdf_key;
                        let have = self.pdf_pool.width(key, pi);
                        if have != Some(wpx) && !self.pdf_inflight.contains(&(key, pi, wpx)) && !(zooming && have.is_some()) {
                            self.pdf_inflight.retain(|f| !(f.0 == key && f.1 == pi)); // a newer ask replaces it
                            self.pdf_inflight.insert((key, pi, wpx));
                            self.pdf.ask(crate::pdfwork::Job { key, bytes: bytes.clone(), note_page: pi, pdf_page, turn: page.pdf_turn, width: wpx, height: hpx, low: false });
                        }
                        // Nothing to show yet: a quick low-res render first (asked last, so it
                        // comes first), shown until the sharp one is there (INTENTIONS 80).
                        if have.is_none() && !zooming && self.pdf_low_asked.insert((key, pi)) {
                            let (lw, lh) = crate::pdfwork::low_size(sw, sh, s * ppp);
                            self.pdf.ask(crate::pdfwork::Job { key, bytes: bytes.clone(), note_page: pi, pdf_page, turn: page.pdf_turn, width: lw, height: lh, low: true });
                        }
                        self.pdf_on_screen.insert((key, pi));
                        // The last render stays up until the new one is ready.
                        match self.pdf_pool.get(key, pi) {
                            Some((w, tex)) => {
                                if let Some(t) = self.opened_at.take().filter(|_| debug()) {
                                    eprintln!("onecoat: the PDF showed {:.0} ms after the note was clicked (page {}, {w} px wide{})", t.elapsed().as_secs_f64() * 1000.0, pi + 1, if w == wpx { "" } else { ", sharper one coming" });
                                }
                                // Cut where room was inserted: each band of the source shown pushed apart.
                                for bx in crate::pdf::bands(&page.rooms, sw, true) {
                                    for by in crate::pdf::bands(&page.rooms, sh, false) {
                                        let uv = Rect::from_min_max(Pos2::new((bx.from / sw) as f32, (by.from / sh) as f32), Pos2::new((bx.to / sw) as f32, (by.to / sh) as f32));
                                        let r = Rect::from_min_max(
                                            rect.min + Vec2::new(((bx.from + bx.shift) as f32) * s, ((by.from + by.shift) as f32) * s),
                                            rect.min + Vec2::new(((bx.to + bx.shift) as f32) * s, ((by.to + by.shift) as f32) * s),
                                        );
                                        painter.with_clip_rect(paper.intersect(clip)).image(tex.id(), r, uv, Color32::WHITE);
                                    }
                                }
                            }
                            None => {
                                painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Rendering PDF page…", FontId::proportional(14.0), Color32::from_gray(150));
                            }
                        }
                    }
                    let page_painter = painter.with_clip_rect(paper.intersect(clip));
                    let page_rect = rect;
                    // The flow (the note's rich text), over the paper and under the page's items.
                    if let Some(frame) = &shown.flow {
                        crate::flowdraw::draw_page(&page_painter, frame, pi, rect.min, s, paper.intersect(clip), zooming, crate::flowview::shared_fonts(), &mut self.flow_faces);
                        if let Some(t) = self.flow_typing.as_ref().filter(|_| self.flow_note == shown.path) {
                            let ink = color(frame.default_color);
                            if caret_on || t.selection().is_some() {
                                crate::flowdraw::draw_caret(&page_painter, frame, pi, rect.min, s, t.selection(), t.caret, t.caret_spot(frame), ink, ACCENT.gamma_multiply(0.25), self.settings.vim_editing && self.flow_vim.block_caret());
                            }
                            if let Some((_, r)) = self.flow_drop.filter(|(pg, _)| *pg == pi) {
                                // Where dragged text would land.
                                let top = rect.min + egui::vec2(r.x as f32 * s, r.y as f32 * s);
                                page_painter.rect_filled(egui::Rect::from_min_size(top, egui::vec2(2.0, r.h as f32 * s)), 0.0, ACCENT);
                            }
                        }
                    } else if let Some(t) = self.flow_typing.as_ref().filter(|_| self.flow_note == shown.path && caret_on) {
                        // A note with no text yet: the caret where it was clicked, in a layout of
                        // the empty text made for it.
                        let frame = crate::flowview::layout_note(&t.flow, &shown.note, crate::flowview::shared_fonts());
                        crate::flowdraw::draw_caret(&page_painter, &frame, pi, rect.min, s, None, t.caret, t.caret_spot(&frame), color(frame.default_color), ACCENT.gamma_multiply(0.25), self.settings.vim_editing && self.flow_vim.block_caret());
                    }
                    // Overlapping pencil strokes, composited (layering.rs): each cluster is drawn
                    // once, where its first stroke is, while all its strokes' images are current
                    // and none of them is being moved, erased or resized.
                    let busy = mv_page == Some(pi) || erasing.is_some_and(|(p, _)| p == pi) || resizing.is_some_and(|r| r.0 == pi);
                    let mut in_cluster: HashMap<usize, Option<usize>> = HashMap::new();
                    if !busy {
                        for (k, c) in shown.layers.get(&pi).map(|v| v.as_slice()).unwrap_or(&[]).iter().enumerate() {
                            let current = c.members.iter().all(|(i, ptr)| shown.pencil_img.get(&(pi, *i)).is_some_and(|im| Arc::as_ptr(im) as usize == *ptr));
                            if current {
                                for (n, (i, _)) in c.members.iter().enumerate() {
                                    in_cluster.insert(*i, (n == 0).then_some(k));
                                }
                            }
                        }
                    }
                    for (ii, item) in page.items.iter().enumerate() {
                        if typing_item == Some((pi, ii)) {
                            continue; // drawn by the text field over it
                        }
                        if erasing.is_some_and(|(p, t)| p == pi && t.contains(&ii)) {
                            continue; // wiped away; deleted when the eraser lifts
                        }
                        if let Some(first) = in_cluster.get(&ii) {
                            if let Some(c) = first.and_then(|k| shown.layers.get(&pi).and_then(|v| v.get(k))) {
                                let r = Rect::from_min_max(Pos2::new(rect.min.x + c.area.min.x * s, rect.min.y + c.area.min.y * s), Pos2::new(rect.min.x + c.area.max.x * s, rect.min.y + c.area.max.y * s));
                                page_painter.image(c.tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                            }
                            continue;
                        }
                        // Items being dragged are drawn where they are going, over every page (they
                        // may be carried onto another page or note, INTENTIONS 141).
                        let dragged = mv_page == Some(pi) && sel_page == Some(pi) && sel_items.contains(&ii);
                        let rect = if dragged { page_rect.translate(mv_shift) } else { page_rect };
                        let page_painter = if dragged { &drag_painter } else { &page_painter };
                        let at = |p: [f64; 2]| Pos2::new(rect.min.x + p[0] as f32 * s, rect.min.y + p[1] as f32 * s);
                        match item {
                            Item::Stroke(st) => {
                                let b = shown.ink_bounds[pi][ii];
                                let on_screen = Rect::from_min_max(Pos2::new(rect.min.x + b[0] * s, rect.min.y + b[1] * s), Pos2::new(rect.min.x + b[2] * s, rect.min.y + b[3] * s));
                                if !dragged && !on_screen.intersects(clip) {
                                    continue; // off screen: nothing to draw
                                }
                                let Some(rib) = &shown.ink[pi][ii] else { continue };
                                // Pencil: its stored 70 % stands for full graphite (pencil.rs).
                                let alpha = if shown.pencil[pi][ii] { crate::pencil::shown_opacity(st.rgba[3]) } else { st.highlighter_alpha.unwrap_or(1.0) as f32 * st.rgba[3] as f32 / 255.0 };
                                let to_screen = |p: [f32; 2]| Pos2::new(rect.min.x + p[0] * s, rect.min.y + p[1] * s);
                                if shown.translucent[pi][ii] || shown.pencil[pi][ii] {
                                    // Translucent ink: its union coverage drawn once, so a stroke
                                    // crossing itself stays one even layer.
                                    if let Some(Some((_, tex, area))) = shown.cov.get(&(pi, ii)) {
                                        let tint = if shown.pencil[pi][ii] { Color32::WHITE } else { Color32::from_rgba_unmultiplied(st.rgba[0], st.rgba[1], st.rgba[2], (alpha * 255.0).round() as u8) };
                                        page_painter.image(tex.id(), Rect::from_min_max(to_screen([area.min.x, area.min.y]), to_screen([area.max.x, area.max.y])), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
                                        continue;
                                    }
                                } else if let Some((_, aa)) = &shown.aa[pi][ii] {
                                    let mut mesh = Mesh::default();
                                    mesh.reserve_vertices(aa.pos.len());
                                    for (p, cov) in aa.pos.iter().zip(&aa.cov) {
                                        let a = (alpha * cov * 255.0).round().clamp(0.0, 255.0) as u8;
                                        mesh.colored_vertex(to_screen(*p), Color32::from_rgba_unmultiplied(st.rgba[0], st.rgba[1], st.rgba[2], a));
                                    }
                                    mesh.indices.extend_from_slice(&aa.idx);
                                    page_painter.add(Shape::mesh(mesh));
                                    continue;
                                }
                                // A pencil stroke just put down: its live image until its shape is ready.
                                if let Some(w) = self.wet.settling(pi, ii).filter(|_| !passive) {
                                    page_painter.image(w.tex.id(), Rect::from_min_max(to_screen([w.area.min.x, w.area.min.y]), to_screen([w.area.max.x, w.area.max.y])), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    continue;
                                }
                                // Not built yet (it is on its way): a plain line of the average width.
                                let w = rib.half.iter().sum::<f32>() / rib.half.len().max(1) as f32 * 2.0 * s;
                                let c = Color32::from_rgba_unmultiplied(st.rgba[0], st.rgba[1], st.rgba[2], (alpha * 255.0).round() as u8);
                                if rib.centre.len() == 1 {
                                    page_painter.circle_filled(to_screen(rib.centre[0]), w / 2.0, c);
                                } else {
                                    page_painter.add(Shape::line(rib.centre.iter().map(|p| to_screen(*p)).collect(), Stroke::new(w.max(0.5), c)));
                                }
                            }
                            Item::Text(t) => {
                                let size = (t.point_size * 150.0 / 72.0) as f32 * s;
                                zoom_text(page_painter, at([t.x, t.y]), t.text.clone(), t.face == "mono", size, color(t.rgba), t.width as f32 * s, zooming);
                            }
                            Item::Shape(sh) => {
                                let pts: Vec<Pos2> = sh.outline.iter().map(|p| at(*p)).collect();
                                let stroke = Stroke::new((sh.width as f32 * s).max(0.5), color(sh.stroke));
                                if let (Some(f), true) = (sh.fill, sh.closed && pts.len() >= 3) {
                                    page_painter.add(Shape::convex_polygon(pts.clone(), color(f), Stroke::NONE));
                                }
                                page_painter.add(if sh.closed { Shape::closed_line(pts, stroke) } else { Shape::line(pts, stroke) });
                            }
                            Item::Tape(tp) => {
                                let pts: Vec<Pos2> = tp.points.iter().map(|p| at(*p)).collect();
                                page_painter.add(Shape::line(pts, Stroke::new(tp.width as f32 * s, color(tp.rgba))));
                            }
                            Item::Image(img) => {
                                let tex = shown.textures.entry(img.asset.clone()).or_insert_with(|| {
                                    let bytes = shown.note.assets.get(&img.asset)?;
                                    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
                                    let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
                                    Some(ui.ctx().load_texture(img.asset.clone(), ci, egui::TextureOptions::LINEAR))
                                });
                                let ir = resizing.filter(|(p, i, _)| *p == pi && *i == ii).map_or(img.rect, |x| x.2);
                                let r = Rect::from_min_size(at([ir[0], ir[1]]), Vec2::new(ir[2] as f32 * s, ir[3] as f32 * s));
                                match tex {
                                    Some(t) => {
                                        let turn = img.angle as f32 + img.orientation as f32 * std::f32::consts::FRAC_PI_2;
                                        let mut m = Mesh::with_texture(t.id());
                                        m.add_rect_with_uv(r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                        if turn != 0.0 {
                                            m.rotate(egui::emath::Rot2::from_angle(turn), r.center());
                                        }
                                        page_painter.add(Shape::mesh(m));
                                    }
                                    None => {
                                        page_painter.rect(r, CornerRadius::ZERO, Color32::from_gray(235), Stroke::new(1.0, Color32::from_gray(180)), StrokeKind::Inside);
                                        page_painter.text(r.center(), egui::Align2::CENTER_CENTER, "image", FontId::proportional(12.0), Color32::from_gray(110));
                                    }
                                }
                            }
                            Item::Unknown(_) => {}
                        }
                    }
                    let brush = match self.tool {
                        Tool::Draw(k) => Some(self.brushes[k as usize]),
                        _ => None,
                    };
                    chrome(&page_painter, shown, &self.sel, &self.gesture, brush, self.wet.live().filter(|_| !passive), &self.draw_clock, self.hot_conflict, pi, page_rect, s);
                    for d in seen_drawings.iter().filter(|d| d.page == pi) {
                        let r = |b: [f64; 4]| Rect::from_min_size(page_rect.min + Vec2::new(b[0] as f32 * s, b[1] as f32 * s), Vec2::new(b[2] as f32 * s, b[3] as f32 * s));
                        let (line, fill) = if d.fixed {
                            (Color32::from_gray(130), Color32::from_black_alpha(18))
                        } else if d.relation == crate::inkfollow::Relation::OnText {
                            (Color32::from_rgb(235, 120, 0), Color32::from_rgba_unmultiplied(255, 150, 0, 30))
                        } else {
                            (Color32::from_rgb(30, 100, 230), Color32::from_rgba_unmultiplied(60, 140, 255, 30))
                        };
                        page_painter.rect_filled(r(d.zone), 0.0, fill);
                        page_painter.rect_stroke(r(d.zone), 0.0, Stroke::new(1.0, fill.gamma_multiply(3.0)), StrokeKind::Inside);
                        page_painter.rect_stroke(r(d.rect), 0.0, Stroke::new(1.5, line), StrokeKind::Inside);
                    }
                    let green = Color32::from_rgb(20, 160, 60);
                    let at = |x: f64, y: f64| page_rect.min + Vec2::new(x as f32 * s, y as f32 * s);
                    for (d, g) in seen_parents.iter().filter(|(d, _)| d.page == pi) {
                        let from = at(d.rect[0] + d.rect[2] / 2.0, d.rect[1] + d.rect[3] / 2.0);
                        let to = at((g.left + g.right) / 2.0, g.bottom);
                        page_painter.line_segment([from, to], Stroke::new(1.5, green));
                        page_painter.circle_filled(to, 3.0, green);
                    }
                    for (_, b) in homes.iter().filter(|(p, _)| *p == pi) {
                        let rect = Rect::from_min_max(at(b[0], b[1]), at(b[0] + b[2], b[1] + b[3]));
                        let dashes = egui::Shape::dashed_line(&[rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()], Stroke::new(1.5, green), 6.0, 4.0);
                        page_painter.extend(dashes);
                    }
                    if let Some(search) = &self.search {
                        for (k, h) in search.hits.iter().enumerate().filter(|(_, h)| h.page == pi) {
                            let r = Rect::from_min_max(page_rect.min + Vec2::new(h.rect[0] as f32 * s, h.rect[1] as f32 * s), page_rect.min + Vec2::new(h.rect[2] as f32 * s, h.rect[3] as f32 * s)).expand(2.0);
                            let current = k == search.current;
                            page_painter.rect_filled(r, 2.0, if current { Color32::from_rgba_unmultiplied(255, 150, 0, 90) } else { Color32::from_rgba_unmultiplied(255, 230, 0, 80) });
                            if current {
                                page_painter.rect_stroke(r, 2.0, Stroke::new(1.5, Color32::from_rgb(230, 120, 0)), StrokeKind::Outside);
                            }
                        }
                    }
                }
            }
            self.layout = layout;
            // Thin scroll position bars, as the xnotes app shows them.
            let bar = Color32::from_black_alpha(if resp.hovered() || self.view.moving() { 90 } else { 40 });
            if ch > area.height() {
                let len = (area.height() * area.height() / ch).max(24.0);
                let at = area.min.y + (area.height() - len) * (off[1] / (ch - area.height())).clamp(0.0, 1.0);
                painter.rect_filled(Rect::from_min_size(Pos2::new(area.max.x - 7.0, at), Vec2::new(4.0, len)), 2.0, bar);
            }
            if cw > area.width() {
                let len = (area.width() * area.width() / cw).max(24.0);
                let at = area.min.x + (area.width() - len) * (off[0] / (cw - area.width())).clamp(0.0, 1.0);
                painter.rect_filled(Rect::from_min_size(Pos2::new(at, area.max.y - 7.0), Vec2::new(len, 4.0)), 2.0, bar);
            }
            self.bookmark_markers(ui, area);
        }
    }

    /// "Most Recent View" (red, an eye) and "Most Recent Edit" (blue, a pen) as page markers
    /// sticking out at the top of the note, over the right of the page in view; a click goes to
    /// their page (INTENTIONS 128).
    fn bookmark_markers(&mut self, ui: &mut egui::Ui, area: Rect) {
        use crate::markers::{bend, row, Kind, FOOT, FREE, GAP, SLOT, W};
        if !self.settings.show_bookmarks {
            return;
        }
        let Some(shown) = self.open.as_ref().filter(|s| !s.note.canvas) else { return };
        let [view_label, edit_label] = crate::sync::merge::RECENT_BOOKMARKS;
        let (view, edit) = (shown.session.bookmark(view_label), shown.session.bookmark(edit_label));
        let own = shown.session.own_bookmarks();
        let folded = self.settings.bookmarks_folded;
        // Standing exactly on the top edge of the note's first page, flush with its right edge,
        // scrolling with it (owner: the foot's border is the page's upper border, however scrolled).
        let Some(&page) = self.layout.first() else { return };
        // Room for the bend of the rightmost one, and the scroll bar, when the pane cuts the page.
        let right = page.max.x.min(area.max.x - 0.3 * FREE - 12.0) - GAP;
        let left = page.min.x.max(area.min.x);
        let (kinds, over) = row(own.len(), edit.is_some(), view.is_some(), crate::markers::room([left, page.max.x], area.min.x, right));
        let x0 = right - kinds.len() as f32 * SLOT + GAP;
        let palette = [(245, 215, 110), (160, 215, 150), (200, 170, 230), (245, 180, 120), (140, 210, 215), (230, 160, 200)];
        let info = |k: Kind| -> ((u8, u8, u8), String, Option<usize>) {
            match k {
                Kind::View => ((238, 140, 140), view_label.to_string(), view),
                Kind::Edit => ((150, 190, 240), edit_label.to_string(), edit),
                Kind::Own(i) => (palette[i % palette.len()], own[i].0.clone(), Some(own[i].1)),
                Kind::More(n) => ((215, 215, 215), format!("{n}"), None),
                Kind::Plus => ((205, 205, 205), String::new(), None),
            }
        };
        let painter = ui.painter().with_clip_rect(area);
        let ink = Color32::from_gray(70);
        // Two notes side by side each have their markers: their ids differ by the pane.
        let pk = area.min.x.round() as i32;
        // A tap that slides a little still counts (owner: the hand tool, touchpad taps).
        let slide = ui.input(|i| i.pointer.press_origin().zip(i.pointer.latest_pos()).map_or(0.0, |(a, b)| a.distance(b)));
        let tap = |r: &egui::Response| {
            let inside = r.interact_pointer_pos().or(r.hover_pos()).is_some_and(|p| r.rect.contains(p));
            crate::markers::tapped(r.clicked(), r.drag_stopped(), inside, slide)
        };
        let ctx = ui.ctx().clone();
        // Reduced markers in the gaps between pages (owner's sketch): no plus there.
        let mut go_between = None;
        let mut new_between = None;
        let papers: Vec<[f32; 2]> = self.papers.iter().map(|r| [r.min.y, r.max.y]).collect();
        for (g, row_between) in crate::markers::between(&papers, right, &kinds).into_iter().enumerate() {
            for (k, [a, b, c, d]) in row_between {
                let r = Rect::from_min_max(Pos2::new(a, b), Pos2::new(c, d));
                if !r.intersects(area) {
                    continue;
                }
                let (rgb, label, target) = info(k);
                // The plus in a gap makes a marker for the page below it (owner).
                let (label, target) = if k == Kind::Plus { (self.tr("New page marker", "Neues Seitenlesezeichen").to_string(), Some(g + 1)) } else { (label, target) };
                let resp = ui.interact(r, egui::Id::unique(("small-marker", pk, g, &label)), Sense::click_and_drag());
                let a = if resp.hovered() { 210 } else { 150 };
                // Only side edges: above and below it the papers seem to lie over it.
                painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, a));
                let edge = Stroke::new(0.8, Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, 110));
                painter.line_segment([r.left_top(), r.left_bottom()], edge);
                painter.line_segment([r.right_top(), r.right_bottom()], edge);
                // The paper above casts its shadow (3 px, as drawn with the pages) onto it.
                painter.rect_filled(Rect::from_min_max(r.min, Pos2::new(r.max.x, r.min.y + 3.0)), 0.0, Color32::from_black_alpha(22));
                if k == Kind::Plus {
                    let (c, h) = (r.center() + Vec2::new(0.0, 1.5), (r.height() * 0.28).min(7.0));
                    let s = Stroke::new(1.4, ink);
                    painter.line_segment([c - Vec2::new(h, 0.0), c + Vec2::new(h, 0.0)], s);
                    painter.line_segment([c - Vec2::new(0.0, h), c + Vec2::new(0.0, h)], s);
                }
                if resp.hovered() {
                    let name = match k {
                        Kind::View => self.tr("Most Recent View", "Zuletzt angesehen").to_string(),
                        Kind::Edit => self.tr("Most Recent Edit", "Zuletzt bearbeitet").to_string(),
                        _ => label.clone(),
                    };
                    let t = match target {
                        Some(p) => format!("{name} · {} {}", self.tr("page", "Seite"), p + 1),
                        None => name,
                    };
                    let galley = painter.layout_no_wrap(t, FontId::proportional(11.0), Color32::from_gray(40));
                    let tr = Rect::from_min_size(Pos2::new(r.min.x - 30.0, r.max.y + 6.0), galley.size() + Vec2::new(16.0, 8.0));
                    let tr = tr.translate(Vec2::new((area.max.x - 4.0 - tr.max.x).min(0.0), 0.0));
                    painter.rect(tr, 2.0, Color32::from_gray(250), Stroke::new(1.0, Color32::from_gray(200)), StrokeKind::Inside);
                    painter.galley(tr.min + Vec2::new(8.0, 4.0), galley, Color32::from_gray(40));
                }
                if tap(&resp) {
                    if k == Kind::Plus {
                        new_between = Some(g + 2);
                    } else {
                        go_between = target;
                    }
                }
                // As on the top row: right-click removes an own marker (owner: also between pages).
                if let Kind::Own(i) = k {
                    let name = own[i].0.clone();
                    resp.context_menu(|ui| {
                        if ui.button(self.tr("Remove bookmark", "Lesezeichen entfernen")).clicked() {
                            if let Some(s) = self.open.as_mut() {
                                s.session.remove_bookmark(&name);
                                self.save_at = Some(Instant::now() + SAVE_DELAY);
                            }
                            ui.close();
                        }
                    });
                }
            }
        }
        if let Some(page) = new_between {
            let n = own.len() + 1;
            self.new_marker = Some((format!("{} {n}", self.tr("Bookmark", "Lesezeichen")), page));
        }
        let Some(top) = crate::markers::stand(self.paper_top, area.min.y) else {
            if let Some(p) = go_between {
                self.count("recent_bookmark", false);
                self.scroll_to_page(p, true);
            }
            return;
        };
        // The fold arrow on the plus marker's foot; hovering it shows what a click does.
        let arrow = Rect::from_center_size(Pos2::new(x0 + W / 2.0, top + FOOT / 2.0), Vec2::splat(FOOT));
        let arrow_resp = ui.interact(arrow, egui::Id::unique(("marker-fold", pk)), Sense::click_and_drag());
        let preview = arrow_resp.hovered() && !folded;
        let mut go = None;
        let mut tip: Option<(Pos2, String)> = None;
        for (j, &k) in kinds.iter().enumerate() {
            let (rgb, label, target) = info(k);
            let x = x0 + j as f32 * SLOT;
            let cx = x + W / 2.0;
            // The plus marker's foot belongs to the fold arrow.
            let foot_end = if k == Kind::Plus { top } else { top + FOOT };
            let full = Rect::from_min_max(Pos2::new(x, top - if folded { 0.0 } else { FREE }), Pos2::new(x + W, foot_end));
            let id = egui::Id::unique(("page-marker", pk, j, &label));
            let resp = ui.interact(full, id, Sense::click_and_drag());
            let hovered = resp.hovered();
            // Eased in and back out, so the bend moves (owner: "timely interpolate"); it snaps
            // back four times faster than it bends (owner).
            let key = id.with("bend");
            let before: f32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0.0);
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            let t = crate::markers::bend_step(before, hovered && !folded, dt);
            if t != before {
                ctx.data_mut(|d| d.insert_temp(key, t));
                ctx.request_repaint();
            }
            let t = t * t * (3.0 - 2.0 * t);
            let m = |u: f32, s: f32| Pos2::new(cx + u + bend(s, FREE, t), top - s.max(0.0) + (-s).max(0.0));
            let fill = |a: u8| Color32::from_rgba_unmultiplied(rgb.0, rgb.1, rgb.2, a);
            // The foot, an even fainter strip of the same colour where it lies on the page.
            let foot = Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + W, top + FOOT));
            painter.rect_filled(foot, 0.0, fill(if folded || preview { 120 } else { 60 }));
            let edge = Stroke::new(0.8, fill(110));
            if !folded {
                // The part above the page, bent along the owner's curve: a strip of quads.
                let n = 16;
                let mut mesh = egui::Mesh::default();
                let c = fill(if preview { 22 } else { 150 });
                for i in 0..=n {
                    let s = FREE * i as f32 / n as f32;
                    mesh.colored_vertex(m(-W / 2.0, s), c);
                    mesh.colored_vertex(m(W / 2.0, s), c);
                    if i > 0 {
                        let b = 2 * i as u32;
                        mesh.add_triangle(b - 2, b - 1, b);
                        mesh.add_triangle(b - 1, b + 1, b);
                    }
                }
                painter.add(Shape::mesh(mesh));
                let mut outline: Vec<Pos2> = vec![m(-W / 2.0, -FOOT)];
                outline.extend((0..=n).map(|i| m(-W / 2.0, FREE * i as f32 / n as f32)));
                outline.extend((0..=n).rev().map(|i| m(W / 2.0, FREE * i as f32 / n as f32)));
                outline.push(m(W / 2.0, -FOOT));
                painter.add(Shape::closed_line(outline, edge));
            } else {
                painter.rect_stroke(foot, 0.0, edge, StrokeKind::Inside);
            }
            // The icon, bent with the marker; (u, v) round its centre, v down.
            let sc = FREE - 20.0;
            let at = |u: f32, v: f32| m(u, sc - v);
            let line = |pts: Vec<Pos2>, w: f32| painter.add(Shape::line(pts, Stroke::new(w, ink)));
            if !folded && !preview {
                match k {
                    Kind::Plus => {
                        line(vec![at(-7.0, 0.0), at(7.0, 0.0)], 2.0);
                        line(vec![at(0.0, -7.0), at(0.0, 7.0)], 2.0);
                    }
                    Kind::More(n) => {
                        painter.text(at(0.0, 0.0), egui::Align2::CENTER_CENTER, format!("+{n}"), FontId::proportional(12.0), ink);
                    }
                    Kind::View | Kind::Edit => {
                        // A clockwise circling arrow round the icon.
                        let (a0, a1, r) = ((-200.0_f32).to_radians(), 70.0_f32.to_radians(), 12.0);
                        let arc: Vec<(f32, f32)> = (0..=26).map(|i| {
                            let a = a0 + (a1 - a0) * i as f32 / 26.0;
                            (r * a.cos(), r * a.sin())
                        }).collect();
                        line(arc.iter().map(|&(u, v)| at(u, v)).collect(), 1.3);
                        let (eu, ev) = arc[arc.len() - 1];
                        let (tu, tv, nu, nv) = (-a1.sin(), a1.cos(), a1.cos(), a1.sin());
                        for sg in [1.0, -1.0] {
                            line(vec![at(eu, ev), at(eu - 5.0 * tu + sg * 3.5 * nu, ev - 5.0 * tv + sg * 3.5 * nv)], 1.3);
                        }
                        if k == Kind::View {
                            line((0..=24).map(|i| {
                                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                                at(7.0 * a.cos(), 4.0 * a.sin())
                            }).collect(), 1.3);
                            painter.circle_filled(at(0.0, 0.0), 2.2, ink);
                        } else {
                            let (a, b) = (at(5.0, -6.0), at(-4.0, 4.5));
                            line(vec![a, b], 4.0);
                            painter.line_segment([a, b], Stroke::new(1.8, fill(255)));
                            line(vec![b, at(-6.0, 7.0)], 1.3);
                        }
                    }
                    Kind::Own(_) => {
                        let short: String = if label.chars().count() <= 4 { label.clone() } else { label.chars().take(3).collect::<String>() + "." };
                        painter.text(at(0.0, 0.0), egui::Align2::CENTER_CENTER, short, FontId::proportional(10.0), ink);
                    }
                }
                if let Some(p) = target {
                    painter.text(m(0.0, 10.0), egui::Align2::CENTER_CENTER, format!("{}", p + 1), FontId::proportional(9.0), ink);
                }
            } else if folded {
                if let Some(p) = target {
                    painter.text(Pos2::new(cx + 9.0, top + FOOT / 2.0), egui::Align2::CENTER_CENTER, format!("{}", p + 1), FontId::proportional(8.0), ink);
                }
            }
            if hovered && !preview {
                let name = match k {
                    Kind::View => self.tr("Most Recent View", "Zuletzt angesehen").to_string(),
                    Kind::Edit => self.tr("Most Recent Edit", "Zuletzt bearbeitet").to_string(),
                    Kind::Plus => self.tr("New bookmark …", "Neues Lesezeichen …").to_string(),
                    Kind::More(n) => format!("{n} {}", self.tr("more bookmarks", "weitere Lesezeichen")),
                    Kind::Own(_) => label.clone(),
                };
                let t = match target {
                    Some(p) => format!("{name} · {} {}", self.tr("page", "Seite"), p + 1),
                    None => name,
                };
                tip = Some((Pos2::new(x - 30.0, top + FOOT + 6.0), t));
            }
            if tap(&resp) {
                match k {
                    Kind::Plus => self.ask_new_marker(),
                    Kind::More(_) => self.marker_list = !self.marker_list,
                    _ => go = target,
                }
            }
            if let Kind::Own(i) = k {
                let name = own[i].0.clone();
                resp.context_menu(|ui| {
                    if ui.button(self.tr("Remove bookmark", "Lesezeichen entfernen")).clicked() {
                        if let Some(s) = self.open.as_mut() {
                            s.session.remove_bookmark(&name);
                            self.save_at = Some(Instant::now() + SAVE_DELAY);
                        }
                        ui.close();
                    }
                });
            }
        }
        // The small v (fold) or ^ (unfold) on the plus marker's foot.
        let (ac, up) = (arrow.center(), folded);
        if arrow_resp.hovered() {
            painter.circle_filled(ac, 7.0, Color32::from_black_alpha(25));
        }
        let dy = if up { -2.0 } else { 2.0 };
        painter.add(Shape::line(vec![ac + Vec2::new(-4.0, -dy), ac + Vec2::new(0.0, dy), ac + Vec2::new(4.0, -dy)], Stroke::new(1.4, ink)));
        if arrow_resp.hovered() {
            let t = if folded { self.tr("Unfold the bookmarks", "Lesezeichen ausklappen") } else { self.tr("Fold the bookmarks (only their feet stay)", "Lesezeichen einklappen (nur ihre Füße bleiben)") };
            tip = Some((Pos2::new(x0 - 40.0, top + FOOT + 6.0), t.to_string()));
        }
        if tap(&arrow_resp) {
            self.settings.bookmarks_folded = !folded;
            self.save_settings();
        }
        if let Some((p, t)) = tip {
            let galley = painter.layout_no_wrap(t, FontId::proportional(11.0), Color32::from_gray(40));
            let r = Rect::from_min_size(p, galley.size() + Vec2::new(16.0, 8.0));
            let r = r.translate(Vec2::new((area.max.x - 4.0 - r.max.x).min(0.0), 0.0));
            painter.rect(r, 2.0, Color32::from_gray(250), Stroke::new(1.0, Color32::from_gray(200)), StrokeKind::Inside);
            painter.galley(r.min + Vec2::new(8.0, 4.0), galley, Color32::from_gray(40));
        }
        // The markers that did not fit, as a list under the "+N".
        if self.marker_list && !over.is_empty() {
            let at = Pos2::new(x0 + SLOT - 120.0, top + FOOT + 6.0);
            let mut close = false;
            egui::Area::new(egui::Id::unique(("marker-list", pk))).fixed_pos(at).order(egui::Order::Foreground).show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    for &i in &over {
                        let (l, p) = &own[i];
                        let c = palette[i % palette.len()];
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
                            ui.painter().rect_filled(r, 0.0, Color32::from_rgb(c.0, c.1, c.2));
                            if ui.selectable_label(false, format!("{l}  ·  {} {}", self.tr("page", "Seite"), p + 1)).clicked() {
                                go = Some(*p);
                                close = true;
                            }
                        });
                    }
                });
            });
            if close {
                self.marker_list = false;
            }
        } else {
            self.marker_list = false;
        }
        if let Some(p) = go.or(go_between) {
            self.count("recent_bookmark", false);
            self.scroll_to_page(p, true);
        }
    }

    /// The dialog for a new page marker: a name and a page (INTENTIONS 128).
    fn new_marker_window(&mut self, ctx: &egui::Context) {
        let Some((mut name, mut page)) = self.new_marker.take() else { return };
        let pages = self.open.as_ref().map_or(1, |s| s.note.pages.len().max(1));
        let (mut ok, mut cancel) = (false, false);
        let r = egui::Modal::new(egui::Id::unique("new-marker")).show(ctx, |ui| {
            ui.set_width(320.0);
            ui.heading(self.tr("New bookmark", "Neues Lesezeichen"));
            ui.horizontal(|ui| {
                ui.label(self.tr("Name", "Name"));
                let e = ui.text_edit_singleline(&mut name);
                if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    ok = true;
                }
                e.request_focus();
            });
            ui.horizontal(|ui| {
                ui.label(self.tr("Page", "Seite"));
                ui.add(egui::DragValue::new(&mut page).range(1..=pages));
            });
            let taken = crate::sync::merge::RECENT_BOOKMARKS.contains(&name.trim());
            if taken {
                ui.label(self.tr("That name is OneCoat's own.", "Diesen Namen verwendet OneCoat selbst."));
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(!name.trim().is_empty() && !taken, egui::Button::new(self.tr("Add", "Hinzufügen"))).clicked() {
                    ok = true;
                }
                if ui.button(self.tr("Cancel", "Abbrechen")).clicked() {
                    cancel = true;
                }
            });
            if ok && (name.trim().is_empty() || taken) {
                ok = false;
            }
        });
        if r.should_close() || cancel {
            return;
        }
        if ok {
            if let Some(s) = self.open.as_mut() {
                s.session.set_bookmark(name.trim(), page.clamp(1, pages) - 1);
                self.save_at = Some(Instant::now() + SAVE_DELAY);
            }
            self.count("new_bookmark", false);
            return;
        }
        self.new_marker = Some((name, page));
    }

    /// The built-in folder browser: places, the current folder's subfolders with their note
    /// counts, and Open.
    fn browser_window(&mut self, ctx: &egui::Context) {
        let Some(b) = self.browser.as_mut() else { return };
        let mut go: Option<PathBuf> = None;
        let mut open: Option<PathBuf> = None;
        let mut open_one: Option<PathBuf> = None;
        let mut cancel = false;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let places = browse::places(home.as_deref(), &[]);
        let r = egui::Modal::new(egui::Id::unique("open-folder")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.set_max_width(560.0);
            ui.heading(match b.pick {
                Pick::Library => "Open a vault or a note",
                Pick::Pdf => "Import PDF",
                Pick::Picture => "Insert picture",
                Pick::Settings => "Import settings",
            });
            ui.horizontal_wrapped(|ui| {
                for (label, path) in &places {
                    if ui.selectable_label(b.dir == *path, label).clicked() {
                        go = Some(path.clone());
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.add_enabled(b.dir.parent().is_some(), egui::Button::new("Up")).clicked() {
                    go = b.dir.parent().map(Path::to_path_buf);
                }
                ui.add(egui::Label::new(egui::RichText::new(b.dir.display().to_string()).monospace()).truncate()).on_hover_text(b.dir.display().to_string());
            });
            egui::ScrollArea::vertical().max_height(340.0).auto_shrink([false, false]).show(ui, |ui| {
                if b.dirs.is_empty() && b.files.is_empty() {
                    ui.label(egui::RichText::new("Nothing here").color(Color32::from_gray(120)));
                }
                for e in &b.dirs {
                    let label = if e.notes > 0 { format!("{}    {} note{}", e.name, e.notes, if e.notes == 1 { "" } else { "s" }) } else { e.name.clone() };
                    let text = egui::RichText::new(label).color(if e.notes > 0 { Color32::BLACK } else { Color32::from_gray(90) });
                    let resp = ui.selectable_label(false, text);
                    if resp.clicked() {
                        go = Some(e.path.clone());
                    }
                }
                for (title, path) in &b.files {
                    let (label, tip) = if b.pick == Pick::Library { (format!("{title}    · note"), "Open this note") } else { (title.clone(), "Choose this file") };
                    let resp = ui.selectable_label(false, egui::RichText::new(label).color(ACCENT)).on_hover_text(tip);
                    if resp.clicked() {
                        open_one = Some(path.clone());
                    }
                }
            });
            ui.separator();
            if b.pick == Pick::Library {
                ui.horizontal(|ui| {
                    ui.label(format!("{} note{} directly in this folder (folders inside it are included when opened as a vault)", b.notes, if b.notes == 1 { "" } else { "s" }));
                });
            } else {
                ui.label(egui::RichText::new("The desktop has no file dialog to offer (xdg-desktop-portal without a file chooser), so this one is shown.").color(Color32::from_gray(110)));
            }
            ui.horizontal(|ui| {
                if b.pick == Pick::Library && ui.button(egui::RichText::new("Open this folder as the vault").strong()).clicked() {
                    open = Some(b.dir.clone());
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        let pick = b.pick;
        if let Some(d) = go {
            *b = Browser::picking(d, pick);
        }
        if r.should_close() || cancel {
            self.browser = None;
        }
        if let Some(d) = open {
            self.browser = None;
            self.open_folder(ctx, d);
        }
        if let Some(n) = open_one {
            self.browser = None;
            match pick {
                Pick::Library => self.open_note(ctx, n),
                Pick::Pdf => self.import_pdf(ctx, &n),
                Pick::Picture => self.insert_picture_file(&n, None),
                Pick::Settings => self.import_settings(&n),
            }
        }
    }

    /// `--screenshot FILE`: after a few frames, save the window to FILE and quit (for testing).
    fn screenshot(&mut self, ctx: &egui::Context) {
        let Some((path, frames)) = self.screenshot.as_mut() else { return };
        ctx.request_repaint_after(Duration::from_millis(50));
        if Instant::now() < self.screenshot_at {
            return;
        }
        *frames += 1;
        if *frames != 8 {
            return;
        }
        let (path, c) = (path.clone(), ctx.clone());
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
            let [w, h] = img.resolution();
            let bytes: Vec<u8> = img.pixels().iter().flat_map(|p| p.to_array()).collect();
            match image::RgbaImage::from_raw(w as u32, h as u32, bytes).map(|i| i.save(&path)) {
                Some(Ok(())) => println!("screenshot: {}", path.display()),
                other => eprintln!("screenshot failed: {other:?}"),
            }
            c.send_viewport_cmd(egui::ViewportCommand::Close);
            c.request_repaint();
        })));
    }
}

/// A menu row with a colour swatch before [text], marked when [on].
fn swatch_row(ui: &mut egui::Ui, c: Color32, text: &str, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(150.0, 22.0), Sense::click());
    if on || resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, if on { Color32::from_black_alpha(22) } else { Color32::from_black_alpha(12) });
    }
    let sw = Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::new(14.0, 14.0));
    ui.painter().rect_filled(sw, 3.0, c);
    ui.painter().text(rect.left_center() + Vec2::new(30.0, 0.0), egui::Align2::LEFT_CENTER, text, FontId::proportional(14.0), Color32::from_gray(30));
    resp
}

/// A "+ Add …" row at the top of a list, in the accent colour.
/// The folder and note lists in OneNote's greys (INTENTIONS 74): the lists' ground, the shown
/// row, the picked rows while the list has the keyboard, a row under the pointer, the names,
/// and the line between the lists.
const LIST_BG: Color32 = Color32::from_gray(0xfa);
const LIST_SHOWN: Color32 = Color32::from_gray(0xe6);
const LIST_FOCUSED: Color32 = Color32::from_gray(0xdc);
const LIST_HOVER: Color32 = Color32::from_gray(0xf0);
const LIST_TEXT: Color32 = Color32::from_gray(0x33);
const LIST_LINE: Color32 = Color32::from_gray(0xe0);

fn add_row(ui: &mut egui::Ui, text: &str) -> egui::Response {
    add_row_w(ui, text, ui.available_width())
}

/// The width of the sort button beside "Add note".
const SORT_W: f32 = 36.0;

fn add_row_w(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width.max(60.0), 34.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, LIST_HOVER);
    }
    let c = rect.left_center() + Vec2::new(20.0, 0.0);
    let stroke = Stroke::new(1.6, ACCENT);
    ui.painter().line_segment([c - Vec2::new(6.0, 0.0), c + Vec2::new(6.0, 0.0)], stroke);
    ui.painter().line_segment([c - Vec2::new(0.0, 6.0), c + Vec2::new(0.0, 6.0)], stroke);
    ui.painter().text(c + Vec2::new(16.0, 0.0), egui::Align2::LEFT_CENTER, text, FontId::proportional(14.0), ACCENT);
    resp
}

/// A folder's colour mark: a rounded bar 4 × 20 points about [c], turned by [angle] (radians).
fn folder_mark(c: Pos2, fill: Color32, angle: f32) -> Shape {
    let rot = egui::emath::Rot2::from_angle(angle);
    let corners = [Vec2::new(-2.0, -10.0), Vec2::new(2.0, -10.0), Vec2::new(2.0, 10.0), Vec2::new(-2.0, 10.0)];
    Shape::convex_polygon(corners.iter().map(|v| c + rot * *v).collect(), fill, Stroke::NONE)
}


/// The page ruling, only where it is visible.
fn ruling(p: &egui::Painter, page: Rect, s: f32, style: &crate::note::Style, clip: Rect) {
    if style.pattern == Pattern::None {
        return;
    }
    let step = style.spacing as f32 * s;
    if step < 3.0 {
        return;
    }
    let vis = page.intersect(clip);
    let c = color(style.pattern_color);
    let stroke = Stroke::new((1.5 * s).max(0.6), c);
    let first = |lo: f32, origin: f32| origin + ((lo - origin) / step).ceil().max(1.0) * step;
    if matches!(style.pattern, Pattern::Lines | Pattern::Grid) {
        let mut y = first(vis.min.y, page.min.y);
        while y < vis.max.y {
            p.line_segment([Pos2::new(page.min.x, y), Pos2::new(page.max.x, y)], stroke);
            y += step;
        }
    }
    if style.pattern == Pattern::Grid {
        let mut x = first(vis.min.x, page.min.x);
        while x < vis.max.x {
            p.line_segment([Pos2::new(x, page.min.y), Pos2::new(x, page.max.y)], stroke);
            x += step;
        }
    }
    if style.pattern == Pattern::Dots {
        let mut y = first(vis.min.y, page.min.y);
        while y < vis.max.y {
            let mut x = first(vis.min.x, page.min.x);
            while x < vis.max.x {
                p.circle_filled(Pos2::new(x, y), (2.0 * s).max(0.8), c);
                x += step;
            }
            y += step;
        }
    }
}

/// What a page's template painting depends on: the template, the page it is laid out for and the
/// pixel width.
fn template_id(t: &Arc<crate::template::Template>, spec: &crate::template::PageSpec, width: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (Arc::as_ptr(t) as usize, width).hash(&mut h);
    for v in [spec.width, spec.height, spec.paper[0], spec.paper[1], spec.paper[2], spec.paper[3]] {
        v.to_bits().hash(&mut h);
    }
    (spec.ink, spec.accent).hash(&mut h);
    let mut numbers: Vec<_> = spec.numbers.iter().map(|(k, v)| (k, v.to_bits())).collect();
    numbers.sort();
    numbers.hash(&mut h);
    let mut colors: Vec<_> = spec.colors.iter().collect();
    colors.sort();
    colors.hash(&mut h);
    h.finish()
}

/// A cheap fingerprint of a note's PDF: its path, length and a sample of its bytes.
/// [text] at [pos], [size] points, wrapped at [wrap]. While [zooming] it is laid out at one of a few
/// sizes and scaled to [size], so the font atlas is not filled anew every frame (see zoomtext.rs).
/// [text] on one line at most [width] wide, ending with "…" when it is longer.
fn one_line(ui: &egui::Ui, text: String, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, font, color, width);
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Where the title above a note's content is: [origin] is the content's top left at zoom [z],
/// [right] the right edge of the page area.
fn title_rect_at(origin: Pos2, z: f32, right: f32) -> Rect {
    Rect::from_min_size(origin + Vec2::new(-6.0 * z, 14.0 * z), Vec2::new((600.0 * z).min(right - origin.x - 8.0).max(120.0), 42.0 * z))
}

/// The name field over the title [tr] at zoom [z]: its rect, at the drawn title's place, and the
/// title's text size.
fn heading_field(tr: Rect, z: f32) -> (Rect, f32) {
    let size = 26.0 * z;
    let min = tr.min + Vec2::new(6.0 * z, 8.0 * z);
    (Rect::from_min_size(min, Vec2::new((tr.max.x - min.x).max(60.0), size * 1.4)), size)
}

/// Whether a rename happens in the title above the content (notes) or in the list row (folders).
fn renames_in_heading(folder: bool) -> bool {
    !folder
}

/// The selection while a note's title is renamed: OneNote's grey.
const HEADING_SELECTED: Color32 = Color32::from_rgb(0xcc, 0xcc, 0xcc);

#[allow(clippy::too_many_arguments)]
fn zoom_text(painter: &egui::Painter, pos: Pos2, text: String, mono: bool, size: f32, c: Color32, wrap: f32, zooming: bool) {
    let q = crate::zoomtext::layout_size(size, zooming);
    let font = if mono { FontId::monospace(q) } else { FontId::proportional(q) };
    let k = if q > 0.0 { size / q } else { 1.0 };
    let galley = painter.layout(text, font, c, wrap / k);
    if k == 1.0 {
        painter.galley(pos, galley, c);
        return;
    }
    let mut shape = Shape::galley(pos, galley, c);
    let t = pos.to_vec2();
    shape.transform(egui::emath::TSTransform::from_translation(t) * egui::emath::TSTransform::from_scaling(k) * egui::emath::TSTransform::from_translation(-t));
    painter.add(shape);
}

/// [v] rounded to the nearest quarter octave (steps of 2^(1/4) ≈ 19 %).
fn quarter_octave(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 { 2f32.powf((v.log2() * 4.0).round() / 4.0) } else { 1.0 }
}

/// What a kind of item is called in the conflict panel.
fn kind_name(v: Option<&serde_json::Value>) -> &'static str {
    match v.map(crate::doc::kind).unwrap_or("") {
        "stroke" => "ink",
        "text" => "text box",
        "image" => "picture",
        "shape" | "glyphs" | "fill" => "shape",
        "tape" => "tape",
        "audio" => "recording",
        _ => "item",
    }
}

/// An item's box `[x0, y0, x1, y1]` in content px, ink width included.
fn item_box(shown: &Shown, page: usize, i: usize) -> Option<[f64; 4]> {
    if let Some(Some(_)) = shown.ink.get(page).and_then(|p| p.get(i)) {
        let b = shown.ink_bounds[page][i];
        return Some([b[0] as f64, b[1] as f64, b[2] as f64, b[3] as f64]);
    }
    if let Some(Item::Image(img)) = shown.note.pages.get(page).and_then(|p| p.items.get(i)) {
        let c = crate::select::image_corners(img.rect, img.angle + img.orientation as f64 * std::f64::consts::FRAC_PI_2);
        return Some(c.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]));
    }
    let v = shown.session.doc().items(page).get(i)?;
    let b = crate::doc::bbox(v)?;
    let pad = v.get("stroke_width").and_then(serde_json::Value::as_f64).unwrap_or(0.0) / 2.0;
    Some([b[0] - pad, b[1] - pad, b[0] + b[2] + pad, b[1] + b[3] + pad])
}

fn union(boxes: impl Iterator<Item = [f64; 4]>) -> Option<[f64; 4]> {
    boxes.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

impl App {
    /// The page under screen point [pos], and the point in its content px. Points beside a page
    /// belong to the nearest one.
    /// The PDF link at screen point [at], if any.
    fn link_at(&self, at: Pos2) -> Option<crate::pdf::LinkTarget> {
        let (page, c) = self.page_at(at)?;
        let shown = self.open.as_ref()?;
        let p = shown.note.pages.get(page)?;
        let links = shown.pdf_links.as_ref()?.get(p.pdf_page?)?;
        links.iter().find_map(|l| {
            let r = crate::search::pdf_box_on_page(l.rect, p.pdf_turn, p.source_size(), &p.rooms);
            (c[0] >= r[0] && c[0] <= r[2] && c[1] >= r[1] && c[1] <= r[3]).then(|| l.target.clone())
        })
    }

    /// Follow a PDF link: a web address opens in the browser, which comes to the front; a page of
    /// the PDF scrolls into view, its top at the window's top, at the same zoom.
    fn follow_link(&mut self, t: crate::pdf::LinkTarget) {
        match t {
            crate::pdf::LinkTarget::Web(url) => {
                self.count("pdf_link_web", false);
                match crate::platform::open_url(&url) {
                    Ok(_) => self.status = format!("Opened {url}"),
                    Err(e) => self.status = format!("Cannot open {url}: {e}"),
                }
            }
            crate::pdf::LinkTarget::Page(pp) => {
                self.count("pdf_link_page", false);
                let Some(i) = self.open.as_ref().and_then(|s| s.note.pages.iter().position(|p| p.pdf_page == Some(pp))) else { return };
                self.scroll_to_page(i, true);
            }
        }
    }

    fn page_at(&self, pos: Pos2) -> Option<(usize, [f64; 2])> {
        let s = self.scale;
        let (i, r) = self.layout.iter().enumerate().min_by(|(_, a), (_, b)| {
            let d = |r: &Rect| if pos.y < r.min.y { r.min.y - pos.y } else if pos.y > r.max.y { pos.y - r.max.y } else { 0.0 };
            d(a).total_cmp(&d(b))
        })?;
        // Right after a note switch the layout is still the old note's (see current_page).
        if self.open.as_ref().is_some_and(|o| i >= o.note.pages.len()) {
            return None;
        }
        Some((i, [((pos.x - r.min.x) / s) as f64, ((pos.y - r.min.y) / s) as f64]))
    }

    /// The open note's pages as laid out at zoom 1 (as the canvas draws them: header, margin, gap).
    fn page_layout(&self) -> Option<crate::pagefit::Layout> {
        let shown = self.open.as_ref()?;
        let (mut y, mut pages, mut w) = (96.0f32, Vec::new(), 0.0f32);
        for p in &shown.note.pages {
            let (pw, ph) = ((p.width + p.insets[0] + p.insets[2]) as f32 * BASE, (p.height + p.insets[1] + p.insets[3]) as f32 * BASE);
            pages.push([40.0, y, 40.0 + pw, y + ph]);
            y += ph + PAGE_GAP;
            w = w.max(pw);
        }
        Some(crate::pagefit::Layout { pages, content: [w + 80.0, y + 40.0], center_x: !shown.note.canvas })
    }

    /// J / K: fit the page in view into the window, or, when it is already, go on a page ([dir]).
    /// 5G or 5gg: page 5, fitted (INTENTIONS 106).
    fn page_number(&mut self, n: u32) {
        let Some(l) = self.page_layout() else { return };
        let vp = [self.canvas_rect.width(), self.canvas_rect.height()];
        if vp[0] <= 0.0 || vp[1] <= 0.0 {
            return;
        }
        if let Some((z, o)) = crate::pagefit::numbered(&l, vp, n) {
            self.view.fly_to(z, o);
        }
    }

    /// gg and G: the first or the last page, fitted (INTENTIONS 104).
    fn page_edge(&mut self, last: bool) {
        let Some(l) = self.page_layout() else { return };
        let vp = [self.canvas_rect.width(), self.canvas_rect.height()];
        if vp[0] <= 0.0 || vp[1] <= 0.0 {
            return;
        }
        // The first page with its page markers above it, when they are shown (owner's screenshot).
        let markers = !last && self.settings.show_bookmarks && self.open.as_ref().is_some_and(|s| !s.note.canvas) && !l.pages.is_empty();
        let to = if markers { Some(crate::pagefit::first_with_room(&l, vp, crate::markers::FREE)) } else { crate::pagefit::edge(&l, vp, last) };
        if let Some((z, o)) = to {
            self.view.fly_to(z, o);
        }
    }

    pub(super) fn page_step(&mut self, dir: i32) {
        let Some(l) = self.page_layout() else { return };
        let vp = [self.canvas_rect.width(), self.canvas_rect.height()];
        if vp[0] <= 0.0 || vp[1] <= 0.0 {
            return;
        }
        if let Some((z, o)) = crate::pagefit::step_by(&l, self.view.rest(), vp, dir) {
            self.view.fly_to(z, o);
        }
    }

    /// Where something inserted without a place goes: the middle of the view.
    fn insert_point(&self, at: Option<Pos2>) -> Option<(usize, [f64; 2])> {
        let at = at.filter(|p| self.canvas_rect.contains(*p)).unwrap_or(self.canvas_rect.center());
        self.page_at(at)
    }

    fn page_width(&self, page: usize) -> f64 {
        self.open.as_ref().and_then(|s| s.note.pages.get(page)).map_or(1240.0, |p| p.width)
    }

    fn insert_png(&mut self, png: Vec<u8>, w: u32, h: u32, at: Option<Pos2>) {
        let Some((page, c)) = self.insert_point(at) else {
            self.status = "Open a note to put the picture in".into();
            return;
        };
        let Some(shown) = self.open.as_ref() else { return };
        let (ops, index) = crate::editor::image_ops(shown.session.doc(), page, png, w, h, c);
        if self.edit(ops) {
            self.sel = Some(Selection { page, items: vec![index] });
        }
    }

    fn insert_picture_file(&mut self, path: &Path, at: Option<Pos2>) {
        match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| crate::editor::to_png(&b)) {
            Ok((png, w, h)) => self.insert_png(png, w, h, at),
            Err(e) => self.status = format!("{}: {e}", path.display()),
        }
    }

    /// Insert picture: the desktop's file dialog, on a thread.
    fn ask_picture(&mut self) {
        let start = self.target_folder();
        self.picture_dialog = self.file_dialog(start, "Insert picture", "Pictures", Pick::Picture);
    }

    /// The desktop's file dialog for one file of kind [pick], on a thread; without one, the
    /// built-in browser. The answer comes back with how long it took (see [App::dialog_answer]).
    fn file_dialog(&mut self, start: PathBuf, title: &'static str, filter: &'static str, pick: Pick) -> Option<Receiver<(Option<PathBuf>, Duration)>> {
        // In the home folder, whatever is picked (INTENTIONS 68); [start] without one.
        let start = crate::platform::dialog_start(crate::platform::home(), &start);
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() || std::env::var_os("ONECOAT_NO_PORTAL").is_some() {
            self.browser = Some(Browser::picking(start, pick));
            return None;
        }
        let exts: Vec<String> = pick.exts().iter().flat_map(|e| [e.to_string(), e.to_uppercase()]).collect();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let t = Instant::now();
            let p = rfd::FileDialog::new().set_directory(start).set_title(title).add_filter(filter, &exts).pick_file();
            if debug() {
                eprintln!("onecoat: file dialog returned {p:?} after {:?}", t.elapsed());
            }
            let _ = tx.send((p, t.elapsed()));
        });
        self.status = "Waiting for the file dialog…".into();
        Some(rx)
    }

    /// What a file dialog asked for by [App::file_dialog] answered, if it has: the file picked.
    /// An empty answer almost at once means nobody was asked (the portal has no file chooser):
    /// the built-in browser opens instead.
    fn dialog_answer(&mut self, ctx: &egui::Context, rx: &Receiver<(Option<PathBuf>, Duration)>, pick: Pick) -> Option<Option<PathBuf>> {
        match rx.try_recv() {
            Ok((Some(p), _)) => {
                self.status.clear();
                Some(Some(p))
            }
            Ok((None, took)) if took < Duration::from_millis(700) => {
                let start = crate::platform::dialog_start(crate::platform::home(), &self.target_folder());
                self.browser = Some(Browser::picking(start, pick));
                self.status.clear();
                Some(None)
            }
            Ok((None, _)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.status.clear();
                Some(None)
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                None
            }
        }
    }

    /// Pasted text that is not a picture's file: a new text box in the middle of the view.
    fn paste_text(&mut self, text: &str, at: Option<Pos2>) {
        let Some((page, c)) = self.insert_point(at) else { return };
        let width = (self.page_width(page) - c[0]).clamp(200.0, 900.0);
        let item = crate::doc::text_item(c, width, text.trim_end(), 13.0, [0, 0, 0, 255]);
        let Some(shown) = self.open.as_ref() else { return };
        let index = shown.session.doc().items(page).len();
        if self.edit(vec![crate::ops::Op::Add { page, at: index, item }]) {
            self.sel = Some(Selection { page, items: vec![index] });
        }
    }

    fn delete_selection(&mut self) {
        let (Some(sel), Some(shown)) = (self.sel.take(), self.open.as_ref()) else { return };
        let ops = crate::editor::delete_ops(shown.session.doc(), sel.page, &sel.items);
        self.edit(ops);
    }

    /// Keys and clipboard while no text field has the keyboard.
    fn edit_keys(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.focused().is_some()) || self.open.is_none() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        for e in events {
            match e {
                egui::Event::PasteImage(img) => {
                    let [w, h] = img.resolution();
                    let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                    if self.clip.as_ref().is_some_and(|(_, m)| *m == ClipMark::Picture([w, h], pixel_hash(&rgba))) {
                        self.paste_clip(pointer);
                        continue;
                    }
                    self.count("paste_picture", true);
                    match crate::editor::png(&rgba, w as u32, h as u32) {
                        Ok(png) => {
                            self.insert_png(png, w as u32, h as u32, pointer);
                            self.tool = crate::editor::tool_after_paste(self.tool, true);
                        }
                        Err(e) => self.status = format!("Cannot paste the picture: {e}"),
                    }
                }
                egui::Event::Copy => self.copy_items(ctx, false, true),
                egui::Event::Cut => self.copy_items(ctx, true, true),
                egui::Event::Paste(text) if self.clip.as_ref().is_some_and(|(_, m)| matches!(m, ClipMark::Text(t) if t.trim() == text.trim())) => {
                    self.paste_clip(pointer)
                }
                egui::Event::Paste(text) => match crate::editor::pasted_path(&text) {
                    Some(p) if crate::editor::is_picture(&p) => {
                        self.count("paste_picture", true);
                        self.insert_picture_file(&p, pointer);
                        self.tool = crate::editor::tool_after_paste(self.tool, true);
                    }
                    _ if !text.trim().is_empty() => {
                        self.count("paste_text", true);
                        self.paste_text(&text, pointer)
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        use egui::{Key, Modifiers as M};
        // The other keys are shortcuts, see [App::shortcuts]; Ctrl+Shift+Z is a second Redo.
        let (mut redo, mut delete, mut escape) = (false, false, false);
        let [redo_b, delete_b, escape_b] = [Action::RedoAlt, Action::DeleteSelection, Action::Deselect].map(|a| self.settings.binding(a));
        ctx.input_mut(|i| {
            redo = crate::keyseq::take(&mut i.events, &redo_b);
            delete = crate::keyseq::take(&mut i.events, &delete_b) || i.consume_key(M::NONE, Key::Backspace);
            escape = crate::keyseq::take(&mut i.events, &escape_b);
        });
        if redo {
            self.undo_redo(false);
        }
        if delete {
            self.delete_selection();
        }
        if escape {
            if self.sel.is_none() && self.gesture.is_none() {
                self.search = None;
            }
            self.sel = None;
            self.gesture = None;
        }
    }

    /// Start typing into a text box: [index] an existing one on [page], or a new one at [pos].
    fn start_typing(&mut self, page: usize, index: Option<usize>, pos: [f64; 2]) {
        self.commit_typing();
        let Some(shown) = self.open.as_ref() else { return };
        let width = (self.page_width(page) - pos[0]).clamp(160.0, 700.0);
        let mut t = Typing { page, index: None, original: None, pos, width, text: String::new(), point_size: 13.0, rgba: [0, 0, 0, 255] };
        if let Some(i) = index {
            let v = shown.session.doc().items(page).get(i).cloned();
            if let (Some(v), Some(Item::Text(tx))) = (v, shown.note.pages.get(page).and_then(|p| p.items.get(i))) {
                t = Typing { page, index: Some(i), original: Some(v), pos: [tx.x, tx.y], width: tx.width, text: tx.text.clone(), point_size: tx.point_size, rgba: tx.rgba };
            }
        }
        self.typing = Some(t);
        self.typing_focus = true;
        self.sel = None;
        self.box_vim.insert_mode();
        self.box_undo = BoxUndo::default();
    }

    /// Put what was typed into the note.
    fn commit_typing(&mut self) {
        let Some(t) = self.typing.take() else { return };
        let empty = t.text.trim().is_empty();
        let ops = match (t.index, t.original) {
            (Some(at), Some(old)) if empty => vec![crate::ops::Op::Remove { page: t.page, at, item: old }],
            (Some(at), Some(old)) => {
                if old.get("text").and_then(serde_json::Value::as_str) == Some(t.text.as_str()) {
                    return;
                }
                let new = crate::doc::with_text(&old, &t.text);
                vec![crate::ops::Op::Replace { page: t.page, at, old, new }]
            }
            _ if empty => return,
            _ => {
                let Some(shown) = self.open.as_ref() else { return };
                let at = shown.session.doc().items(t.page).len();
                vec![crate::ops::Op::Add { page: t.page, at, item: crate::doc::text_item(t.pos, t.width, &t.text, t.point_size, t.rgba) }]
            }
        };
        self.edit(ops);
    }

    /// The text box being typed into, over the page.
    fn typing_box(&mut self, ctx: &egui::Context) {
        let Some(t) = self.typing.as_mut() else { return };
        let Some(r) = self.layout.get(t.page) else { return };
        let s = self.scale;
        let at = r.min + Vec2::new(t.pos[0] as f32 * s, t.pos[1] as f32 * s);
        let size = (t.point_size * 150.0 / 72.0) as f32 * s;
        let mono = t.original.as_ref().and_then(|o| o.get("font_face")).is_none() && t.original.is_some();
        let font = if mono { FontId::monospace(size) } else { FontId::proportional(size) };
        let mut lost = false;
        let focus = std::mem::take(&mut self.typing_focus);
        let w = t.width as f32 * s;
        let clip = self.canvas_rect;
        let edit_id = egui::Id::unique("onecoat-typing-edit");
        let vim_on = self.settings.vim_editing;
        if vim_on && !focus {
            lost |= box_vim_keys(ctx, edit_id, &mut t.text, &mut self.box_vim, &mut self.box_undo);
        }
        let block = vim_on && self.box_vim.block_caret();
        egui::Area::new(egui::Id::unique("onecoat-typing")).fixed_pos(at).order(egui::Order::Foreground).default_width(w).constrain(false).show(ctx, |ui| {
            // Only over the note: a box scrolled up past the top does not cover the toolbar.
            ui.set_clip_rect(clip);
            // Exactly the box's width, so the text wraps where it will be drawn.
            ui.set_min_width(w);
            ui.set_max_width(w);
            if block {
                // Vim's normal mode: a block on the character instead of egui's line.
                ui.visuals_mut().text_cursor.stroke.color = Color32::TRANSPARENT;
            }
            let edit = egui::TextEdit::multiline(&mut t.text)
                .id(edit_id)
                // With vim keys Escape is vim's (normal mode), not "leave the box" (egui's).
                .event_filter(egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, tab: false, escape: vim_on })
                .font(font)
                .text_color(color(t.rgba))
                .desired_width(w)
                .desired_rows(1)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .background_color(Color32::TRANSPARENT);
            let out = edit.show(ui);
            let resp = out.response.clone();
            if block {
                if let Some(r) = out.cursor_range {
                    let at: usize = r.primary.index.into();
                    let galley = &out.galley;
                    let a = galley.pos_from_cursor(egui::text::CCursor::new(at));
                    let b = galley.pos_from_cursor(egui::text::CCursor::new(at + 1));
                    let wide = if (b.min.y - a.min.y).abs() < 0.5 && b.min.x > a.min.x { b.min.x - a.min.x } else { a.height() * 0.5 };
                    let rect = egui::Rect::from_min_size(out.galley_pos + a.min.to_vec2(), Vec2::new(wide, a.height()));
                    ui.painter().rect_filled(rect, 0.0, color(t.rgba).gamma_multiply(0.45));
                }
            }
            let frame = resp.rect.expand(3.0);
            ui.painter().add(Shape::dashed_line(&[frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom(), frame.left_top()], Stroke::new(1.0, ACCENT), 4.0, 3.0));
            if focus {
                resp.request_focus();
            }
            lost = resp.lost_focus();
        });
        if lost {
            self.commit_typing();
        }
    }

    /// The conflict panel: items both devices changed are on the page twice (theirs just above
    /// yours); here the user can keep one of them, or both (md/sync_concept.md §8.4). Editing goes on
    /// meanwhile.
    fn conflict_panel(&mut self, root: &mut egui::Ui) {
        let Some(shown) = self.open.as_ref() else { return };
        let conflicts = shown.session.conflicts().to_vec();
        let can_undo = shown.session.can_undo_merge();
        if conflicts.is_empty() {
            self.hot_conflict = None;
            return;
        }
        let mut settle: Option<(usize, Choice)> = None;
        let mut undo_merge = false;
        self.hot_conflict = None;
        egui::Panel::right("conflicts").default_size(320.0).frame(egui::Frame::new().fill(Color32::from_rgb(0xfd, 0xf6, 0xe3)).inner_margin(12)).show(root, |ui| {
            ui.label(egui::RichText::new("Changed on another device too").strong().size(16.0));
            ui.add_space(4.0);
            ui.label("Everything that could be combined was combined. These items were changed here and there, so both versions are on the page: theirs (blue) just above yours (orange). Keep one, or both.");
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(ui.available_height() - 70.0).show(ui, |ui| {
                for (i, c) in conflicts.iter().enumerate() {
                    let what = kind_name(Some(&c.mine));
                    let resp = ui.group(|ui| {
                        ui.label(egui::RichText::new(format!("Page {}: {what}", c.page + 1)).strong());
                        ui.horizontal(|ui| {
                            if ui.button(egui::RichText::new("Keep mine").color(YOURS)).clicked() {
                                settle = Some((i, Choice::Mine));
                            }
                            if ui.button(egui::RichText::new("Keep theirs").color(THEIRS)).clicked() {
                                settle = Some((i, Choice::Theirs));
                            }
                            if ui.button("Keep both").clicked() {
                                settle = Some((i, Choice::Both));
                            }
                        });
                    });
                    if resp.response.hovered() || ui.rect_contains_pointer(resp.response.rect) {
                        self.hot_conflict = Some(i);
                    }
                }
            });
            ui.add_space(8.0);
            if can_undo
                && ui
                    .button("Undo the merge")
                    .on_hover_text("This note goes back to your version; the other device's version is saved as a copy next to it (\"… (other device)\")")
                    .clicked()
            {
                undo_merge = true;
            }
        });
        if let Some((i, choice)) = settle {
            let Some(shown) = self.open.as_mut() else { return };
            match shown.session.settle(i, choice) {
                Ok(()) => {
                    self.ink_gen += 1;
                    shown.reshape(None, self.ink_gen);
                    self.sel = None;
                    self.save_at = Some(Instant::now() + SAVE_DELAY);
                }
                Err(e) => self.status = e,
            }
        }
        if undo_merge {
            self.undo_merge();
        }
    }

    /// Take the last merge back: this note is mine again, theirs goes to a copy.
    fn undo_merge(&mut self) {
        let Some(shown) = self.open.as_mut() else { return };
        let outcome = shown.session.undo_merge();
        let failed = matches!(outcome, Outcome::Error(_));
        self.ink_gen += 1;
        shown.reshape(None, self.ink_gen);
        self.sel = None;
        self.after_sync(outcome);
        if !failed {
            self.status = "The merge was undone: the other device's version is saved as a copy next to this note".into();
            self.lib = scan(&self.root);
        }
    }

    /// The bar above the page for what needs an answer: manual saving found the file changed,
    /// the file is gone, or a merge can be undone.
    fn sync_bar(&mut self, root: &mut egui::Ui) {
        let Some(shown) = self.open.as_ref() else { return };
        let (changed, gone, merged) = (shown.session.changed_on_disk(), shown.session.gone(), shown.session.can_undo_merge() && shown.session.conflicts().is_empty());
        if !(changed || gone || merged) {
            return;
        }
        #[derive(PartialEq)]
        enum Do {
            Nothing,
            Overwrite,
            Reload,
            Discard,
            UndoMerge,
        }
        let mut what = Do::Nothing;
        egui::Panel::top("sync-bar").frame(egui::Frame::new().fill(Color32::from_rgb(0xfd, 0xf6, 0xe3)).inner_margin(egui::Margin::symmetric(12, 6))).show(root, |ui| {
            ui.horizontal(|ui| {
                if gone {
                    ui.label("This note's file is gone (deleted or moved elsewhere).");
                    if ui.button("Save it again").clicked() {
                        what = Do::Overwrite;
                    }
                    if ui.button("Close it").clicked() {
                        what = Do::Discard;
                    }
                } else if changed {
                    ui.label("The file was changed elsewhere while you have unsaved edits.");
                    if ui.button("Save (overwrite theirs)").clicked() {
                        what = Do::Overwrite;
                    }
                    if ui.button("Reload (discard mine)").clicked() {
                        what = Do::Reload;
                    }
                } else {
                    ui.label("Changes from another device were merged into this note.");
                    if ui.button("Undo the merge").on_hover_text("This note goes back to your version; the other device's version is saved as a copy next to it").clicked() {
                        what = Do::UndoMerge;
                    }
                }
            });
        });
        let Some(shown) = self.open.as_mut() else { return };
        match what {
            Do::Nothing => {}
            Do::Overwrite => {
                if let Some(rx) = shown.saving.take() {
                    // Settle the save running in the background first.
                    if let Ok(done) = rx.recv() {
                        shown.session.finish_save(done);
                    }
                }
                let o = shown.session.force_save();
                self.after_sync(o);
                self.lib = scan(&self.root);
            }
            Do::Reload => {
                let o = shown.session.reload();
                self.after_sync(o);
            }
            Do::Discard => {
                self.open = None;
                self.selected = None;
                self.status.clear();
            }
            Do::UndoMerge => self.undo_merge(),
        }
    }
}

const YOURS: Color32 = Color32::from_rgb(0xd0, 0x6a, 0x00);
const THEIRS: Color32 = Color32::from_rgb(0x15, 0x65, 0xc0);
/// Screen points from an image's corner within which a press grabs its resize handle.
const HANDLE: f32 = 9.0;

/// How a colour shows on a swatch: highlighters at their strength over white.
fn swatch_color(kind: Kind, c: [u8; 3]) -> Color32 {
    match kind {
        Kind::Highlighter => {
            let k = crate::draw::HIGHLIGHTER_ALPHA as f32;
            let mix = |v: u8| (255.0 * (1.0 - k) + v as f32 * k).round() as u8;
            Color32::from_rgb(mix(c[0]), mix(c[1]), mix(c[2]))
        }
        _ => Color32::from_rgb(c[0], c[1], c[2]),
    }
}

/// Colour swatches, eight to a row, each named on hover; [current] is ringed. Returns the one clicked.
fn swatch_grid(ui: &mut egui::Ui, kind: Kind, colors: &[([u8; 3], String)], current: [u8; 3]) -> Option<[u8; 3]> {
    let mut clicked = None;
    for row in colors.chunks(8) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (c, name) in row {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                let sw = r.shrink(3.0);
                ui.painter().rect_filled(sw, 3.0, swatch_color(kind, *c));
                ui.painter().rect_stroke(sw, 3.0, Stroke::new(1.0, Color32::from_gray(170)), StrokeKind::Inside);
                if *c == current {
                    ui.painter().rect_stroke(r, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
                } else if resp.hovered() {
                    ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, Color32::from_gray(120)), StrokeKind::Inside);
                }
                if resp.on_hover_text(name).clicked() {
                    clicked = Some(*c);
                }
            }
        });
    }
    clicked
}

/// The stroke being drawn, as it will look (the pencil's grain comes once it is put down).
/// The stroke item [b] makes of [points], as it will be read back from the note.
fn wet_item(b: &Brush, points: &[[f64; 3]], clock: &[(f64, [f64; 2])], scale: f32) -> Option<crate::note::Stroke> {
    let item = crate::draw::stroke_timed(b, points, &crate::draw::times_along(points, clock), scale as f64);
    let note = Note::from_parts(&serde_json::json!({"format": "xnote", "pages": [{"width": 1.0, "height": 1.0, "items": [item]}]}), HashMap::new()).ok()?;
    match note.pages.into_iter().next()?.items.into_iter().next()? {
        Item::Stroke(st) => Some(st),
        _ => None,
    }
}

/// The pencil stroke being drawn, built live (inkwork::WetWorker), and kept on screen a moment
/// after it is put down, until its finished shape is ready.
#[derive(Default)]
struct Wet {
    /// Which stroke: a new number for every stroke drawn.
    stroke: u64,
    drawing: bool,
    page: usize,
    /// Points sent to be built.
    sent: usize,
    rgb: [u8; 3],
    opacity: f32,
    /// The newest build on screen: how many points it covers, its texture and where it goes
    /// (content px).
    shown: Option<(usize, egui::TextureHandle, Rect)>,
    /// The item the stroke became when put down, and when.
    put_down: Option<(usize, usize, Instant)>,
}

/// The wet pencil image to draw: [tex] over [area] (content px) of [page], built from [points].
#[derive(Clone)]
struct WetDrawn {
    page: usize,
    points: usize,
    tex: egui::TextureHandle,
    area: Rect,
}

impl Wet {
    fn drawn(&self) -> Option<WetDrawn> {
        let (points, tex, area) = self.shown.as_ref()?;
        Some(WetDrawn { page: self.page, points: *points, tex: tex.clone(), area: *area })
    }

    /// The wet image of the pencil stroke being drawn now; None while drawing with another tool
    /// (the last pencil stroke's image is kept for [settling] and must not show over a pen stroke).
    fn live(&self) -> Option<WetDrawn> {
        if self.drawing { self.drawn() } else { None }
    }

    /// The wet image, for the item at [page], [item] just put down whose shape isn't built yet.
    fn settling(&self, page: usize, item: usize) -> Option<WetDrawn> {
        let (p, i, at) = self.put_down?;
        (p == page && i == item && at.elapsed() < Duration::from_secs(3)).then(|| self.drawn()).flatten()
    }
}

/// Each frame: send the pencil stroke being drawn to be built when it has new points, and take
/// the newest build.
#[allow(clippy::too_many_arguments)]
fn wet_step(wet: &mut Wet, worker: &crate::inkwork::WetWorker, gesture: &Option<Gesture>, tool: Tool, brushes: &[Brush], px: f32, ctx: &egui::Context, gpu: &mut crate::gpupencil::GpuStrokes, gpu_on: bool) {
    match gesture {
        Some(Gesture::Draw { page, points }) if tool == Tool::Draw(Kind::Pencil) => {
            if !wet.drawing || points.len() < wet.sent || *page != wet.page {
                wet.stroke += 1;
                wet.drawing = true;
                wet.page = *page;
                wet.sent = 0;
                wet.shown = None;
                wet.put_down = None;
            }
            if points.len() > wet.sent {
                if let Some(st) = wet_item(&brushes[Kind::Pencil as usize], points, &[], 1.0) {
                    wet.rgb = [st.rgba[0], st.rgba[1], st.rgba[2]];
                    wet.opacity = crate::pencil::shown_opacity(st.rgba[3]);
                    worker.submit(crate::inkwork::WetJob { id: wet.stroke, points: points.len(), ribbon: ink::ribbon(&st), px, gpu: gpu_on });
                }
                wet.sent = points.len();
            }
        }
        _ => wet.drawing = false,
    }
    if let Some(d) = worker.finished() {
        if d.id == wet.stroke && wet.shown.as_ref().is_none_or(|s| s.0 <= d.points) {
            let (rgba, [w, h], (x0, y0, cpx)) = match d.built {
                crate::inkwork::Built::Plan(plan) => {
                    let rgba = gpu.draw(&plan, wet.rgb, wet.opacity).unwrap_or_else(|| crate::pencil::pencil_rgba(&plan.raster(), wet.rgb, wet.opacity));
                    (rgba, plan.size(), plan.place())
                }
                crate::inkwork::Built::Coverage(c) => (crate::pencil::pencil_rgba(&c, wet.rgb, wet.opacity), [c.width, c.height], (c.x0, c.y0, c.px)),
                crate::inkwork::Built::Mesh(_) => return,
            };
            let pixels: Vec<Color32> = rgba.into_iter().map(|[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
            let image = egui::ColorImage::new([w, h], pixels);
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            let area = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(w as f32 * cpx, h as f32 * cpx));
            let tex = match wet.shown.take() {
                Some((_, mut tex, _)) => {
                    tex.set(image, options);
                    tex
                }
                None => ctx.load_texture("wet-pencil", image, options),
            };
            wet.shown = Some((d.points, tex, area));
        }
    }
}

fn wet_stroke(p: &egui::Painter, b: &Brush, points: &[[f64; 3]], clock: &[(f64, [f64; 2])], rect: Rect, s: f32) {
    // The speed pen thins as it is drawn, from the pointer's timing so far.
    let Some(st) = wet_item(b, points, clock, s) else { return };
    let st = &st;
    // Pencil is drawn as the graphite's average tone until it is put down and gets its grain.
    let alpha = if crate::pencil::is_pencil(st) { crate::pencil::WET } else { st.highlighter_alpha.unwrap_or(1.0) as f32 * st.rgba[3] as f32 / 255.0 };
    let mesh_of = ink::aa_mesh(&ink::ribbon(st), 1.0 / s);
    let mut mesh = Mesh::default();
    for (q, cov) in mesh_of.pos.iter().zip(&mesh_of.cov) {
        let a = (alpha * cov * 255.0).round().clamp(0.0, 255.0) as u8;
        mesh.colored_vertex(Pos2::new(rect.min.x + q[0] * s, rect.min.y + q[1] * s), Color32::from_rgba_unmultiplied(st.rgba[0], st.rgba[1], st.rgba[2], a));
    }
    mesh.indices.extend_from_slice(&mesh_of.idx);
    p.add(Shape::mesh(mesh));
}

/// The speed pen's sliders, as xnotes' pen menu has them (THINNING, SMOOTHING, TOP SPEED, each
/// 0 to 100, and the width), with a sample line written slow, fast, slow that shows the result.
/// Whether anything changed, and whether a slider was let go.
pub(crate) fn speed_pen_ui(ui: &mut egui::Ui, sp: &mut crate::draw::SpeedPen, width: &mut f64, de: bool, rgba: [u8; 4]) -> (bool, bool) {
    let t = |en: &'static str, g: &'static str| if de { g } else { en };
    let (mut changed, mut done) = (false, false);
    ui.label(egui::RichText::new(t("Speed pen", "Geschwindigkeitsfüller")).strong());
    let mut row = |ui: &mut egui::Ui, v: f64, name: &str, tip: &str| -> Option<f64> {
        let mut x = v;
        let r = ui.add(egui::Slider::new(&mut x, 0.0..=100.0).text(name).fixed_decimals(0)).on_hover_text(tip);
        done |= r.drag_stopped() || (r.changed() && !r.dragged());
        r.changed().then_some(x)
    };
    if let Some(x) = row(ui, sp.thinning(), t("Thinning", "Ausdünnen"), t("How much thinner the line gets when you write fast (xnotes: THINNING)", "Wie viel dünner die Linie beim schnellen Schreiben wird (xnotes: AUSDÜNNEN)")) {
        sp.set_thinning(x);
        changed = true;
    }
    if let Some(x) = row(ui, sp.smoothing_slider(), t("Smoothing", "Glättung"), t("How gently the width changes along the line (xnotes: SMOOTHING)", "Wie sanft sich die Breite entlang der Linie ändert (xnotes: GLÄTTUNG)")) {
        sp.set_smoothing(x);
        changed = true;
    }
    if let Some(x) = row(ui, sp.top_speed(), t("Top speed", "Höchsttempo"), t("How fast you must write for the thinnest line; 50 is xnotes' default (xnotes: TOP SPEED)", "Wie schnell man für die dünnste Linie schreiben muss; 50 ist xnotes' Vorgabe (xnotes: HÖCHSTTEMPO)")) {
        sp.set_top_speed(x);
        changed = true;
    }
    let r = crate::draw::PEN_WIDTH_RANGE;
    let wr = ui.add(egui::Slider::new(width, r).text(t("Width", "Stärke")).step_by(0.5).fixed_decimals(1));
    done |= wr.drag_stopped() || (wr.changed() && !wr.dragged());
    changed |= wr.changed();
    // The sample line: slow at the ends, fast in the middle.
    let (rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 44.0), Sense::hover());
    ui.painter().rect_filled(rect, 3.0, Color32::WHITE);
    // At twice the size, so a thin pen's change shows.
    let (pts, clock) = crate::draw::preview_line(rect.width() as f64 / 2.0, rect.height() as f64 / 2.0);
    // Twice the time too, so on screen it moves as fast as written at full size.
    let clock: Vec<(f64, [f64; 2])> = clock.into_iter().map(|(t, p)| (t * 2.0, p)).collect();
    let b = Brush { kind: Kind::Pen, rgba, width: *width, speed: *sp };
    wet_stroke(&ui.painter().with_clip_rect(rect), &b, &pts, &clock, rect, 2.0);
    if ui.button(t("Reset", "Zurücksetzen")).on_hover_text(t("xnotes' speed pen settings and width 3", "Die Einstellungen von xnotes' Geschwindigkeitsfüller und Stärke 3")).clicked() {
        *sp = crate::draw::SpeedPen::default();
        *width = 3.0;
        changed = true;
        done = true;
    }
    (changed, done)
}

/// The ribbon tabs under the title row, as in OneNote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ribbon {
    Draw,
    Insert,
    View,
    NewHere,
}

/// A tab in the tab row: its name, underlined in the accent colour while chosen.
fn ribbon_tab(ui: &mut egui::Ui, name: &str, on: bool) -> egui::Response {
    let font = FontId::proportional(14.0);
    let w = ui.fonts_mut(|f| f.layout_no_wrap(name.to_string(), font.clone(), Color32::BLACK).size().x);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w + 22.0, 28.0), Sense::click());
    if resp.hovered() && !on {
        ui.painter().rect_filled(rect, 4.0, Color32::from_black_alpha(10));
    }
    let c = if on { Color32::from_gray(20) } else { Color32::from_gray(70) };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, name, font, c);
    if on {
        let line = Rect::from_center_size(Pos2::new(rect.center().x, rect.max.y - 2.0), Vec2::new(w.max(16.0), 3.0));
        ui.painter().rect_filled(line, 1.5, ACCENT);
    }
    resp
}

/// The small two-part box after a note marked for the split view: the half it goes to is white,
/// the other grey (the owner's pictures, INTENTIONS 118).
fn split_mark_icon(p: &egui::Painter, c: Pos2, side: crate::split::Side) {
    let r = Rect::from_center_size(c, Vec2::new(24.0, 18.0));
    let (lh, rh) = (Rect::from_min_max(r.min, Pos2::new(r.center().x, r.max.y)), Rect::from_min_max(Pos2::new(r.center().x, r.min.y), r.max));
    let (on, off) = match side {
        crate::split::Side::Left => (lh, rh),
        crate::split::Side::Right => (rh, lh),
    };
    let round = |left: bool| {
        let k = 4u8;
        if left { egui::CornerRadius { nw: k, sw: k, ne: 0, se: 0 } } else { egui::CornerRadius { nw: 0, sw: 0, ne: k, se: k } }
    };
    p.rect_filled(off, round(off == lh), Color32::from_gray(205));
    p.rect_filled(on, round(on == lh), Color32::WHITE);
    p.rect_stroke(r, 4.0, Stroke::new(1.0, Color32::from_gray(190)), StrokeKind::Inside);
}

/// The thin upright line between groups of ribbon buttons.
/// The toolbar's height, and the pen buttons in it (INTENTIONS 108).
const RIBBON_H: f32 = 64.0;
const PEN_W: f32 = 38.0;
const PEN_H: f32 = 54.0;

/// The grade of the pencil lead drawn in [rgb] ("HB" from "Medium (HB)"), if it is one.
fn pencil_grade(rgb: [u8; 3]) -> Option<&'static str> {
    let (_, name, _) = crate::draw::PENCIL_COLORS.iter().find(|(c, _, _)| *c == rgb)?;
    let (_, rest) = name.split_once('(')?;
    rest.strip_suffix(')')
}
/// Room before the pens, and how far the pen in use sinks (points, about 3 mm).
const PEN_GAP: f32 = 14.0;
const PEN_DOWN: f32 = 6.0;
const PEN_LIFT: f32 = 5.0;

fn ribbon_gap(ui: &mut egui::Ui) {
    ui.add_space(5.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 24.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, Color32::from_gray(205));
    ui.add_space(5.0);
}

fn dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.add(Shape::dashed_line(&pts, stroke, 5.0, 4.0));
}

/// The selection's box on screen, its resize handles (one picture selected), the lasso being
/// drawn, and the items in conflict, for page [pi] whose content box is [rect].
#[allow(clippy::too_many_arguments)]
fn chrome(p: &egui::Painter, shown: &Shown, sel: &Option<Selection>, gesture: &Option<Gesture>, brush: Option<Brush>, wet: Option<WetDrawn>, clock: &[(f64, [f64; 2])], hot: Option<usize>, pi: usize, rect: Rect, s: f32) {
    if let (Some(Gesture::Draw { page, points }), Some(b)) = (gesture, brush) {
        if *page == pi {
            match wet.filter(|w| w.page == pi) {
                // Pencil: the graphite built so far, and a plain line on to the newest points
                // until the next build catches up.
                Some(w) => {
                    p.image(w.tex.id(), Rect::from_min_max(rect.min + w.area.min.to_vec2() * s, rect.min + w.area.max.to_vec2() * s), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    if points.len() > w.points {
                        wet_stroke(p, &b, &points[w.points.saturating_sub(2)..], &[], rect, s);
                    }
                }
                None => wet_stroke(p, &b, points, clock, rect, s),
            }
        }
    }
    let to = |b: [f64; 4]| Rect::from_min_max(Pos2::new(rect.min.x + b[0] as f32 * s, rect.min.y + b[1] as f32 * s), Pos2::new(rect.min.x + b[2] as f32 * s, rect.min.y + b[3] as f32 * s));
    if let Some(sel) = sel.as_ref().filter(|x| x.page == pi) {
        let (shift, resized) = match gesture {
            Some(Gesture::Move { delta, .. }) => (Vec2::new(delta[0] as f32 * s, delta[1] as f32 * s), None),
            Some(Gesture::Resize { rect: r, .. }) => (Vec2::ZERO, Some(*r)),
            _ => (Vec2::ZERO, None),
        };
        let b = match resized {
            Some(r) => Some([r[0], r[1], r[0] + r[2], r[1] + r[3]]),
            None => union(sel.items.iter().filter_map(|&i| item_box(shown, pi, i))),
        };
        if let Some(b) = b {
            let r = to(b).expand(4.0).translate(shift);
            dashed_rect(p, r, Stroke::new(1.2, ACCENT));
            if single_image(shown, sel).is_some() {
                // OneNote's eight small white squares: the corners and the middles of the edges.
                for c in crate::select::handles([r.min.x as f64, r.min.y as f64, r.width() as f64, r.height() as f64]) {
                    let c = Pos2::new(c[0] as f32, c[1] as f32);
                    p.rect(Rect::from_center_size(c, Vec2::splat(HANDLE)), 1.0, Color32::WHITE, Stroke::new(1.2, ACCENT), StrokeKind::Middle);
                }
            }
        }
    }
    if let Some(Gesture::Lasso { page, points }) = gesture {
        if *page == pi && points.len() > 1 {
            let pts: Vec<Pos2> = points.iter().map(|q| Pos2::new(rect.min.x + q[0] as f32 * s, rect.min.y + q[1] as f32 * s)).collect();
            p.add(Shape::dashed_line(&pts, Stroke::new(1.3, ACCENT), 6.0, 4.0));
        }
    }
    // Conflicts: theirs where it is on the page, yours where you had it.
    for (i, c) in shown.session.conflicts().iter().enumerate() {
        let page = c.page.min(shown.note.pages.len().saturating_sub(1));
        if page != pi {
            continue;
        }
        let w = if hot == Some(i) { 2.5 } else { 1.2 };
        if let Some(b) = crate::doc::bbox(&c.theirs) {
            let r = to([b[0], b[1], b[0] + b[2], b[1] + b[3]]).expand(6.0);
            p.rect_stroke(r, 2.0, Stroke::new(w, THEIRS), StrokeKind::Outside);
            p.text(r.left_top() - Vec2::new(0.0, 2.0), egui::Align2::LEFT_BOTTOM, "theirs", FontId::proportional(11.0), THEIRS);
        }
        if let Some(b) = crate::doc::bbox(&c.mine) {
            let r = to([b[0], b[1], b[0] + b[2], b[1] + b[3]]).expand(9.0);
            dashed_rect(p, r, Stroke::new(w, YOURS));
            p.text(r.right_bottom() + Vec2::new(0.0, 2.0), egui::Align2::RIGHT_TOP, "yours", FontId::proportional(11.0), YOURS);
        }
    }
}

/// The selected item when the selection is exactly one picture, with its box.
/// What went onto the system clipboard for the copied items: a paste of the same pastes them.
#[derive(Debug, Clone, PartialEq)]
enum ClipMark {
    Text(String),
    Picture([usize; 2], u64),
}

fn pixel_hash(rgba: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    rgba.hash(&mut h);
    h.finish()
}

fn single_image(shown: &Shown, sel: &Selection) -> Option<(usize, [f64; 4])> {
    let [i] = sel.items[..] else { return None };
    match shown.note.pages.get(sel.page)?.items.get(i)? {
        Item::Image(img) => Some((i, img.rect)),
        _ => None,
    }
}

impl App {
    /// The picture selected alone whose handle is under [at]: (item, handle — corners 0–3
    /// clockwise from the top left, then the top, right, bottom, left edge middles 4–7 — its rect).
    /// The nearest handle wins where they crowd on a small picture.
    fn handle_under(&self, at: Pos2) -> Option<(usize, usize, [f64; 4])> {
        let (page, c) = self.page_at(at)?;
        let sel = self.sel.as_ref().filter(|x| x.page == page)?;
        let (item, r) = single_image(self.open.as_ref()?, sel)?;
        let grab = ((HANDLE + 4.0) / self.scale) as f64;
        let near = |k: &[f64; 2]| ((k[0] - c[0]).abs() <= grab && (k[1] - c[1]).abs() <= grab).then(|| (k[0] - c[0]).hypot(k[1] - c[1]));
        let corner = crate::select::handles(r).iter().enumerate().filter_map(|(i, k)| near(k).map(|d| (i, d))).min_by(|a, b| a.1.total_cmp(&b.1))?.0;
        Some((item, corner, r))
    }

    /// Whether [at] is inside the selection's box (where a drag moves it).
    fn in_selection(&self, at: Pos2) -> bool {
        let Some((page, c)) = self.page_at(at) else { return false };
        let (Some(sel), Some(shown)) = (self.sel.as_ref().filter(|x| x.page == page), self.open.as_ref()) else { return false };
        let pad = 6.0 / self.scale as f64;
        union(sel.items.iter().filter_map(|&i| item_box(shown, page, i))).is_some_and(|b| c[0] >= b[0] - pad && c[0] <= b[2] + pad && c[1] >= b[1] - pad && c[1] <= b[3] + pad)
    }

    /// The resize cursor for handle [corner] (see [crate::select::handles]).
    fn resize_cursor(corner: usize) -> egui::CursorIcon {
        match corner {
            4 | 6 => egui::CursorIcon::ResizeVertical,
            5 | 7 => egui::CursorIcon::ResizeHorizontal,
            c if c.is_multiple_of(2) => egui::CursorIcon::ResizeNwSe,
            _ => egui::CursorIcon::ResizeNeSw,
        }
    }

    /// Right-click on the page: the item under the pointer is selected (unless it is in the
    /// selection already), for the menu of [selection_menu].
    fn right_click(&mut self, at: Pos2) {
        if self.in_selection(at) {
            return;
        }
        // Typing into the flow: the menu formats the selection, or where the caret is put.
        if self.tool == Tool::Text && self.open.as_ref().is_some_and(|s| !s.note.canvas) {
            if self.flow_typing.as_ref().is_none_or(|t| t.selection().is_none()) {
                if let Some((page, c)) = self.page_at(at) {
                    self.flow_click(page, c, false, 1);
                }
            }
            return;
        }
        self.commit_typing();
        let Some((page, c)) = self.page_at(at) else { return };
        let Some(shown) = self.open.as_ref() else { return };
        let Some(p) = shown.note.pages.get(page) else { return };
        let values = shown.session.doc().items(page);
        self.sel = crate::select::hit(&p.items, values, c, 6.0 / self.scale as f64).map(|i| {
            let mut items = vec![i];
            crate::select::with_groups(values, &mut items);
            Selection { page, items }
        });
    }

    /// The right-click menu of what is selected: copy, cut and delete (copy and cut for a
    /// picture alone).
    fn selection_menu(&mut self, resp: &egui::Response) {
        if self.sel.is_none() {
            return;
        }
        let picture = self.open.as_ref().zip(self.sel.as_ref()).and_then(|(sh, sel)| single_image(sh, sel)).is_some();
        let ctx = resp.ctx.clone();
        resp.context_menu(|ui| {
            let (copy, cut) = if picture {
                (self.tr("Copy picture", "Bild kopieren"), self.tr("Cut picture", "Bild ausschneiden"))
            } else {
                (self.tr("Copy", "Kopieren"), self.tr("Cut", "Ausschneiden"))
            };
            if ui.button(format!("{copy}    Ctrl+C")).clicked() {
                self.copy_items(&ctx, false, false);
                ui.close();
            }
            if ui.button(format!("{cut}    Ctrl+X")).clicked() {
                self.copy_items(&ctx, true, false);
                ui.close();
            }
            ui.separator();
            if ui.button(format!("{}    {}", self.tr("Delete", "Löschen"), self.tr("Del", "Entf"))).clicked() {
                self.count("delete_selection", false);
                self.delete_selection();
                ui.close();
            }
        });
    }

    /// The picture selected alone onto the system clipboard (Ctrl+V pastes it back, here or in
    /// other programs). False when there is none or it cannot be read.
    fn copy_picture(&mut self, ctx: &egui::Context) -> Option<ClipMark> {
        let (shown, sel) = self.open.as_ref().zip(self.sel.as_ref())?;
        let (item, _) = single_image(shown, sel)?;
        let Some(Item::Image(img)) = shown.note.pages.get(sel.page).and_then(|p| p.items.get(item)) else { return None };
        let Some(rgba) = shown.note.assets.get(&img.asset).and_then(|b| image::load_from_memory(b).ok()).map(|i| i.to_rgba8()) else {
            self.status = "Cannot copy the picture: it does not read".into();
            return None;
        };
        let size = [rgba.width() as usize, rgba.height() as usize];
        ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()));
        self.status = self.tr("Picture copied", "Bild kopiert").into();
        Some(ClipMark::Picture(size, pixel_hash(rgba.as_raw())))
    }

    /// Ctrl+C / Ctrl+X on a selection: its items kept for pasting on any page of either note
    /// (INTENTIONS 141); a picture alone also goes onto the system clipboard as a picture, other
    /// items as text (the text boxes' text).
    fn copy_items(&mut self, ctx: &egui::Context, cut: bool, key: bool) {
        let Some((shown, sel)) = self.open.as_ref().zip(self.sel.as_ref()) else { return };
        if sel.items.is_empty() {
            return;
        }
        let clip = crate::clip::Clip::take(shown.session.doc(), sel.page, &sel.items);
        let n = clip.items.len();
        let mark = if single_image(shown, sel).is_some() {
            self.count(if cut { "cut_picture" } else { "copy_picture" }, key);
            let Some(mark) = self.copy_picture(ctx) else { return };
            mark
        } else {
            self.count(if cut { "cut_items" } else { "copy_items" }, key);
            let text = clip.text();
            ctx.copy_text(text.clone());
            let german = self.settings.language == crate::when::Language::German;
            self.status = match (cut, german) {
                (false, false) => format!("Copied {n} item{}", if n == 1 { "" } else { "s" }),
                (false, true) => format!("{n} Element{} kopiert", if n == 1 { "" } else { "e" }),
                (true, false) => format!("Cut {n} item{}", if n == 1 { "" } else { "s" }),
                (true, true) => format!("{n} Element{} ausgeschnitten", if n == 1 { "" } else { "e" }),
            };
            ClipMark::Text(text)
        };
        self.clip = Some((clip, mark));
        if cut {
            self.delete_selection();
        }
    }

    /// Ctrl+V of items copied here: on top of the page under the pointer (else the middle of the
    /// view), centred there and selected, the hand ready to drag them into place.
    fn paste_clip(&mut self, at: Option<Pos2>) {
        let Some((page, c)) = self.insert_point(at) else { return };
        let (Some(shown), Some((clip, _))) = (self.open.as_ref(), self.clip.as_ref()) else { return };
        let (ops, items) = clip.paste_ops(shown.session.doc(), page, c);
        self.count("paste_items", true);
        if self.edit(ops) {
            self.sel = Some(Selection { page, items });
            self.tool = crate::editor::tool_after_paste(self.tool, true);
        }
    }

    /// A dragged selection let go at [at] (screen): moved, or with Ctrl copied, to the page under
    /// it, in this note or in the note beside it (INTENTIONS 141). [from] is where the drag
    /// started on [page], in its content px.
    fn drop_selection(&mut self, page: usize, from: [f64; 2], delta: [f64; 2], copy: bool) {
        let Some(sel) = self.sel.clone() else { return };
        let Some(r) = self.layout.get(page).copied() else { return };
        let s = self.scale;
        let at = r.min + Vec2::new((from[0] + delta[0]) as f32 * s, (from[1] + delta[1]) as f32 * s);
        let Some(shown) = self.open.as_ref() else { return };
        let doc = shown.session.doc();
        let other = self.split.as_ref().is_some_and(|(_, p)| p.canvas_rect.contains(at) && !self.canvas_rect.contains(at));
        if other {
            let clip = crate::clip::Clip::take(doc, page, &sel.items);
            let mut done = false;
            self.with_parked(|app| {
                let Some((target, q)) = app.page_at(at) else { return };
                let Some(shown) = app.open.as_ref() else { return };
                let (ops, items) = clip.paste_shifted(shown.session.doc(), target, q[0] - from[0], q[1] - from[1]);
                if app.edit(ops) {
                    app.sel = Some(Selection { page: target, items });
                    done = true;
                }
            });
            self.count(if copy { "drag_copy_note" } else { "drag_move_note" }, false);
            if done && !copy {
                let Some(shown) = self.open.as_ref() else { return };
                let ops = crate::editor::delete_ops(shown.session.doc(), page, &sel.items);
                self.sel = None;
                self.edit(ops);
            }
            return;
        }
        let target = self.page_at(at).map_or(page, |(p, _)| p);
        if target == page && !copy {
            let ops = crate::editor::move_ops(doc, page, &sel.items, delta[0], delta[1]);
            self.edit(ops);
            return;
        }
        let q = self.to_page(target, at);
        let (dx, dy) = (q[0] - from[0], q[1] - from[1]);
        let (ops, items) = if copy {
            crate::clip::Clip::take(doc, page, &sel.items).paste_shifted(doc, target, dx, dy)
        } else {
            crate::clip::move_to_page_ops(doc, page, &sel.items, target, dx, dy)
        };
        self.count(if copy { "drag_copy_page" } else { "drag_move_page" }, false);
        if self.edit(ops) {
            self.sel = Some(Selection { page: target, items });
        }
    }

    /// [pos] in the content px of [page] (even outside it).
    fn to_page(&self, page: usize, pos: Pos2) -> [f64; 2] {
        let r = self.layout.get(page).copied().unwrap_or(Rect::ZERO);
        [((pos.x - r.min.x) / self.scale) as f64, ((pos.y - r.min.y) / self.scale) as f64]
    }

    /// The pointer on the page canvas: start, follow and finish gestures; clicks select and start
    /// typing. Returns whether a primary-button drag should scroll the page instead.
    fn edit_input(&mut self, resp: &egui::Response, ui: &egui::Ui) -> bool {
        if self.open.is_none() {
            self.gesture = None;
            return true;
        }
        let pos = resp.interact_pointer_pos().or(resp.hover_pos());
        let flow_dragging = self.flow_pointer(resp, ui);
        // The pens and the eraser start where the button went down, at once; the other tools
        // once egui is sure it is a drag (6 points), so a click stays a click.
        let on_press = crate::editor::starts_on_press(self.tool, self.tap_draw_on());
        let strokes = on_press && !flow_dragging && !matches!(self.gesture, Some(Gesture::Lasso { .. } | Gesture::Move { .. } | Gesture::Resize { .. }));
        if strokes {
            self.stroke_input(resp, ui);
        }
        if !strokes && !flow_dragging && self.gesture.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).or(pos);
            self.gesture = origin.and_then(|o| self.begin_gesture(o));
        }
        // Every pointer move since the button went down, not only where the pointer is now: a
        // fast stroke keeps its shape, its start too (INTENTIONS 54).
        let (moves, pressed) = ui.input(|i| {
            let moves: Vec<Pos2> = i.events.iter().filter_map(|e| if let egui::Event::PointerMoved(m) = e { Some(*m) } else { None }).collect();
            (moves, i.pointer.primary_pressed())
        });
        if pressed {
            self.press_moves.clear();
        }
        self.press_moves.extend(moves);
        let stroking = matches!(self.gesture, Some(Gesture::Draw { .. } | Gesture::Erase { .. })) && ui.input(|i| i.pointer.primary_down());
        if let (Some(p), true) = (pos, !strokes && (resp.dragged_by(egui::PointerButton::Primary) || stroking)) {
            let free = ui.input(|i| i.modifiers.shift);
            self.drag_copy = ui.input(|i| i.modifiers.command);
            let moves = std::mem::take(&mut self.press_moves);
            if matches!(self.gesture, Some(Gesture::Draw { .. } | Gesture::Erase { .. })) {
                for m in moves {
                    self.follow_gesture(m, free);
                }
            }
            self.follow_gesture(p, free);
        }
        let tap_drawn = self.tap_draw_input(resp, ui);
        if !tap_drawn && !strokes && (resp.drag_stopped() || (self.gesture.is_some() && !ui.input(|i| i.pointer.primary_down()))) {
            // The moves of the frame the button was let go in end the stroke.
            if matches!(self.gesture, Some(Gesture::Draw { .. } | Gesture::Erase { .. })) {
                let free = ui.input(|i| i.modifiers.shift);
                for m in std::mem::take(&mut self.press_moves) {
                    self.follow_gesture(m, free);
                }
            }
            self.finish_gesture();
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.press_moves.clear();
        }
        if let (Some(p), true) = (pos, resp.secondary_clicked()) {
            self.right_click(p);
        }
        self.click_shift = ui.input(|i| i.modifiers.shift);
        self.click_ctrl = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
        if let Some(p) = pos.filter(|_| !self.tap_draw_on()) {
            if resp.triple_clicked() {
                self.click(p, 3);
            } else if resp.double_clicked() {
                self.click(p, 2);
            } else if resp.clicked() {
                self.click(p, 1);
            }
        }
        self.gesture.is_none() && !flow_dragging && matches!(self.tool, Tool::Hand | Tool::Text)
    }

    /// The pens and the eraser: every press, move and release of the frame in order
    /// ([crate::editor::stroke_steps]). A fast hand puts a release and the next press into one
    /// frame; the moves between them, with the button up, must not join the two strokes (owner:
    /// a fast H got lines he did not draw).
    fn stroke_input(&mut self, resp: &egui::Response, ui: &egui::Ui) {
        use crate::editor::{PointerStep, StrokeStep};
        let events: Vec<PointerStep> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::PointerMoved(m) => Some(PointerStep::Moved([m.x, m.y])),
                    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } => {
                        Some(if *pressed { PointerStep::Pressed([pos.x, pos.y]) } else { PointerStep::Released([pos.x, pos.y]) })
                    }
                    _ => None,
                })
                .collect()
        });
        let (rect, layer, ctx) = (resp.rect, resp.layer_id, ui.ctx().clone());
        // On the page canvas, and no window or menu above it there.
        let on_canvas = |p: [f32; 2]| {
            let p = Pos2::new(p[0], p[1]);
            rect.contains(p) && ctx.layer_id_at(p) == Some(layer)
        };
        let stroking = self.gesture.is_some();
        let (steps, _) = crate::editor::stroke_steps(&events, stroking, on_canvas);
        let free = ui.input(|i| i.modifiers.shift);
        for step in steps {
            match step {
                StrokeStep::Begin([x, y]) => {
                    self.finish_gesture();
                    self.gesture = self.begin_gesture(Pos2::new(x, y));
                }
                StrokeStep::Follow([x, y]) => self.follow_gesture(Pos2::new(x, y), free),
                StrokeStep::End => self.finish_gesture(),
            }
        }
        // A release egui never reported (the window lost the pointer) still ends the stroke.
        if self.gesture.is_some() && !ui.input(|i| i.pointer.primary_down()) {
            self.finish_gesture();
        }
        self.press_moves.clear();
    }

    /// Whether a tap then a move draws (INTENTIONS 102): the setting, with a drawing tool.
    fn tap_draw_on(&self) -> bool {
        self.settings.tap_drag_draw && matches!(self.tool, Tool::Draw(_))
    }

    /// Drawing after a tap ([crate::tapdraw]): taps arm the pen, moves with no button down draw.
    /// Returns whether such a stroke is under way, so the button-up check leaves it be.
    fn tap_draw_input(&mut self, resp: &egui::Response, ui: &egui::Ui) -> bool {
        use crate::tapdraw::Step;
        if !self.tap_draw_on() {
            if self.tap_draw.cancel() == Step::End {
                self.finish_gesture();
            }
            return false;
        }
        self.tap_draw.set_times(self.settings.tap_arm_ms, self.settings.tap_pause_ms);
        let clock = self.tap_clock;
        let now = move || clock.elapsed().as_secs_f64() * 1000.0;
        let (pressed, down, moves) = ui.input(|i| {
            let moves: Vec<Pos2> = i.events.iter().filter_map(|e| if let egui::Event::PointerMoved(m) = e { Some(*m) } else { None }).collect();
            (i.pointer.any_pressed(), i.pointer.any_down(), moves)
        });
        let mut steps = vec![];
        if pressed {
            steps.push((self.tap_draw.press(), None));
        }
        if let (true, Some(p)) = (resp.clicked(), resp.interact_pointer_pos()) {
            self.commit_typing();
            steps.push((self.tap_draw.tap(now(), [p.x, p.y]), None));
        }
        if !down {
            for m in moves {
                steps.push((self.tap_draw.moved(now(), [m.x, m.y]), Some(m)));
            }
        }
        steps.push((self.tap_draw.tick(now()), None));
        let t = ui.input(|i| i.time);
        for (step, at) in steps {
            if step != Step::None {
                self.input_log.push(t, format!("draw after a tap: {step:?}"));
            }
            match step {
                Step::None => {}
                Step::Dot([x, y]) => self.click(Pos2::new(x, y), 1),
                Step::Start([x, y]) => {
                    self.gesture = self.begin_gesture(Pos2::new(x, y));
                    if let Some(m) = at {
                        self.follow_gesture(m, false);
                    }
                }
                Step::Follow => {
                    if let Some(m) = at {
                        self.follow_gesture(m, false);
                    }
                }
                Step::End => self.finish_gesture(),
            }
        }
        if let Some(d) = self.tap_draw.deadline() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(((d - now()) / 1000.0).max(0.0) + 0.005));
        }
        self.tap_draw.drawing()
    }

    fn begin_gesture(&mut self, at: Pos2) -> Option<Gesture> {
        let (page, c) = self.page_at(at)?;
        if let Tool::Draw(_) = self.tool {
            // Drawing goes over anything, the selection too.
            self.sel = None;
            self.ink_capture.start([c[0], c[1], 0.5]);
            self.draw_start = Some(Instant::now());
            self.draw_clock = vec![(0.0, c)];
            return Some(Gesture::Draw { page, points: vec![[c[0], c[1], 0.5]] });
        }
        if self.tool == Tool::Erase {
            self.sel = None;
            let taken = self.erased_at(page, c, c, &[]);
            return Some(Gesture::Erase { page, last: c, taken });
        }
        // A picture's handle: resize it (an edge handle stretches it one way).
        if let Some((item, corner, rect)) = self.handle_under(at) {
            return Some(Gesture::Resize { page, item, corner, rect });
        }
        // Inside the selection's box: move it.
        if self.in_selection(at) {
            return Some(Gesture::Move { page, from: c, delta: [0.0, 0.0] });
        }
        match self.tool {
            Tool::Lasso => {
                self.sel = None;
                Some(Gesture::Lasso { page, points: vec![c] })
            }
            // The hand scrolls; the text tool too, when dragged.
            Tool::Hand | Tool::Text | Tool::Draw(_) | Tool::Erase => None,
        }
    }

    fn follow_gesture(&mut self, p: Pos2, free: bool) {
        let page = match &self.gesture {
            Some(Gesture::Lasso { page, .. } | Gesture::Move { page, .. } | Gesture::Resize { page, .. } | Gesture::Draw { page, .. } | Gesture::Erase { page, .. }) => *page,
            None => return,
        };
        let c = self.to_page(page, p);
        let min_step = 2.0 / self.scale as f64;
        let original = match &self.gesture {
            Some(Gesture::Resize { item, .. }) => self.open.as_ref().and_then(|s| match s.note.pages.get(page)?.items.get(*item)? {
                Item::Image(img) => Some(img.rect),
                _ => None,
            }),
            _ => None,
        };
        if let Some(Gesture::Erase { last, taken, .. }) = &self.gesture {
            let more = self.erased_at(page, *last, c, taken);
            if let Some(Gesture::Erase { last, taken, .. }) = &mut self.gesture {
                *last = c;
                taken.extend(more);
            }
            return;
        }
        match &mut self.gesture {
            Some(Gesture::Lasso { points, .. }) => {
                if points.last().is_none_or(|l| (l[0] - c[0]).hypot(l[1] - c[1]) >= min_step) {
                    points.push(c);
                }
            }
            Some(Gesture::Draw { points, .. }) => {
                if let Some(t0) = self.draw_start {
                    if self.draw_clock.last().is_none_or(|l| l.1 != c) {
                        self.draw_clock.push((t0.elapsed().as_secs_f64() * 1000.0, c));
                    }
                }
                // Every half screen pixel the pointer moves: smooth ink, few samples. Samples
                // further apart than a pixel and a half (a fast stroke) are curved through.
                let step = 0.5 / self.scale as f64;
                if points.last().is_none_or(|l| (l[0] - c[0]).hypot(l[1] - c[1]) >= step) {
                    self.ink_capture.add(points, [c[0], c[1], 0.5], 1.5 / self.scale as f64);
                }
            }
            Some(Gesture::Move { from, delta, .. }) => *delta = [c[0] - from[0], c[1] - from[1]],
            Some(Gesture::Erase { .. }) => {}
            Some(Gesture::Resize { corner, rect, .. }) => {
                if let Some(o) = original {
                    *rect = crate::select::resize(o, *corner, c, !free);
                }
            }
            None => {}
        }
    }

    fn finish_gesture(&mut self) {
        let Some(g) = self.gesture.take() else { return };
        let Some(shown) = self.open.as_ref() else { return };
        let doc = shown.session.doc();
        match g {
            Gesture::Lasso { page, points } => {
                let items = shown.note.pages.get(page).map(|p| crate::select::lasso(&p.items, doc.items(page), &points)).unwrap_or_default();
                self.sel = (!items.is_empty()).then_some(Selection { page, items });
            }
            Gesture::Draw { page, mut points } => {
                self.ink_capture.finish(&mut points, 1.5 / self.scale as f64);
                if let Tool::Draw(kind) = self.tool {
                    let times = crate::draw::times_along(&points, &self.draw_clock);
                    self.add_stroke(page, kind, &points, &times);
                }
                self.draw_clock.clear();
                self.draw_start = None;
            }
            Gesture::Erase { page, taken, .. } => {
                if !taken.is_empty() {
                    let ops = crate::editor::delete_ops(doc, page, &taken);
                    self.edit(ops);
                }
            }
            Gesture::Move { page, from, delta } => {
                if delta[0].abs() + delta[1].abs() > 1e-3 {
                    let copy = self.drag_copy;
                    self.drop_selection(page, from, delta, copy);
                }
            }
            Gesture::Resize { page, item, rect, .. } => {
                if let Some(old) = doc.items(page).get(item).cloned() {
                    let new = crate::doc::with_rect(&old, rect);
                    if new != old {
                        self.edit(vec![crate::ops::Op::Replace { page, at: item, old, new }]);
                    }
                }
            }
        }
    }

    /// What the stroke eraser takes on [page] sweeping from [from] to [to] (content px), leaving
    /// out what it has [already] taken.
    fn erased_at(&self, page: usize, from: [f64; 2], to: [f64; 2], already: &[usize]) -> Vec<usize> {
        let Some(shown) = self.open.as_ref() else { return vec![] };
        let Some(p) = shown.note.pages.get(page) else { return vec![] };
        let r = crate::editor::ERASER_RADIUS / self.scale as f64;
        crate::select::erased(&p.items, shown.session.doc().items(page), from, to, r).into_iter().filter(|i| !already.contains(i)).collect()
    }

    /// Put down a stroke drawn with [kind] through [points] on [page], over everything on it.
    fn add_stroke(&mut self, page: usize, kind: Kind, points: &[[f64; 3]], times: &[f64]) {
        let Some(shown) = self.open.as_ref() else { return };
        let at = shown.session.doc().items(page).len();
        if kind == Kind::Pencil {
            self.wet.put_down = Some((page, at, Instant::now()));
        }
        let item = crate::draw::stroke_timed(&self.brushes[kind as usize], points, times, self.scale as f64);
        self.edit(vec![crate::ops::Op::Add { page, at, item }]);
    }

    /// The page in view is kept as the note's "Most Recent View" bookmark (INTENTIONS 128).
    fn mark_view(&mut self) {
        if !self.settings.remember_place || self.open.as_ref().is_none_or(|s| s.note.canvas) {
            return;
        }
        let page = self.current_page();
        if let Some(shown) = self.open.as_mut() {
            if shown.session.set_bookmark(crate::sync::merge::RECENT_BOOKMARKS[0], page) {
                self.save_at.get_or_insert(Instant::now() + SAVE_DELAY);
            }
        }
    }

    /// The dialog for a new page marker, on the page in view (the + marker, Ctrl+B A).
    fn ask_new_marker(&mut self) {
        let Some(shown) = self.open.as_ref() else { return };
        let n = shown.session.own_bookmarks().len() + 1;
        self.new_marker = Some((format!("{} {n}", self.tr("Bookmark", "Lesezeichen")), self.current_page() + 1));
    }

    /// Page [i]'s top at the window's top, at the same zoom ([fly]: gliding there).
    fn scroll_to_page(&mut self, i: usize, fly: bool) {
        let Some(l) = self.page_layout() else { return };
        let Some(r) = l.pages.get(i) else { return };
        let a = self.canvas_rect;
        let (z, [x, _]) = self.view.rest();
        let y = (r[1] * z - crate::pagefit::PAD).clamp(0.0, (l.content[1] * z - a.height()).max(0.0));
        if fly {
            self.view.fly_to(z, [x, y]);
        } else {
            self.view.set_offset([x, y]);
        }
    }

    /// Write [path]'s note (None: the open one, as it is now) as a PDF into Downloads, on a
    /// thread of its own; the status line shows how far it is (INTENTIONS 96).
    fn export_pdf(&mut self, ctx: &egui::Context, path: Option<PathBuf>) {
        if self.exporting.is_some() {
            self.status = self.tr("A PDF is being exported already", "Es wird schon ein PDF exportiert").into();
            return;
        }
        let open_path = self.open.as_ref().map(|s| s.path.clone());
        let path = match path.or(open_path) {
            Some(p) => p,
            None => {
                self.status = self.tr("Open a note to export it as a PDF", "Öffne eine Notiz, um sie als PDF zu exportieren").into();
                return;
            }
        };
        let Some(dir) = crate::platform::downloads() else {
            self.status = self.tr("Cannot export: no home folder", "Kein Export möglich: kein Home-Ordner").into();
            return;
        };
        self.count("export_pdf", false);
        // The open note as shown, unsaved edits included; another one read from its file.
        let shown = self.open.as_ref().filter(|s| s.path == path).map(|s| (s.note.clone(), s.flow.clone()));
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Note".into());
        let (tx, rx) = std::sync::mpsc::channel();
        self.exporting = Some(rx);
        self.status = format!("{} {title}…", self.tr("Exporting", "Exportiere"));
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("onecoat-export".into()).spawn(move || {
            let done = (|| -> Result<PathBuf, String> {
                let (note, flow) = match shown {
                    Some(s) => s,
                    None => (crate::note::Note::open(&path)?, None),
                };
                let bytes = crate::pdfexport::export_note(&note, flow.as_deref(), &title, |i, n| {
                    let _ = tx.send(ExportNews::Page(i, n));
                    ctx.request_repaint();
                });
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let out = dir.join(crate::create::free_name(&dir, &title, ".pdf"));
                std::fs::write(&out, bytes).map_err(|e| e.to_string())?;
                Ok(out)
            })();
            let _ = tx.send(ExportNews::Done(done));
            ctx.request_repaint();
        });
        if spawned.is_err() {
            self.exporting = None;
            self.status = self.tr("Cannot export: no thread", "Kein Export möglich").into();
        }
    }

    /// How the PDF export is doing: pages in the status line, then where the file went.
    fn export_news(&mut self) {
        let Some(rx) = &self.exporting else { return };
        let mut done = None;
        let mut page = None;
        while let Ok(n) = rx.try_recv() {
            match n {
                ExportNews::Page(i, n) => page = Some((i, n)),
                ExportNews::Done(r) => done = Some(r),
            }
        }
        if let Some((i, n)) = page {
            self.status = format!("{} {i} / {n}", self.tr("Exporting PDF: page", "PDF-Export: Seite"));
        }
        match done {
            Some(Ok(path)) => {
                self.exporting = None;
                self.status.clear();
                let dir = path.parent().map(Path::to_path_buf);
                self.tell(format!("{} {}", self.tr("PDF exported to", "PDF exportiert nach"), crate::platform::shown_path(&path, crate::platform::home().as_deref())), dir);
            }
            Some(Err(e)) => {
                self.exporting = None;
                self.status = format!("{}: {e}", self.tr("Cannot export the PDF", "PDF-Export fehlgeschlagen"));
            }
            None => {}
        }
    }

    /// While the colour menu is open: a letter picks a colour, a digit the width (which closes
    /// the menu), e.g. C R 3 = red at width 3 (INTENTIONS 95, `colorkeys`).
    fn color_keys(&mut self, ctx: &egui::Context) {
        let Some((id, kind)) = self.colors_popup else { return };
        if !egui::Popup::is_id_open(ctx, id) || self.tool != Tool::Draw(kind) {
            self.color_typed = (false, false);
            return;
        }
        let mut steps = vec![];
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Text(t) => {
                    let found: Vec<_> = t.chars().filter_map(|ch| crate::colorkeys::press(kind, ch)).collect();
                    if found.is_empty() {
                        return true;
                    }
                    steps.extend(found);
                    false
                }
                // The key events of those letters and digits go too, so no shortcut takes them.
                egui::Event::Key { key, modifiers, .. } if !modifiers.ctrl && !modifiers.alt && !modifiers.command => {
                    let ch = key.symbol_or_name().chars().next().filter(|_| key.symbol_or_name().chars().count() == 1);
                    !ch.is_some_and(|ch| crate::colorkeys::press(kind, ch).is_some())
                }
                _ => true,
            })
        });
        let mut pen_width_changed = false;
        for s in steps {
            let b = &mut self.brushes[kind as usize];
            match s {
                crate::colorkeys::Step::Color(c) => {
                    b.rgba = [c[0], c[1], c[2], 255];
                    self.color_typed.0 = true;
                }
                crate::colorkeys::Step::Width(w) => {
                    b.width = w;
                    self.color_typed.1 = true;
                    if kind == Kind::Pen {
                        self.settings.pen_width = w;
                        pen_width_changed = true;
                    }
                }
            }
            if crate::colorkeys::closes(kind, self.color_typed.0, self.color_typed.1) {
                egui::Popup::close_id(ctx, id);
                self.color_typed = (false, false);
            }
            self.count("color_keys", false);
        }
        if pen_width_changed {
            self.save_settings();
        }
    }

    /// The colour and width of the drawing tool [kind]: a swatch in the toolbar that opens the
    /// palette (the pen: OneNote's colours and the colours in this note).
    fn brush_menu(&mut self, ui: &mut egui::Ui, kind: Kind) {
        let b = self.brushes[kind as usize];
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(54.0, 24.0), Sense::click());
        let bg = if resp.hovered() { Color32::from_gray(222) } else { Color32::from_gray(232) };
        ui.painter().rect_filled(rect, 4.0, bg);
        let dot = Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::splat(14.0));
        ui.painter().rect_filled(dot, 7.0, swatch_color(kind, [b.rgba[0], b.rgba[1], b.rgba[2]]));
        ui.painter().rect_stroke(dot, 7.0, Stroke::new(1.0, Color32::from_gray(150)), StrokeKind::Outside);
        ui.painter().text(rect.left_center() + Vec2::new(26.0, 0.0), egui::Align2::LEFT_CENTER, format!("{}", b.width), FontId::proportional(13.0), Color32::from_gray(40));
        let c = self.settings.binding(Action::Colors).label();
        let resp = resp.on_hover_text(if self.settings.language == crate::when::Language::German {
            format!("Farbe und Stärke ({c}). Im Menü: Ziffer = Stärke, Buchstabe = Farbe (R rot, G grün, Y gelb, O orange, B schwarz, W weiß), z. B. {c} R 3; der Textmarker in Zehnern, Stärke zuerst: {c} 1 R = 10 in Rot")
        } else {
            format!("Colour and width ({c}). In the menu: a digit = width, a letter = colour (R red, G green, Y yellow, O orange, B black, W white), e.g. {c} R 3; the highlighter in tens, size first: {c} 1 R = 10 in red")
        });
        self.colors_popup = Some((egui::Popup::default_response_id(&resp), kind));
        let note_colors = if kind == Kind::Pen { self.open.as_ref().map(|s| crate::draw::note_colors(&s.note)).unwrap_or_default() } else { vec![] };
        let german = self.settings.language == crate::when::Language::German;
        let (t_colors, t_note, t_width) = (self.tr("Colours", "Farben"), self.tr("In this note", "In dieser Notiz"), self.tr("Width", "Stärke"));
        let mut chosen: Option<Brush> = None;
        let (mut pen_changed, mut pen_done) = (false, false);
        let ctx_dragging = ui.ctx().dragged_id().is_some();
        // C opens it; a click on the button opens or closes it (egui's own toggle, which an
        // `open_memory` of its own would replace: INTENTIONS 95).
        let open_now = if std::mem::take(&mut self.open_colors) {
            Some(egui::SetOpenCommand::Bool(true))
        } else {
            resp.clicked().then_some(egui::SetOpenCommand::Toggle)
        };
        egui::Popup::menu(&resp).open_memory(open_now).show(|ui| {
            ui.set_min_width(230.0);
            ui.label(egui::RichText::new(t_colors).strong());
            // The tooltip names the key too (INTENTIONS 95).
            let named: Vec<([u8; 3], String)> = kind
                .colors()
                .iter()
                .map(|(c, en, de)| {
                    let name = if german { *de } else { *en };
                    (*c, match crate::colorkeys::hint(kind, *c) { Some(l) => format!("{name} ({l})"), None => name.to_string() })
                })
                .collect();
            if let Some(c) = swatch_grid(ui, kind, &named, [b.rgba[0], b.rgba[1], b.rgba[2]]) {
                chosen = Some(Brush { rgba: [c[0], c[1], c[2], 255], ..b });
            }
            if !note_colors.is_empty() {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(t_note).strong());
                let named: Vec<([u8; 3], String)> = note_colors.iter().map(|c| (*c, format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))).collect();
                if let Some(c) = swatch_grid(ui, kind, &named, [b.rgba[0], b.rgba[1], b.rgba[2]]) {
                    chosen = Some(Brush { rgba: [c[0], c[1], c[2], 255], ..b });
                }
            }
            ui.add_space(4.0);
            ui.label(egui::RichText::new(t_width).strong());
            ui.horizontal_wrapped(|ui| {
                for &w in kind.widths() {
                    let key = if w < 10.0 { format!(" ({w})") } else { String::new() };
                    if ui.selectable_label(b.width == w, format!("{w}")).on_hover_text(format!("{t_width} {w}{key}")).clicked() {
                        chosen = Some(Brush { width: w, ..b });
                    }
                }
            });
            // The speed pen's own sliders, as in xnotes' pen menu (owner).
            if kind == Kind::Pen {
                ui.add_space(6.0);
                ui.separator();
                let (mut sp, mut w) = (b.speed, b.width);
                let (changed, done) = speed_pen_ui(ui, &mut sp, &mut w, german, b.rgba);
                if changed {
                    chosen = Some(Brush { speed: sp, width: w, ..b });
                }
                pen_done |= done;
            }
        });
        if let Some(nb) = chosen {
            self.brushes[kind as usize] = nb;
            if kind == Kind::Pen {
                self.settings.pen_width = nb.width;
                self.settings.speed_pen = nb.speed;
                pen_changed = true;
            }
        }
        // Written to settings.json when a slider is let go or a width picked.
        if pen_changed && (pen_done || !ctx_dragging) {
            self.save_settings();
        }
    }

    /// A click: select what is under it (the hand and the lasso), or write there (the text tool,
    /// or a double click on a text box).
    fn click(&mut self, at: Pos2, clicks: u8) {
        if clicks == 1 && (self.tool == Tool::Hand || self.click_ctrl) {
            if let Some(t) = self.link_at(at) {
                self.follow_link(t);
                return;
            }
        }
        let double = clicks >= 2;
        let typing_before = self.typing.is_some();
        self.commit_typing();
        let Some((page, c)) = self.page_at(at) else { return };
        let Some(shown) = self.open.as_ref() else { return };
        let Some(p) = shown.note.pages.get(page) else { return };
        let values = shown.session.doc().items(page);
        let hit = crate::select::hit(&p.items, values, c, 6.0 / self.scale as f64);
        let is_text = |i: usize| matches!(p.items.get(i), Some(Item::Text(_)));
        let p_canvas = shown.note.canvas;
        match (self.tool, hit) {
            // The press already erased under the pointer, or drew the dot (its gesture).
            (Tool::Erase, _) => {}
            (Tool::Draw(_), _) if crate::editor::starts_on_press(self.tool, self.tap_draw_on()) => {}
            (Tool::Draw(kind), _) => {
                if !double {
                    self.add_stroke(page, kind, &[[c[0], c[1], 0.5]], &[]); // a dot
                }
            }
            (Tool::Text, Some(i)) if is_text(i) => self.start_typing(page, Some(i), c),
            (Tool::Text, _) if p_canvas => {
                self.status = "A canvas holds no text boxes (the xnotes app would drop them): write by hand, or use a note with pages".into();
            }
            (Tool::Text, _) => {
                // A click that only ends typing into a box does not start typing elsewhere.
                if !typing_before {
                    let shift = self.click_shift;
                    self.flow_click(page, c, shift, clicks);
                }
            }
            (_, Some(i)) if double && is_text(i) => self.start_typing(page, Some(i), c),
            (_, Some(i)) => {
                let mut items = vec![i];
                crate::select::with_groups(values, &mut items);
                // Shift or Ctrl: into the selection, or out of it (INTENTIONS 109).
                let more = self.click_shift || self.click_ctrl;
                self.sel = match self.sel.take() {
                    Some(s) if more && s.page == page => {
                        let items = crate::select::toggled(&s.items, &items);
                        (!items.is_empty()).then_some(Selection { page, items })
                    }
                    _ => Some(Selection { page, items }),
                };
            }
            (_, None) if self.click_shift || self.click_ctrl => {} // a slip beside an item keeps the selection
            (_, None) => self.sel = None,
        }
    }
}

/// What the PDF export thread tells the window.
enum ExportNews {
    Page(usize, usize),
    Done(Result<PathBuf, String>),
}

/// The search's matches in [shown] for [needle]: the flow, text boxes and the PDF's text, page by
/// page, top to bottom.
fn find_hits(shown: &Shown, needle: &str) -> Vec<Hit> {
    let mut out = vec![];
    if needle.trim().is_empty() {
        return out;
    }
    for (pi, page) in shown.note.pages.iter().enumerate() {
        let mut here = vec![];
        if let (Some(pp), Some(texts)) = (page.pdf_page, &shown.pdf_text) {
            if let Some(t) = texts.get(pp) {
                for b in crate::search::find_in_page(t, needle) {
                    here.push(Hit { page: pi, rect: crate::search::pdf_box_on_page(b, page.pdf_turn, page.source_size(), &page.rooms) });
                }
            }
        }
        if let (Some(f), Some(frame)) = (&shown.flow_text, &shown.flow) {
            here.extend(crate::flowview::find_in_flow(f, frame, needle).into_iter().filter(|h| h.0 == pi).map(|(page, rect)| Hit { page, rect }));
        }
        for i in crate::search::find_in_items(shown.session.doc().items(pi), needle) {
            if let Some(rect) = item_box(shown, pi, i) {
                here.push(Hit { page: pi, rect });
            }
        }
        here.sort_by(|a, b| (a.rect[1], a.rect[0]).partial_cmp(&(b.rect[1], b.rect[0])).unwrap_or(std::cmp::Ordering::Equal));
        out.extend(here);
    }
    out
}

impl App {
    /// The keyboard shortcuts of the settings (Ctrl+,). While a text field has the keyboard only
    /// those with Ctrl work, so typing is never taken for a tool switch.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        // Shift+E let go (or the window left): back to the tool before the eraser.
        if self.held_tool.active() {
            let key = self.settings.binding(Action::EraserHold).last().key;
            if !ctx.input(|i| i.key_down(key) && i.focused) {
                self.tool = self.held_tool.release(self.tool, Tool::Erase);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
        let presses: Vec<(egui::Key, egui::Modifiers)> =
            ctx.input(|i| i.events.iter().filter_map(|e| match e { egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)), _ => None }).collect());
        // The settings window waits for a new shortcut: the next keys are it, one to three
        // presses ended by a short pause ([crate::keyseq::Recorder]).
        if let Some(a) = self.rebinding {
            use crate::keyseq::Recorded;
            let now = self.tap_clock.elapsed().as_secs_f64() * 1000.0;
            let mut out = presses.iter().map(|&(k, m)| self.recorder.feed(k, m, now)).find(|r| *r != Recorded::Going).unwrap_or(Recorded::Going);
            if out == Recorded::Going {
                out = self.recorder.tick(now);
            }
            match out {
                Recorded::Going => {
                    if let Some(d) = self.recorder.deadline() {
                        ctx.request_repaint_after(std::time::Duration::from_secs_f64(((d - now) / 1000.0).max(0.0) + 0.01));
                    }
                }
                Recorded::Cancelled => {
                    self.rebinding = None;
                    self.recorder = Default::default();
                }
                Recorded::Done(b) => {
                    self.rebinding = None;
                    self.recorder = Default::default();
                    if let Some(o) = self.settings.set_binding(a, b) {
                        self.status = format!("{} was on {}; it has {}'s old shortcut now ({})", o.label(), b.label(), a.label(), self.settings.binding(o).label());
                    }
                    self.save_settings();
                }
            }
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
            return;
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        let mode = self.key_mode(ctx);
        let mut actions = vec![];
        for (k, m) in presses {
            if crate::settings::is_modifier(k) {
                continue; // Shift on the way to G keeps a count
            }
            // A count before a vim page key: 4j, 22k, 5G (INTENTIONS 106).
            if self.settings.vim_paging && !typing && !(m.ctrl || m.command || m.alt || m.shift) {
                if let Some(d) = digit_of(k) {
                    if self.count.digit(d) {
                        continue;
                    }
                }
            }
            let a = self.settings.action_for(k, m);
            // gg: g twice in a row (INTENTIONS 104).
            let twice = self.gg.press(a == Some(Action::FirstPage) && !typing);
            let Some(a) = a else {
                self.count.clear();
                continue;
            };
            if a == Action::FirstPage && !twice {
                continue;
            }
            if a.in_flow() {
                continue; // only while typing into the flow (flow_keys)
            }
            // Paging mode's keys (tools, paging, page changes) only on the page (INTENTIONS 110).
            // (In the colour menu, C still closes it.)
            if a.scope() == crate::modes::Scope::Page && matches!(mode, crate::modes::Mode::Navigation(p) if p != crate::panes::Pane::Content) {
                self.count.clear();
                continue;
            }
            if typing && (!self.settings.binding(a).ctrl || matches!(a, Action::Undo | Action::Redo)) {
                continue; // the text field's own key
            }
            let n = if matches!(a, Action::ScrollDown | Action::ScrollUp | Action::ScrollLeft | Action::ScrollRight | Action::FirstPage | Action::LastPage) {
                self.count.take()
            } else {
                self.count.clear();
                None
            };
            actions.push((a, k, m, n));
        }
        if actions.is_empty() {
            return;
        }
        ctx.input_mut(|i| {
            for (_, k, m, _) in &actions {
                i.consume_key(*m, *k);
            }
            // The letter a plain-key shortcut also typed ("/" opening the search) is not typed.
            if actions.iter().any(|(_, _, m, _)| !(m.ctrl || m.command || m.alt)) {
                i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
            }
        });
        for (a, _, _, n) in actions {
            self.record_use(a);
            self.run_count = n;
            self.run(a, ctx);
            self.run_count = None;
        }
    }

    /// Escape or the palette's shortcut closes the command line (the palette) before any other
    /// key handler can take the key (vim's Escape, Deselect, the text field's own keys).
    fn palette_close_keys(&mut self, ctx: &egui::Context) {
        if self.palette.is_none() || self.rebinding.is_some() {
            return;
        }
        let b = self.settings.binding(Action::Palette);
        let hit = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. } if crate::commands::closes_palette(*key, *modifiers, &b))));
        if hit {
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
            self.palette = None;
        }
    }

    /// The mode the keyboard is in this frame (INTENTIONS 110, [crate::modes]).
    pub(super) fn key_mode(&self, ctx: &egui::Context) -> crate::modes::Mode {
        let popup = self.colors_popup.is_some_and(|(id, _)| egui::Popup::is_id_open(ctx, id));
        crate::modes::mode(&crate::modes::Facts {
            overlay: self.rebinding.is_some() || popup,
            field: ctx.memory(|m| m.focused().is_some()) || self.renaming.is_some(),
            text_box: self.typing.is_some(),
            flow: self.flow_typing.is_some(),
            flow_vim_normal: self.settings.vim_editing && self.flow_vim.block_caret(),
            pane: self.pane(),
        })
    }

    fn run(&mut self, a: Action, ctx: &egui::Context) {
        let has_note = self.open.is_some();
        match a {
            Action::Hand | Action::Lasso | Action::Text | Action::Pen | Action::Pencil | Action::Highlighter | Action::Eraser => {
                self.commit_typing();
                self.tool = match a {
                    Action::Hand => Tool::Hand,
                    Action::Lasso => Tool::Lasso,
                    Action::Pen => Tool::Draw(Kind::Pen),
                    Action::Pencil => Tool::Draw(Kind::Pencil),
                    Action::Highlighter => Tool::Draw(Kind::Highlighter),
                    Action::Eraser => Tool::Erase,
                    _ => Tool::Text,
                };
            }
            Action::EraserHold => {
                self.commit_typing();
                self.tool = self.held_tool.press(self.tool, Tool::Erase);
            }
            Action::InsertPicture if has_note => self.ask_picture(),
            Action::InsertPage if has_note => self.insert_page(),
            Action::DeletePage if has_note => self.delete_page(),
            Action::NewNote => self.new_default_note(ctx),
            Action::NewFolder => self.new_folder(),
            Action::ToggleSidebar => self.toggle_sidebar(),
            Action::FindNotes => self.open_find(),
            Action::ExportPdf => self.export_pdf(ctx, None),
            Action::ScrollLeft => self.view.scroll_lines([-(self.run_count.unwrap_or(1) as f32), 0.0]),
            Action::ScrollDown => self.page_step(self.run_count.unwrap_or(1) as i32),
            Action::ScrollUp => self.page_step(-(self.run_count.unwrap_or(1) as i32)),
            Action::FirstPage | Action::LastPage => match self.run_count {
                Some(n) => self.page_number(n),
                None => self.page_edge(a == Action::LastPage),
            },
            Action::ScrollRight => self.view.scroll_lines([self.run_count.unwrap_or(1) as f32, 0.0]),
            Action::Search | Action::SearchSlash => self.open_search(ctx),
            Action::Undo => self.undo_redo(true),
            Action::Redo => self.undo_redo(false),
            Action::Save => self.save_key(),
            Action::Settings => {
                if self.settings_open {
                    self.settings_open = false;
                } else {
                    self.open_settings(None);
                }
                self.rebinding = None;
            }
            Action::Palette => self.toggle_palette(),
            // C: the colours of the pen in hand (the pen, when no drawing tool is), as if its
            // colour button were clicked (INTENTIONS 91).
            Action::Colors if has_note && self.colors_popup.is_some_and(|(id, _)| egui::Popup::is_id_open(ctx, id)) => {
                // C again closes it, as a second click on the colour button does.
                if let Some((id, _)) = self.colors_popup {
                    egui::Popup::close_id(ctx, id);
                }
            }
            Action::Colors if has_note => {
                if !matches!(self.tool, Tool::Draw(_)) {
                    self.commit_typing();
                    self.tool = Tool::Draw(Kind::Pen);
                }
                self.ribbon = Ribbon::Draw;
                self.open_colors = true;
            }
            Action::Help => self.toggle_ask(),
            Action::Fullscreen => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            _ => {}
        }
        ctx.request_repaint();
    }

    /// The settings that act on every frame: scrolling, smoothing, debug output, the sync mode.
    fn apply_settings(&mut self) {
        let s = &self.settings;
        self.view.speed = s.scroll_speed;
        // The pen as set in the settings (its width and the speed pen's sliders).
        let pen = &mut self.brushes[Kind::Pen as usize];
        pen.width = s.pen_width;
        pen.speed = s.speed_pen;
        DEBUG.store(s.debug, Ordering::Relaxed);
        let mode = self.sync_mode();
        if let Some(shown) = self.open.as_mut() {
            if shown.session.mode() != mode {
                shown.session.set_mode(mode);
            }
        }
    }

    fn save_settings(&mut self) {
        if let Some(f) = Settings::default_file() {
            if let Err(e) = self.settings.save(&f) {
                self.status = format!("Cannot save the settings to {}: {e}", f.display());
            }
        }
    }

    /// Smart sync on or off. Turned on, the note is checked against its file and saved.
    fn set_smart(&mut self, on: bool) {
        if self.settings.smart_sync == on {
            return;
        }
        self.settings.smart_sync = on;
        self.save_settings();
        self.apply_settings();
        if on {
            self.changed.store(true, Ordering::SeqCst); // check (and merge) at the next frame
            if self.open.as_ref().is_some_and(|s| s.session.dirty()) {
                self.save_at = Some(Instant::now() + SAVE_DELAY);
            }
            self.status = "Smart sync is on: the note is saved on its own and merged with changes from other devices".into();
        } else {
            self.save_at = None;
            self.status = format!("Manual saving: {} writes the note over what the file holds", self.settings.binding(Action::Save).label());
        }
    }

    /// The page most in view (the one across the canvas's middle, or the nearest).
    fn current_page(&self) -> usize {
        let y = self.canvas_rect.center().y;
        self.layout
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d = |r: &Rect| if r.min.y <= y && y <= r.max.y { 0.0 } else { (r.min.y - y).abs().min((r.max.y - y).abs()) };
                d(a).total_cmp(&d(b))
            })
            .map_or(0, |(i, _)| i)
            // The layout is made while drawing, so right after a note switch it is still the old
            // note's: never name a page the open note does not have.
            .min(self.open.as_ref().map_or(usize::MAX, |s| s.note.pages.len().saturating_sub(1)))
    }

    /// Shift+D: the page in view goes; Undo brings it back. A note keeps at least one page.
    fn delete_page(&mut self) {
        self.commit_typing();
        let Some(shown) = self.open.as_ref() else { return };
        if shown.note.canvas {
            self.status = "A canvas has no pages to delete".into();
            return;
        }
        let n = shown.session.doc().page_count();
        if n <= 1 {
            self.status = "A note keeps at least one page".into();
            return;
        }
        let at = self.current_page().min(n - 1);
        let page = shown.session.doc().pages()[at].clone();
        if self.edit(vec![crate::ops::Op::RemovePage { at, page }]) {
            self.sel = None;
            self.search_stale();
            self.status = format!("Page {} deleted ({} brings it back)", at + 1, self.settings.binding(Action::Undo).label());
        }
    }

    /// The device of the tribe that last wrote the open note and when, cached per file version
    /// and read again every 5 s (INTENTIONS 178).
    fn last_writer(&mut self) -> Option<Writer> {
        let s = self.open.as_ref()?;
        let hash = s.session.file_hash();
        let fresh = self.writer.as_ref().is_some_and(|(h, at, _)| *h == hash && at.elapsed() < Duration::from_secs(5));
        if !fresh {
            self.writer = Some((hash, Instant::now(), s.session.writer()));
        }
        self.writer.as_ref()?.2.clone()
    }

    /// A light-blue circle with the initial of whoever last wrote the note, left of "Saved":
    /// hover tells who and when, right-click gives that OneCoat an alias of the user's own.
    /// An xnotes edit gets an anonymous "X", all xnotes apps alike (INTENTIONS 184). Nothing
    /// without a vault.
    fn writer_avatar(&mut self, ui: &mut egui::Ui) {
        let (device, at) = match self.last_writer() {
            Some(Writer::OneCoat { device, at }) => (device, at),
            Some(x @ Writer::Xnotes) => {
                let de = self.settings.language == crate::when::Language::German;
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 9.0, Color32::from_rgb(0xC9, 0xDC, 0xFB));
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, x.letter(), egui::FontId::proportional(11.0), Color32::WHITE);
                if resp.hovered() {
                    resp.show_tooltip_text(x.hover(de));
                }
                return;
            }
            None => return,
        };
        let name = crate::tribe::display_name(&device, &self.settings.aliases);
        let own = device == self.settings.device;
        let de = self.settings.language == crate::when::Language::German;
        let ago = at.map(|at| crate::tribe::ago(crate::sync::history::now_ms(), at, de));
        let text = crate::tribe::edited_text(&name, own, ago.as_deref(), de);
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
        ui.painter().circle_filled(rect.center(), 9.0, Color32::from_rgb(0xC9, 0xDC, 0xFB));
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, crate::tribe::initial(&name), egui::FontId::proportional(11.0), Color32::WHITE);
        // Shown at once, whether hover help (debug) is on or not: this is no help text. Never
        // while its menu opens or is open: both are the same popup, and egui panics (debug) when
        // one widget's popup changes layer within a frame.
        if resp.hovered() && !resp.secondary_clicked() && !resp.context_menu_opened() {
            resp.show_tooltip_text(text);
        }
        // A quick click presses and lets go in one frame: the click that opens the alias box
        // must not count as a click beside it.
        let was_editing = self.alias_edit.is_some();
        resp.context_menu(|ui| {
            ui.label(egui::RichText::new(crate::tribe::animal_name(&device)).strong());
            if ui.button(self.tr("Set alias…", "Alias festlegen…")).clicked() {
                let old = self.settings.aliases.get(&device).cloned().unwrap_or_default();
                self.alias_edit = Some((device.clone(), old));
                ui.close();
            }
            if self.settings.aliases.contains_key(&device) && ui.button(self.tr("Remove alias", "Alias entfernen")).clicked() {
                self.settings.aliases.remove(&device);
                self.alias_edit = None;
                self.save_settings();
                ui.close();
            }
        });
        // The alias is typed in a little box of its own under the circle: a menu closes on the
        // click that asks for it. Enter or "Set" keeps it (empty removes it), Escape drops it.
        if self.alias_edit.as_ref().is_some_and(|(d, _)| *d == device) {
            let (mut keep, mut drop) = (false, false);
            let (set, label) = (self.tr("Set", "Übernehmen"), self.tr("Alias for", "Alias für"));
            let area = egui::Area::new(resp.id.with("alias"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(rect.right() - 220.0, rect.bottom() + 6.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(format!("{label} {}", crate::tribe::animal_name(&device)));
                        ui.horizontal(|ui| {
                            if let Some((_, t)) = self.alias_edit.as_mut() {
                                let r = ui.add(egui::TextEdit::singleline(t).desired_width(140.0));
                                r.request_focus();
                            }
                            keep = ui.button(set).clicked();
                        });
                    });
                });
            ui.input(|i| {
                keep |= i.key_pressed(egui::Key::Enter);
                drop |= i.key_pressed(egui::Key::Escape);
            });
            let outside = was_editing && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
            if keep {
                if let Some((d, t)) = self.alias_edit.take() {
                    let t = t.trim().to_string();
                    if t.is_empty() {
                        self.settings.aliases.remove(&d);
                    } else {
                        self.settings.aliases.insert(d, t);
                    }
                    self.save_settings();
                }
            } else if drop || outside {
                self.alias_edit = None;
            }
        }
    }

    /// English or German, as chosen in the settings.
    fn tr(&self, en: &'static str, de: &'static str) -> &'static str {
        if self.settings.language == crate::when::Language::German { de } else { en }
    }

    /// Where new notes and folders go: the folder chosen in the list.
    fn target_folder(&self) -> PathBuf {
        if self.folder.is_dir() { self.folder.clone() } else { self.root.clone() }
    }

    /// A note just made in [dir]: the lists show it, it opens, and its name is ready to be typed.
    fn show_new_note(&mut self, ctx: &egui::Context, path: PathBuf, rename: bool) {
        // Written directly, not saved: noted down as this OneCoat's, or it would show as xnotes'.
        if self.settings.name_device() {
            self.save_settings();
        }
        if let Ok(bytes) = std::fs::read(&path) {
            crate::sync::Lineage::in_vault(&self.root, &self.settings.device).claim(&bytes, crate::sync::history::now_ms());
        }
        self.lib = scan(&self.root);
        self.finder.update(&self.root);
        self.folder = path.parent().map(Path::to_path_buf).unwrap_or_else(|| self.root.clone());
        self.find = None;
        self.sidebar = true;
        self.select(ctx, path.clone());
        if rename {
            let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            self.start_rename(path, false, &title);
        }
    }

    /// "+ Add note", Ctrl+N, A or % in the notes list: a note of the kind chosen in the settings
    /// (INTENTIONS 93).
    fn new_default_note(&mut self, ctx: &egui::Context) {
        match self.settings.new_note {
            crate::settings::NoteKind::Landscape => self.new_note(ctx, true),
            crate::settings::NoteKind::Upright => self.new_note(ctx, false),
            crate::settings::NoteKind::Canvas => self.new_canvas(ctx),
        }
    }

    /// Right-click on "+ Add note": an empty infinite canvas in the folder chosen.
    fn new_canvas(&mut self, ctx: &egui::Context) {
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        match crate::create::write_canvas(&self.target_folder(), self.tr("Untitled", "Unbenannt"), &crate::create::blank_canvas(&created)) {
            Ok(p) => {
                self.show_new_note(ctx, p, true);
                // Opened close up, as for writing by hand (INTENTIONS 92).
                self.view.set_zoom(NEW_CANVAS_ZOOM);
            }
            Err(e) => self.status = format!("Cannot add a canvas: {e}"),
        }
    }

    /// "+ Add note" (Ctrl+N): an empty note with one A4 page, landscape unless [landscape] is
    /// false (right-click), in the folder chosen.
    fn new_note(&mut self, ctx: &egui::Context, landscape: bool) {
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let bytes = if landscape { crate::create::blank_note(&created) } else { crate::create::blank_portrait_note(&created) };
        match crate::create::write_note(&self.target_folder(), self.tr("Untitled", "Unbenannt"), &bytes) {
            Ok(p) => {
                if !landscape {
                    self.fit_new = std::fs::canonicalize(&p).ok().or(Some(p.clone()));
                }
                self.show_new_note(ctx, p, true)
            }
            Err(e) => self.status = format!("Cannot add a note: {e}"),
        }
    }

    /// Right-click on "+ Add note": a note showing a PDF, picked in the desktop's file dialog.
    fn ask_pdf(&mut self) {
        let start = crate::editor::pdf_dialog_start(std::env::var_os("HOME").map(PathBuf::from), &self.target_folder());
        let title = self.tr("Import PDF", "PDF importieren");
        self.pdf_dialog = self.file_dialog(start, title, "PDF", Pick::Pdf);
    }

    /// A new note in the folder chosen showing the PDF at [pdf], named after it.
    fn import_pdf(&mut self, ctx: &egui::Context, pdf: &Path) {
        let created = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let title = pdf.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let made = std::fs::read(pdf).map_err(|e| e.to_string()).and_then(|b| crate::create::pdf_note(b, &created)).and_then(|b| crate::create::write_note(&self.target_folder(), &title, &b));
        match made {
            Ok(p) => {
                self.show_new_note(ctx, p, false);
                self.status = format!("\"{title}\" imported");
            }
            Err(e) => self.status = format!("Cannot import {}: {e}", pdf.display()),
        }
    }

    /// "+ Add folder": an empty folder in the vault, its name ready to be typed. Never inside
    /// another folder: OneCoat makes no subfolders (INTENTIONS 60).
    fn new_folder(&mut self) {
        let color = crate::create::next_section_color(&self.root);
        match crate::create::new_folder(&self.root, self.tr("New folder", "Neuer Ordner")) {
            Ok(p) => {
                // OneNote's section colours in turn (INTENTIONS 83).
                if let Err(e) = crate::files::set_color(&p, Some(color)) {
                    self.status = format!("Cannot colour the new folder: {e}");
                }
                self.lib = scan(&self.root);
                self.find = None;
                self.sidebar = true;
                self.folder = p.clone();
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                self.start_rename(p, true, &name);
            }
            Err(e) => self.status = format!("Cannot add a folder: {e}"),
        }
    }

    /// The books in the rail: the folder and note lists shown or hidden.
    fn toggle_sidebar(&mut self) {
        if self.find.is_some() {
            self.find = None;
            self.sidebar = true;
        } else {
            self.sidebar = !self.sidebar;
        }
    }

    /// The magnifier in the rail: find notes in the whole vault (INTENTIONS 90).
    fn open_find(&mut self) {
        match &mut self.find {
            Some(f) => f.focus = true,
            None => {
                let here = self.target_folder();
                self.find = Some(Find { text: String::new(), focus: true, scope: crate::finder::scope_for(&self.root, &here, false), here, only_here: false, hits: vec![], found_for: None });
                self.finder.update(&self.root);
            }
        }
    }

    /// The narrow strip at the far left: the lists (books) and finding notes (magnifier).
    fn rail(&mut self, root: &mut egui::Ui) {
        let mut books = false;
        let mut lens = false;
        egui::Panel::left("rail").exact_size(46.0).resizable(false).frame(egui::Frame::new().fill(Color32::from_rgb(0xf3, 0xf2, 0xf1))).show(root, |ui| {
            ui.add_space(6.0);
            let lists = format!("{} ({})", self.tr("Folders and notes", "Ordner und Notizen"), self.settings.binding(Action::ToggleSidebar).label());
            books = self.rail_button(ui, Icon::Books, self.sidebar && self.find.is_none()).on_hover_text(lists).clicked();
            let tip = format!("{} ({})", self.tr("Find notes by name, text or PDF text", "Notizen nach Name, Text oder PDF-Text suchen"), self.settings.binding(Action::FindNotes).label());
            lens = helpui::mark("rail.find", self.rail_button(ui, Icon::Lens, self.find.is_some()).on_hover_text(tip)).clicked();
        });
        if books {
            self.toggle_sidebar();
        }
        if lens {
            if self.find.is_some() { self.find = None } else { self.open_find() }
        }
    }

    /// Finding notes: a field, and the notes that match, best first.
    fn find_panel(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let docs = self.finder.docs();
        let version = self.finder.version();
        let (busy, done, total) = (self.finder.busy(), self.finder.done.load(Ordering::SeqCst), self.finder.total.load(Ordering::SeqCst));
        let scope_name = if self.find.as_ref().is_some_and(|f| f.scope == self.root) {
            self.tr("all notes", "allen Notizen").to_string()
        } else {
            self.find.as_ref().and_then(|f| f.scope.file_name()).map(|n| format!("\"{}\"", n.to_string_lossy())).unwrap_or_default()
        };
        let hint = format!("{} {scope_name}", self.tr("Search in", "Suchen in"));
        let (in_name, in_pdf) = (self.tr("name", "Name"), self.tr("PDF page", "PDF-Seite"));
        let (one, many) = (self.tr("note", "Notiz"), self.tr("notes", "Notizen"));
        let only = self.tr("Only in", "Nur in");
        let vault = self.root.clone();
        let mut open: Option<crate::finder::Hit> = None;
        let mut close = false;
        let Some(find) = self.find.as_mut() else { return };
        egui::Panel::left("find").default_size(360.0).frame(egui::Frame::new().fill(LIST_BG).inner_margin(egui::Margin::symmetric(10, 10))).show(root, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut find.text).hint_text(hint).desired_width(f32::INFINITY).font(FontId::proportional(15.0)));
            if std::mem::take(&mut find.focus) {
                r.request_focus();
            }
            if r.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    open = find.hits.first().cloned();
                }
            }
            // The whole vault by default; a tick narrows it to the folder chosen.
            if find.here != vault {
                let name = find.here.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if ui.checkbox(&mut find.only_here, format!("{only} \"{name}\"")).changed() {
                    find.scope = crate::finder::scope_for(&vault, &find.here, find.only_here);
                    find.found_for = None;
                }
            }
            let key = (find.text.clone(), version);
            if find.found_for.as_ref() != Some(&key) {
                find.hits = crate::finder::search(&docs, &find.scope, &find.text, 300);
                find.found_for = Some(key);
            }
            ui.add_space(4.0);
            let grey = Color32::from_gray(110);
            if busy && total > 0 {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(egui::RichText::new(format!("{done} / {total}")).color(grey).size(12.0));
                });
            } else if !find.text.trim().is_empty() {
                let n = find.hits.len();
                ui.label(egui::RichText::new(format!("{n} {}", if n == 1 { one } else { many })).color(grey).size(12.0));
            }
            ui.add_space(4.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for h in &find.hits {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(rect, 4.0, Color32::from_black_alpha(14));
                    }
                    let p = ui.painter().with_clip_rect(rect);
                    let place = match h.place {
                        crate::finder::Place::Name => in_name.to_string(),
                        crate::finder::Place::Text => "Text".to_string(),
                        crate::finder::Place::Pdf(n) => format!("{in_pdf} {}", n + 1),
                    };
                    // Which folder it is in, as the search spans the vault.
                    let folder = h.path.parent().and_then(|d| d.strip_prefix(&vault).ok()).map(|r| r.to_string_lossy().into_owned()).filter(|r| !r.is_empty());
                    // (A match in the name shows the folder below it already.)
                    let place = match folder {
                        Some(f) if h.place != crate::finder::Place::Name => format!("{f} · {place}"),
                        _ => place,
                    };
                    let at = p.text(rect.right_top() + Vec2::new(-8.0, 9.0), egui::Align2::RIGHT_TOP, place, FontId::proportional(11.0), ACCENT);
                    // The name stops with "…" before the place, never under it.
                    let room = (at.left() - 10.0 - (rect.left() + 8.0)).max(20.0);
                    let name = one_line(ui, h.title.clone(), FontId::proportional(14.0), Color32::from_gray(25), room);
                    p.galley(rect.min + Vec2::new(8.0, 7.0), name, Color32::from_gray(25));
                    p.text(rect.min + Vec2::new(8.0, 28.0), egui::Align2::LEFT_TOP, &h.snippet, FontId::proportional(12.0), grey);
                    if resp.on_hover_text(h.path.display().to_string()).clicked() {
                        open = Some(h.clone());
                    }
                }
            });
        });
        if close {
            self.find = None;
        }
        if let Some(h) = open {
            self.open_hit(ctx, h);
        }
    }

    /// A found note opened, with its matches marked when they are in its text or PDF.
    fn open_hit(&mut self, ctx: &egui::Context, h: crate::finder::Hit) {
        let query = self.find.as_ref().map(|f| f.text.trim().to_string()).unwrap_or_default();
        if let Some(dir) = h.path.parent() {
            self.folder = dir.to_path_buf();
        }
        self.select(ctx, h.path.clone());
        if h.place == crate::finder::Place::Name || self.open.as_ref().map(|s| &s.path) != Some(&h.path) {
            return;
        }
        // The in-note search, set to the word found there (all of them when they stand together).
        let word = query.split_whitespace().next().unwrap_or("").to_string();
        let text = if h.snippet.to_lowercase().contains(&query.to_lowercase()) { query } else { word };
        self.open_search(ctx);
        if let Some(s) = self.search.as_mut() {
            s.text = text;
            s.focus = false;
            s.found_for = None;
            s.fresh = true;
        }
    }

    /// Shift+I: an empty page after the one in view, like it in size and paper.
    fn insert_page(&mut self) {
        self.commit_typing();
        let Some(shown) = self.open.as_ref() else { return };
        if shown.note.canvas {
            self.status = "A canvas has no pages: it grows as you draw past its edges".into();
            return;
        }
        let n = shown.session.doc().page_count();
        let cur = self.current_page().min(n.saturating_sub(1));
        let at = if n == 0 { 0 } else { cur + 1 };
        let page = crate::ops::blank_page(shown.session.doc().pages().get(cur));
        if self.edit(vec![crate::ops::Op::AddPage { at, page }]) {
            self.sel = None;
            self.search_stale();
            self.status = format!("Empty page {} inserted", at + 1);
        }
    }

    /// Ctrl+F or /: the search bar, its field given the keyboard. The PDF's text is read on a
    /// thread the first time.
    fn open_search(&mut self, ctx: &egui::Context) {
        let Some(shown) = self.open.as_mut() else { return };
        let s = self.search.get_or_insert_with(|| Search { text: String::new(), focus: true, hits: vec![], current: 0, found_for: None, reveal: false, fresh: false });
        s.focus = true;
        read_pdf_text(shown, ctx);
    }

    /// The note changed: find the matches again.
    fn search_stale(&mut self) {
        if let Some(s) = &mut self.search {
            s.found_for = None;
        }
    }

    fn search_bar(&mut self, root: &mut egui::Ui) {
        let Some(shown) = self.open.as_mut() else {
            self.search = None;
            return;
        };
        let Some(search) = self.search.as_mut() else { return };
        // Another note was shown, or its pages changed, while the bar was open: read its PDF too.
        read_pdf_text(shown, root.ctx());
        if let Some(rx) = &shown.pdf_text_rx {
            if let Ok(t) = rx.try_recv() {
                shown.pdf_text = Some(Arc::new(t));
                shown.pdf_text_rx = None;
            }
        }
        let reading = shown.pdf_text_rx.is_some();
        let (mut close, mut next, mut prev) = (false, false, false);
        let before = search.text.clone();
        egui::Panel::top("search").frame(egui::Frame::new().fill(Color32::from_rgb(0xfa, 0xf8, 0xf0)).inner_margin(egui::Margin::symmetric(12, 5))).show(root, |ui| {
            ui.horizontal(|ui| {
                ui.label("Search");
                let r = ui.add(egui::TextEdit::singleline(&mut search.text).desired_width(280.0).hint_text("text in the note or in its PDF"));
                if search.focus {
                    r.request_focus();
                    search.focus = false;
                }
                if r.lost_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    } else if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if ui.input(|i| i.modifiers.shift) { prev = true } else { next = true }
                        r.request_focus();
                    }
                }
                let n = search.hits.len();
                let what = if search.text.trim().is_empty() {
                    String::new()
                } else if n == 0 {
                    "No matches".into()
                } else {
                    format!("{} of {n}", search.current + 1)
                };
                ui.label(egui::RichText::new(what).color(Color32::from_gray(90)));
                if ui.add_enabled(n > 0, egui::Button::new("Previous")).on_hover_text("Previous match (Shift+Enter)").clicked() {
                    prev = true;
                }
                if ui.add_enabled(n > 0, egui::Button::new("Next")).on_hover_text("Next match (Enter)").clicked() {
                    next = true;
                }
                if reading {
                    ui.spinner();
                    ui.label(egui::RichText::new("reading the PDF…").color(Color32::from_gray(110)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").on_hover_text("Close (Esc)").clicked() {
                        close = true;
                    }
                });
            });
        });
        if close {
            self.search = None;
            return;
        }
        let key = (search.text.clone(), shown.session.version(), shown.pdf_text.is_some());
        if search.found_for.as_ref() != Some(&key) {
            search.hits = find_hits(shown, &search.text);
            if search.text != before || search.found_for.is_none() {
                // A new search starts at the first match from the page in view.
                let from = self.layout.iter().position(|r| r.max.y >= self.canvas_rect.min.y).unwrap_or(0);
                search.current = search.hits.iter().position(|h| h.page >= from).unwrap_or(0);
                search.reveal = !search.hits.is_empty() && (search.text != before || search.fresh);
                if search.fresh {
                    search.current = 0;
                }
            }
            if !search.hits.is_empty() || !reading {
                search.fresh = false;
            }
            search.current = search.current.min(search.hits.len().saturating_sub(1));
            search.found_for = Some(key);
        }
        let n = search.hits.len();
        if n > 0 && (next || prev) {
            search.current = if next { (search.current + 1) % n } else { (search.current + n - 1) % n };
            search.reveal = true;
        }
    }

    /// What a log needs to be read: version, window system, settings that shape the input.
    fn log_header(&self, ctx: &egui::Context) -> String {
        let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let s = &self.settings;
        format!(
            "OneCoat {} input log; session={session} desktop={desktop} wayland={} pinch={} ppp={:.2}\nscroll_speed={} touchpad_zoom={}\nlines: seconds since start, then the event; wheel dx/dy in egui's direction (content moves by it); view offsets in points; \"button\" lines are clicks and the taps the system turns into clicks (no button line: the tap never reached OneCoat), \"page:\" lines how the page read them",
            env!("CARGO_PKG_VERSION"),
            std::env::var_os("WAYLAND_DISPLAY").is_some(),
            if self.pinch.is_some() { "listening" } else { "unavailable" },
            ctx.pixels_per_point(),
            s.scroll_speed,
            s.touchpad_zoom,
        )
    }

    /// The settings window (Ctrl+,).
    /// The help (F1): the pages of [crate::help], a list of titles beside the page shown.
    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let mut open = true;
        let mut page = self.help_page;
        egui::Window::new("Help").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    for (i, p) in crate::help::PAGES.iter().enumerate() {
                        if ui.add(egui::Button::selectable(i == page, p.title)).clicked() {
                            page = i;
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(440.0);
                        let p = &crate::help::PAGES[page.min(crate::help::PAGES.len() - 1)];
                        ui.heading(p.title);
                        for text in p.paragraphs {
                            ui.add_space(6.0);
                            ui.add(egui::Label::new(*text).wrap());
                        }
                    });
                });
            });
        });
        self.help_page = page;
        self.help_open = open;
    }

    /// Manual saving: Save / Don't save / Cancel before leaving a note with unsaved edits.
    fn pending_dialog(&mut self, ctx: &egui::Context) {
        let Some(then) = self.pending.clone() else { return };
        let name = self.open.as_ref().map(|s| s.path.file_stem().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default();
        #[derive(PartialEq)]
        enum Answer {
            Save,
            Discard,
            Cancel,
        }
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.heading("Unsaved changes");
            ui.label(format!("\"{name}\" has changes that are not saved yet."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(egui::RichText::new("Save").strong()).clicked() {
                    answer = Some(Answer::Save);
                }
                if ui.button("Don't save").clicked() {
                    answer = Some(Answer::Discard);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(Answer::Cancel);
                }
            });
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(Answer::Cancel);
        }
        let Some(answer) = answer else { return };
        self.pending = None;
        match answer {
            Answer::Cancel => return,
            Answer::Save => {
                self.save_key();
                if self.open.as_ref().is_some_and(|s| s.session.dirty()) {
                    return; // not saved: the status line says why
                }
            }
            Answer::Discard => {
                self.typing = None;
                self.open = None; // the edits go
                if matches!(then, Pending::Close) {
                    self.selected = None;
                }
            }
        }
        match then {
            Pending::Select(p) => self.select(ctx, p),
            Pending::Folder(d) => self.open_folder(ctx, d),
            Pending::Note(n) => self.open_note(ctx, n),
            Pending::Close => {
                self.may_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// Typing into the flow (the note's rich text) with the Text tool. Every change goes into the
/// note at once; typing on joins the last undo step up to the end of a word or line, so Ctrl+Z
/// takes back a word at a time.
impl App {
    /// Start typing into the open note's flow (or keep on). False on a canvas, which has none.
    fn flow_start(&mut self) -> bool {
        let Some(shown) = self.open.as_ref() else { return false };
        if shown.note.canvas {
            self.status = self.tr("A canvas has no flowing text: write by hand, or use a note with pages", "Eine Leinwand hat keinen Fließtext: schreib von Hand oder nimm eine Notiz mit Seiten").into();
            return false;
        }
        if self.flow_typing.is_some() && self.flow_note == shown.path {
            return true;
        }
        self.commit_typing();
        let Some(shown) = self.open.as_ref() else { return false };
        let flow = shown.flow_text.as_deref().cloned().unwrap_or_default();
        self.flow_typing = Some(crate::flowtype::FlowTyping::new(flow));
        self.flow_note = shown.path.clone();
        self.flow_version = None;
        self.sel = None;
        // Clicking in to write starts out typing; Escape goes to vim's normal mode.
        self.flow_vim.insert_mode();
        true
    }

    /// Whether the flow's caret shows now: right after it moved or text was typed, then
    /// blinking ([crate::flowtype::caret_shown]).
    fn caret_blink(&mut self, ctx: &egui::Context) -> bool {
        let Some(t) = self.flow_typing.as_ref() else { return false };
        // Anything that moves the caret on screen (also Tab changing a line's indent) shows it
        // at once and starts the blink over, as in vim and other editors.
        let shown_at = self.flow_frame().and_then(|f| f.caret_rect(t.caret.para, t.caret.offset)).map(|(p, r)| (p, r.x.round() as i64, r.y.round() as i64));
        let now = format!("{:?} {:?} {:?} {}", t.caret, t.spot(), shown_at, t.flow.paragraphs.iter().map(|p| p.len()).sum::<usize>());
        if self.caret_seen.0 != now {
            self.caret_seen = (now, Instant::now());
        }
        let since = self.caret_seen.1.elapsed().as_secs_f64();
        let b = crate::flowtype::BLINK;
        ctx.request_repaint_after(Duration::from_secs_f64(b - since % b + 0.005));
        crate::flowtype::caret_shown(since)
    }

    /// The flow as laid out now (an empty one laid out on the spot).
    fn flow_frame(&self) -> Option<Arc<crate::flowlayout::FlowFrame>> {
        let shown = self.open.as_ref()?;
        let t = self.flow_typing.as_ref()?;
        Some(match &shown.flow {
            Some(f) => f.clone(),
            None => Arc::new(crate::flowview::layout_note(&t.flow, &shown.note, crate::flowview::shared_fonts())),
        })
    }

    /// A click with the Text tool at content px [c] of [page]: the caret goes there (Shift: the
    /// selection reaches there) or a checkbox is ticked; in empty space the caret goes where clicked.
    /// A second click selects the word, a third the line shown.
    fn flow_click(&mut self, page: usize, c: [f64; 2], extend: bool, clicks: u8) {
        if !self.flow_start() {
            return;
        }
        let Some(frame) = self.flow_frame() else { return };
        let Some(t) = self.flow_typing.as_mut() else { return };
        t.click(&frame, crate::flowview::shared_fonts(), page, c[0], c[1], extend);
        let at = t.caret;
        match clicks {
            2 => t.select_word(at),
            3.. => t.select_line(&frame, at),
            _ => {}
        }
        self.flow_changed();
    }

    /// Put the flow as typed into the note, when it changed.
    fn flow_changed(&mut self) {
        let in_view = self.current_page();
        let Some(t) = self.flow_typing.as_mut() else { return };
        if !t.take_changed() {
            return;
        }
        let Some(shown) = self.open.as_mut() else { return };
        if shown.path != self.flow_note {
            return;
        }
        let bytes = if t.flow.is_empty() { None } else { Some(Arc::new(crate::flow::write(&t.flow))) };
        let join = self.flow_version == Some(shown.session.version()) && self.last_edit.is_some_and(|e| e.elapsed() < FLOW_JOIN);
        // Ink on lines the edit moved moves with them, in the same undo step (INTENTIONS 122).
        // Laid out once per change: for the ink and then for showing it.
        let new_frame = crate::flowview::layout_note(&t.flow, &shown.note, crate::flowview::shared_fonts());
        let moves = match (self.settings.ink_follows_text, shown.flow.clone(), shown.flow_text.clone()) {
            (true, Some(old_frame), Some(old_flow)) => {
                let sheets = crate::inkfollow::sheets_of(&shown.note);
                let clearance = self.settings.drawing_clearance_mm as f64 * crate::inkfollow::PX_PER_MM;
                let memory = self.ink_memory.take().filter(|(p, _)| *p == shown.path).map(|(_, m)| m).unwrap_or_default();
                let (ops, memory) = crate::inkfollow::ops(shown.session.doc(), &sheets, clearance, (&old_flow, &old_frame), (&t.flow, &new_frame), &memory);
                self.ink_memory = Some((shown.path.clone(), memory));
                ops
            }
            _ => Vec::new(),
        };
        let moved = !moves.is_empty();
        match shown.session.edit_flow_with(bytes.clone(), join, moves) {
            Ok(()) => {
                if self.settings.remember_place {
                    shown.session.mark_edited_in_view(in_view);
                }
                // Only the flow changed: the rest of the note is not read again.
                match bytes {
                    Some(b) => shown.note.assets.insert(crate::flowview::ENTRY.into(), b),
                    None => shown.note.assets.remove(crate::flowview::ENTRY),
                };
                shown.set_flow_laid_out(&t.flow, new_frame);
                if moved {
                    // The ink moved too: its pages are drawn again.
                    self.ink_gen += 1;
                    let touched = shown.session.touched().to_vec();
                    shown.reshape(Some(&touched), self.ink_gen);
                }
                self.flow_version = Some(shown.session.version());
                self.save_at = Some(Instant::now() + SAVE_DELAY);
                self.last_edit = Some(Instant::now());
            }
            Err(e) => self.status = e,
        }
    }

    /// After an undo, a redo or a change from another device: type on in the flow as it is now.
    fn flow_reload(&mut self) {
        let (Some(t), Some(shown)) = (self.flow_typing.as_mut(), self.open.as_ref()) else { return };
        t.flow = shown.flow_text.as_deref().cloned().unwrap_or_default();
        t.caret = crate::flowedit::clamp(&t.flow, t.caret);
        t.anchor = crate::flowedit::clamp(&t.flow, t.anchor);
        t.take_changed();
        self.flow_version = None;
    }

    /// Stop typing into the flow when its note or the tool is left.
    fn flow_check(&mut self) {
        if self.flow_typing.is_some() && (self.tool != Tool::Text || self.open.as_ref().is_none_or(|s| s.path != self.flow_note) || self.typing.is_some()) {
            self.flow_typing = None;
            self.flow_drag = false;
        }
    }

    /// The keyboard while typing into the flow: text, Enter, Backspace and Delete, the arrows
    /// (Ctrl: by words; Shift: selecting), Home and End, Tab, Ctrl+A, the formatting shortcuts of the settings (Ctrl+B/I, Ctrl+Shift+U: the selection, else the part of the line around the caret; Ctrl+1/2/3 headings; Ctrl+. and Ctrl+/ lists), the shortcut being learnt in the tutorial, Ctrl+Backspace / Alt+Backspace (a word back), Ctrl+U and Ctrl+K (delete to the line's start or end), copy, cut and
    /// paste. Keys it uses are taken, so single-letter tool shortcuts type instead; Ctrl+Z, Ctrl+F
    /// and the like still reach the rest of the window.
    fn flow_keys(&mut self, ctx: &egui::Context) {
        if self.flow_typing.is_none() || ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let Some(frame) = self.flow_frame() else { return };
        // The Tab presses egui was not given (they would have moved the focus) come last.
        let mut events = ctx.input(|i| i.events.clone());
        events.append(&mut self.tabs);
        let mut used = vec![false; events.len()];
        let mut leave = false;
        // A word typed (a space after it) or a line ended closes the undo step.
        let mut boundary = false;
        let whole_part = self.settings.format_whole_part;
        // During the tutorial a combination pressed becomes the shortcut being learnt; otherwise
        // the flow's formatting shortcuts (settings) come before its built-in edit keys.
        let mut runs: Vec<Option<Action>> = vec![None; events.len()];
        for (n, e) in events.iter().enumerate() {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                runs[n] = self.learn_key(*key, *modifiers).or_else(|| self.settings.flow_action_for(*key, *modifiers));
            }
        }
        for a in runs.iter().flatten() {
            self.record_use(*a);
        }
        let vim_on = self.settings.vim_editing;
        // Undo and redo vim asked for (`u`, Ctrl+R), run once the keys are through.
        let mut vim_undo: Vec<(bool, usize)> = vec![];
        let smart_overflow = self.settings.smart_overflow;
        let settings = self.settings.clone();
        let note = self.open.as_ref().map(|s| &s.note);
        // The ink Enter must not push text into (the stroke-text overlap handler), read at the
        // first Enter.
        let shown_doc = self.open.as_ref().filter(|_| settings.ink_follows_text).map(|s| s.session.doc());
        let mut ink_now: Option<(Vec<crate::inkfollow::Mark>, Vec<crate::inkfollow::Mark>, Vec<crate::inkfollow::Sheet>)> = None;
        let Some(t) = self.flow_typing.as_mut() else { return };
        t.rules.format_whole_part = whole_part;
        use crate::flowtype::Key as K;
        use egui::Key;
        for (n, e) in events.iter().enumerate() {
            if vim_on {
                if let Some(ks) = vim_keys_of(e, self.flow_vim.mode == crate::vimkeys::Mode::Insert) {
                    used[n] = true;
                    for k in ks {
                        match self.flow_vim.key(t, k) {
                            crate::vimkeys::Outcome::Undo(n) => vim_undo.push((true, n)),
                            crate::vimkeys::Outcome::Redo(n) => vim_undo.push((false, n)),
                            crate::vimkeys::Outcome::Leave => leave = true,
                            // Each command is an undo step of its own.
                            _ => boundary = true,
                        }
                    }
                    continue;
                }
            }
            match e {
                egui::Event::Text(s) => {
                    t.type_text(s);
                    boundary |= s.contains(char::is_whitespace);
                    used[n] = true;
                }
                egui::Event::Paste(s) => {
                    t.type_text(&s.replace("\r\n", "\n").replace('\r', "\n"));
                    used[n] = true;
                }
                egui::Event::Copy => {
                    if t.selection().is_some() {
                        ctx.copy_text(t.selected_text());
                    }
                    used[n] = true;
                }
                egui::Event::Cut => {
                    if t.selection().is_some() {
                        ctx.copy_text(t.cut());
                    }
                    used[n] = true;
                }
                egui::Event::Key { key, pressed, modifiers, .. } => {
                    let cmd = modifiers.command;
                    let k = crate::focuskeys::flow_key_in(*key, *modifiers, &settings);
                    if !*pressed {
                        used[n] = !cmd;
                        continue;
                    }
                    if let Some(a) = runs[n] {
                        customize::apply_flow_action(t, &frame, a);
                        used[n] = true;
                    } else if let Some(k) = k {
                        let before = (k == K::Enter && smart_overflow).then(|| t.flow.clone());
                        if k == K::Enter && modifiers.shift {
                            t.enter_in_column(&frame, crate::flowview::shared_fonts());
                        } else {
                            t.key(&frame, k, modifiers.shift);
                        }
                        // A full page makes room from its blank lines below the caret first
                        // (INTENTIONS 123).
                        if let (Some(before), Some(note)) = (before, note) {
                            let lay = |f: &crate::flow::TextFlow| crate::flowview::layout_note(f, note, crate::flowview::shared_fonts());
                            let caret = t.caret.para;
                            // Not when eating a blank line pushes text into a drawing
                            // (md/stroke-text-overlap.md).
                            let (marks, pictures, sheets) = ink_now.get_or_insert_with(|| match shown_doc {
                                Some(doc) => {
                                    let (m, p) = crate::inkfollow::ink_of(doc);
                                    (m, p, crate::inkfollow::sheets_of(note))
                                }
                                None => Default::default(),
                            });
                            let ink = crate::inkfollow::Ink { marks, pictures, sheets, clearance: settings.drawing_clearance_mm as f64 * crate::inkfollow::PX_PER_MM };
                            let old = lay(&before);
                            let harm = |f: &crate::flow::TextFlow| if ink.marks.is_empty() { 0 } else { crate::inkfollow::harm(&ink, (&before, &old), (f, &lay(f))) };
                            if crate::overflowstop::eat_blanks_guarded(&before, &mut t.flow, caret, &lay, &harm) > 0 {
                                t.mark_changed();
                            }
                        }
                        boundary |= matches!(k, K::Enter | K::LineBackspace | K::LineDelete);
                        used[n] = true;
                    } else if *key == Key::Escape {
                        leave = true;
                        used[n] = true;
                    } else if cmd {
                        used[n] = true;
                        match key {
                            Key::A => t.select_all(),
                            Key::C | Key::X | Key::V => {} // as Copy, Cut and Paste
                            _ => used[n] = false,
                        }
                    } else {
                        // A letter types, it doesn't pick a tool; F1, F11 and the like still work.
                        used[n] = !is_function_key(*key);
                    }
                }
                _ => {}
            }
        }
        if used.iter().any(|u| *u) {
            ctx.input_mut(|i| {
                let mut k = 0;
                i.events.retain(|_| {
                    let keep = !used.get(k).copied().unwrap_or(false);
                    k += 1;
                    keep
                });
            });
        }
        self.flow_changed();
        if boundary {
            self.flow_version = None;
        }
        for (back, n) in vim_undo {
            for _ in 0..n.min(1000) {
                self.undo_redo(back);
            }
        }
        if leave {
            self.flow_typing = None;
        }
    }

    /// The pointer with the Text tool: a press and drag selects text in the flow. Returns
    /// whether it took the pointer (so the drag doesn't scroll).
    fn flow_pointer(&mut self, resp: &egui::Response, ui: &egui::Ui) -> bool {
        if self.tool != Tool::Text || self.open.as_ref().is_none_or(|s| s.note.canvas) {
            self.flow_drag = false;
            return false;
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin());
            if let Some((page, c)) = origin.and_then(|o| self.page_at(o)) {
                let on_box = self.open.as_ref().and_then(|s| s.note.pages.get(page).map(|p| (s, p))).is_some_and(|(s, p)| {
                    crate::select::hit(&p.items, s.session.doc().items(page), c, 6.0 / self.scale as f64).is_some_and(|i| matches!(p.items.get(i), Some(Item::Text(_))))
                });
                if !on_box {
                    let shift = ui.input(|i| i.modifiers.shift);
                    let on_sel = !shift
                        && self.flow_frame().is_some_and(|f| self.flow_typing.as_ref().is_some_and(|t| t.on_selection(&f, page, c[0], c[1])));
                    if on_sel {
                        // A press on the selection: the drag moves it.
                        self.flow_moving = true;
                    } else {
                        self.flow_click(page, c, shift, 1);
                    }
                    self.flow_drag = self.flow_typing.is_some();
                }
            }
        }
        if !self.flow_drag {
            return false;
        }
        let fonts = crate::flowview::shared_fonts();
        if let (Some(p), true) = (resp.interact_pointer_pos(), resp.dragged_by(egui::PointerButton::Primary)) {
            if let (Some((page, c)), Some(frame)) = (self.page_at(p), self.flow_frame()) {
                if let Some(t) = self.flow_typing.as_mut() {
                    if self.flow_moving {
                        self.flow_drop = t.drop_marker(&frame, fonts, page, c[0], c[1]);
                        let copy = ui.input(|i| i.modifiers.command);
                        ui.ctx().set_cursor_icon(if copy { egui::CursorIcon::Copy } else { egui::CursorIcon::Grabbing });
                    } else {
                        t.drag_to(&frame, page, c[0], c[1]);
                    }
                }
            }
        }
        if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            if self.flow_moving {
                self.count("drag_text", false);
                // Let go: the selection lands there (Ctrl: a copy does).
                let copy = ui.input(|i| i.modifiers.command);
                let at = ui.input(|i| i.pointer.latest_pos()).and_then(|p| self.page_at(p));
                if let (Some((page, c)), Some(frame)) = (at, self.flow_frame()) {
                    if let Some(t) = self.flow_typing.as_mut() {
                        if t.drop_selection(&frame, fonts, page, c[0], c[1], copy) {
                            self.flow_version = None; // a move is an undo step of its own
                        }
                    }
                }
                self.flow_changed();
                self.flow_version = None;
            }
            self.flow_drag = false;
            self.flow_moving = false;
            self.flow_drop = None;
        }
        true
    }

    /// The right-click menu while typing into the flow: character and line formatting.
    fn flow_menu(&mut self, resp: &egui::Response) {
        if self.flow_typing.is_none() || self.tool != Tool::Text {
            return;
        }
        let ctx = resp.ctx.clone();
        let used = std::cell::Cell::new(false);
        resp.context_menu(|ui| {
            ui.set_min_width(200.0);
            let Some(t) = self.flow_typing.as_mut() else { return };
            let on = t.style_here();
            let line = t.line_here().cloned().unwrap_or_default();
            use crate::flow::{Align, CharStyle, ListKind};
            let mut toggle = |ui: &mut egui::Ui, label: &str, key: &str, is: bool, f: &dyn Fn(&CharStyle) -> CharStyle| {
                let text = if key.is_empty() { label.to_string() } else { format!("{label}    {key}") };
                if ui.add(egui::Button::selectable(is, text)).clicked() {
                    t.format(f);
                    ui.close();
                used.set(true);
                }
            };
            toggle(ui, "Bold", "Ctrl+B", on.bold, &|s| CharStyle { bold: !on.bold, ..s.clone() });
            toggle(ui, "Italic", "Ctrl+I", on.italic, &|s| CharStyle { italic: !on.italic, ..s.clone() });
            toggle(ui, "Underline", "Ctrl+Shift+U", on.underline, &|s| CharStyle { underline: !on.underline, ..s.clone() });
            toggle(ui, "Strikethrough", "", on.strike, &|s| CharStyle { strike: !on.strike, ..s.clone() });
            toggle(ui, "Code", "", on.code, &|s| CharStyle { code: !on.code, ..s.clone() });
            // Every pen colour too (owner), each with its swatch.
            let de = self.settings.language == crate::when::Language::German;
            let mut pick = |ui: &mut egui::Ui, list: Vec<crate::draw::TextColor>, now: Option<[u8; 3]>, set: &dyn Fn(&CharStyle, Option<[u8; 3]>) -> CharStyle| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    let mut pens_shown = false;
                    for (c, en, g) in list {
                        // The pen's colours under their own heading, after the text's own ones.
                        if !pens_shown && c.is_some_and(|c| crate::draw::PEN_COLORS.iter().any(|p| p.0 == c)) {
                            pens_shown = true;
                            ui.separator();
                            ui.label(egui::RichText::new(if de { "Stiftfarben" } else { "Pen colours" }).small().strong());
                        }
                        let row = ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            if let Some(c) = c {
                                ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                            }
                            ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_gray(150)), StrokeKind::Inside);
                            ui.add(egui::Button::selectable(now == c, if de { g } else { en }))
                        });
                        if row.inner.clicked() {
                            t.format(|s| set(s, c));
                            ui.close();
                            used.set(true);
                        }
                    }
                });
            };
            ui.menu_button(if de { "Textfarbe" } else { "Text colour" }, |ui| pick(ui, crate::draw::text_colors(), on.color, &|s, c| CharStyle { color: c, ..s.clone() }));
            ui.menu_button(if de { "Hervorheben" } else { "Highlight" }, |ui| pick(ui, crate::draw::text_highlights(), on.highlight, &|s, c| CharStyle { highlight: c, ..s.clone() }));
            ui.menu_button("Size", |ui| {
                for pt in [None, Some(9.0), Some(10.0), Some(12.0), Some(14.0), Some(16.0), Some(18.0), Some(24.0), Some(32.0)] {
                    let name = pt.map_or("Automatic".to_string(), |p| format!("{p} pt"));
                    if ui.add(egui::Button::selectable(on.size_pt == pt, name)).clicked() {
                        t.format(|s| CharStyle { size_pt: pt, ..s.clone() });
                        ui.close();
                used.set(true);
                    }
                }
            });
            ui.menu_button("Font", |ui| {
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    if ui.add(egui::Button::selectable(on.face.is_none(), "Default (Sans)")).clicked() {
                        t.format(|s| CharStyle { face: None, ..s.clone() });
                        ui.close();
                used.set(true);
                    }
                    for (face, _) in crate::flowfonts::bundled_families() {
                        if ui.add(egui::Button::selectable(on.face.as_deref() == Some(face), face)).clicked() {
                            t.format(|s| CharStyle { face: Some(face.to_string()), ..s.clone() });
                            ui.close();
                used.set(true);
                        }
                    }
                });
            });
            ui.separator();
            ui.menu_button("Paragraph", |ui| {
                let mut set = |ui: &mut egui::Ui, label: &str, is: bool, f: &dyn Fn(&mut crate::flow::Paragraph)| {
                    if ui.add(egui::Button::selectable(is, label)).clicked() {
                        t.format_lines(f);
                        ui.close();
                used.set(true);
                    }
                };
                let heading = |n: i32| move |p: &mut crate::flow::Paragraph| crate::flowtype::set_heading(p, n);
                set(ui, "Body text", line.heading_level == 0, &heading(0));
                for n in 1..=3 {
                    set(ui, &format!("Heading {n}    Ctrl+{n}"), line.heading_level == n, &heading(n));
                }
            });
            ui.menu_button("List", |ui| {
                for (name, kind) in [("None", ListKind::None), ("Bullets", ListKind::Bullet), ("Numbers", ListKind::Ordered), ("Checkboxes", ListKind::Check)] {
                    if ui.add(egui::Button::selectable(line.list == kind, name)).clicked() {
                        t.format_lines(|p| {
                            p.list = kind;
                            p.checked &= kind == ListKind::Check;
                        });
                        ui.close();
                used.set(true);
                    }
                }
            });
            ui.menu_button("Align", |ui| {
                for (name, a) in [("Left", Align::Left), ("Centre", Align::Center), ("Right", Align::Right), ("Justify", Align::Justify)] {
                    if ui.add(egui::Button::selectable(line.align == a, name)).clicked() {
                        t.format_lines(|p| p.align = a);
                        ui.close();
                used.set(true);
                    }
                }
            });
            let quoted = line.quote.is_some();
            if ui.add(egui::Button::selectable(quoted, "Quote")).clicked() {
                let id = t.flow.paragraphs.iter().filter_map(|p| p.quote.map(|q| q.id)).max().map_or(1, |m| m + 1);
                t.format_lines(|p| p.quote = if quoted { None } else { Some(crate::flow::Quote { id, kind: None }) });
                ui.close();
                used.set(true);
            }
            ui.separator();
            let has_sel = t.selection().is_some();
            if ui.add_enabled(has_sel, egui::Button::new("Cut    Ctrl+X")).clicked() {
                ctx.copy_text(t.cut());
                ui.close();
                used.set(true);
            }
            if ui.add_enabled(has_sel, egui::Button::new("Copy    Ctrl+C")).clicked() {
                ctx.copy_text(t.selected_text());
                ui.close();
                used.set(true);
            }
            if ui.button("Select all    Ctrl+A").clicked() {
                t.select_all();
                ui.close();
                used.set(true);
            }
        });
        if used.get() {
            self.count("format_menu", false);
        }
        self.flow_changed();
    }
}

/// Typing within this long of the last change joins its undo step.
const FLOW_JOIN: Duration = Duration::from_secs(2);

/// F1 to F35: keys typing never takes, so their shortcuts work while typing.
fn is_function_key(key: egui::Key) -> bool {
    let name = key.name();
    name.len() > 1 && name.starts_with('F') && name[1..].bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod wet_tests {
    use super::*;

    fn wet_with_image(drawing: bool) -> Wet {
        let ctx = egui::Context::default();
        let tex = ctx.load_texture("t", egui::ColorImage::new([1, 1], vec![Color32::BLACK]), egui::TextureOptions::LINEAR);
        Wet { stroke: 1, drawing, page: 0, sent: 40, shown: Some((40, tex, Rect::from_min_size(Pos2::ZERO, Vec2::splat(10.0)))), ..Wet::default() }
    }

    /// The pencil's wet image belongs to the pencil stroke being drawn, and to nothing else.
    #[test]
    fn the_wet_pencil_image_shows_only_while_that_pencil_stroke_is_drawn() {
        assert!(wet_with_image(true).live().is_some(), "drawing with the pencil: its image");
        assert!(wet_with_image(false).live().is_none(), "a pen stroke after a pencil stroke: not the old pencil image");
    }

    /// The pencil stroke just put down keeps its image until its shape is built.
    #[test]
    fn a_pencil_stroke_just_put_down_keeps_its_image_for_a_moment() {
        let mut w = wet_with_image(false);
        w.put_down = Some((0, 5, Instant::now()));
        assert!(w.settling(0, 5).is_some());
        assert!(w.settling(0, 4).is_none());
    }
}

/// The vim keys in input event [e] while typing with vim keys (INTENTIONS 64). None: not vim's,
/// handled as usual; an empty list: taken, but nothing for vim (a letter's key press, whose
/// character comes as text). In insert mode only Escape is vim's.
fn vim_keys_of(e: &egui::Event, insert: bool) -> Option<Vec<crate::vimkeys::VKey>> {
    use crate::vimkeys::VKey;
    use egui::Key;
    match e {
        egui::Event::Key { key: Key::Escape, pressed: true, modifiers, .. } if !modifiers.command => Some(vec![VKey::Esc]),
        _ if insert => None,
        egui::Event::Text(s) => Some(s.chars().map(VKey::Char).collect()),
        egui::Event::Key { key, pressed, modifiers, .. } => {
            if modifiers.command {
                // Ctrl+R is redo; other Ctrl keys (formatting, Ctrl+Z, copy …) work as always.
                return (*key == Key::R && *pressed && !modifiers.shift).then(|| vec![VKey::Redo]);
            }
            if is_function_key(*key) {
                return None;
            }
            if !*pressed {
                return Some(vec![]);
            }
            Some(match key {
                Key::Enter => vec![VKey::Enter],
                Key::Backspace => vec![VKey::Backspace],
                Key::Delete => vec![VKey::Delete],
                Key::ArrowLeft => vec![VKey::Left],
                Key::ArrowRight => vec![VKey::Right],
                Key::ArrowUp => vec![VKey::Up],
                Key::ArrowDown => vec![VKey::Down],
                Key::Home => vec![VKey::Home],
                Key::End => vec![VKey::End],
                _ => vec![],
            })
        }
        _ => None,
    }
}

/// A text box's vim undo: its snapshots before each command and each insert.
#[derive(Default)]
struct BoxUndo {
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    /// The text when insert mode began: all typed in it is one undo step.
    insert_from: Option<(String, usize)>,
}

/// Vim keys in the text box being typed into (INTENTIONS 64): its keys go to [vim] before the
/// text field sees them. Returns whether Escape asked to stop typing.
fn box_vim_keys(ctx: &egui::Context, id: egui::Id, text: &mut String, vim: &mut crate::vimkeys::Vim<String>, h: &mut BoxUndo) -> bool {
    use crate::vimkeys::{Mode, Outcome, PlainText};
    let events = ctx.input(|i| i.events.clone());
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let caret = state.cursor.char_range().map_or(text.chars().count(), |r| r.primary.index.into());
    let mut t = PlainText::new(text, caret);
    if vim.mode == Mode::Insert && h.insert_from.is_none() {
        h.insert_from = Some((t.text.clone(), t.caret));
    }
    let step = |t: &mut PlainText, from: &mut Vec<(String, usize)>, to: &mut Vec<(String, usize)>, n: usize| {
        for _ in 0..n {
            let Some((s, c)) = from.pop() else { break };
            to.push((std::mem::replace(&mut t.text, s), t.caret));
            t.caret = c;
            t.anchor = None;
        }
    };
    let mut used = vec![false; events.len()];
    let mut leave = false;
    for (n, e) in events.iter().enumerate() {
        let Some(ks) = vim_keys_of(e, vim.mode == Mode::Insert) else { continue };
        used[n] = true;
        for k in ks {
            let was_insert = vim.mode == Mode::Insert;
            let snap = (t.text.clone(), t.caret);
            let out = vim.key(&mut t, k);
            match out {
                Outcome::Undo(n) => step(&mut t, &mut h.undo, &mut h.redo, n),
                Outcome::Redo(n) => step(&mut t, &mut h.redo, &mut h.undo, n),
                Outcome::Leave => leave = true,
                _ => {}
            }
            if was_insert {
                // Escape: the insert is one undo step, when it changed anything.
                if let Some(b) = h.insert_from.take().filter(|b| b.0 != t.text) {
                    h.undo.push(b);
                    h.redo.clear();
                }
            } else if vim.mode == Mode::Insert {
                // `cw`, `o`, `i` …: the command and what is typed after it make one step.
                h.insert_from = Some(snap);
            } else if t.text != snap.0 && !matches!(out, Outcome::Undo(_) | Outcome::Redo(_)) {
                h.undo.push(snap);
                h.redo.clear();
            }
        }
    }
    if used.iter().any(|u| *u) {
        ctx.input_mut(|i| {
            let mut k = 0;
            i.events.retain(|_| {
                let keep = !used.get(k).copied().unwrap_or(false);
                k += 1;
                keep
            });
        });
        *text = t.text;
        let head = egui::text::CCursor::new(t.caret);
        let range = match t.anchor {
            Some(a) => egui::text::CCursorRange::two(egui::text::CCursor::new(a), head),
            None => egui::text::CCursorRange::one(head),
        };
        state.cursor.set_char_range(Some(range));
        state.store(ctx, id);
    }
    leave
}

#[cfg(test)]
mod heading_rename_tests {
    use super::*;

    /// The title's name field sits where the title is drawn, at the title's size, so renaming
    /// shows the name in place, only selected (INTENTIONS 87).
    #[test]
    fn the_heading_name_field_starts_where_the_title_is_drawn() {
        for z in [0.5f32, 1.0, 1.7] {
            let origin = Pos2::new(100.0, 40.0);
            let tr = title_rect_at(origin, z, 2000.0);
            let (field, size) = heading_field(tr, z);
            let drawn = origin + Vec2::new(0.0, 22.0 * z);
            assert!((field.min - drawn).length() < 0.01, "zoom {z}: field at {:?}, title at {drawn:?}", field.min);
            assert_eq!(size, 26.0 * z);
            assert!(field.height() >= size, "the name fits");
        }
    }

    /// Notes are renamed in the title above the content, folders in their list row.
    #[test]
    fn notes_are_renamed_in_the_heading_folders_in_the_list() {
        assert!(renames_in_heading(false));
        assert!(!renames_in_heading(true));
    }
}

#[cfg(test)]
mod find_row_tests {
    use super::*;

    /// A found note's name ends with "…" before the folder and place beside it, so the two never
    /// run over each other, also after the note was renamed to a longer name.
    #[test]
    fn a_long_name_in_the_search_list_stops_before_the_place() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let long = "03_Transformationen (Vorlesungsfolien) und noch viel mehr";
            let g = one_line(ui, long.to_string(), FontId::proportional(14.0), Color32::BLACK, 150.0);
            assert!(g.size().x <= 150.5, "fits: {}", g.size().x);
            assert_eq!(g.rows.len(), 1, "one line");
            assert!(g.text().ends_with('…') || g.rows[0].glyphs.last().is_some_and(|c| c.chr == '…'), "elided: {:?}", g.text());
            let short = one_line(ui, "Note".to_string(), FontId::proportional(14.0), Color32::BLACK, 150.0);
            assert!(!short.rows[0].glyphs.iter().any(|c| c.chr == '…'), "a short name stays whole");
        });
        out.textures_delta.clear();
    }
}

/// The digit a key is, for vim counts.
fn digit_of(k: egui::Key) -> Option<u32> {
    use egui::Key::*;
    [Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9].iter().position(|d| *d == k).map(|i| i as u32)
}
