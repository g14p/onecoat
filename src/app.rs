// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: folders and pages on the left, the open note on the right, refreshed whenever the
//! folder changes on disk.

use crate::browse::{self, Entry};
use crate::ink;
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
use std::time::{Duration, Instant, SystemTime};

/// Screen points per content px at 100 %: xnotes content is 150 dpi, a screen point 96 dpi.
const BASE: f32 = 96.0 / 150.0;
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

/// A note as shown: parsed, its ink shaped once, its pictures uploaded once.
/// A translucent stroke's coverage: the pixel size it was built at, its texture and where it goes.
type CovTex = (f32, egui::TextureHandle, Rect);

struct Shown {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    note: Note,
    /// Per page, per item: the ink's centreline and widths (None for non-ink items).
    ink: std::sync::Arc<Vec<Vec<Option<ink::Ribbon>>>>,
    /// Per page, per item: drawn translucent (its coverage image) rather than as a mesh.
    translucent: std::sync::Arc<Vec<Vec<bool>>>,
    /// The pixel size shapes were last asked for, and the first build generation of this note
    /// (shapes from older generations belong to a note shown before).
    ink_px: f32,
    first_gen: u64,
    /// Per page, per item: the ink's bounding box `[x0, y0, x1, y1]` in content px, so strokes
    /// outside the visible area are skipped while drawing.
    ink_bounds: Vec<Vec<[f32; 4]>>,
    /// Per page, per item: the anti-aliased mesh and the pixel size it was built for. Built when a
    /// stroke is first drawn, and again when the zoom or the screen's scale changes.
    aa: Vec<Vec<Option<(f32, ink::AaMesh)>>>,
    textures: HashMap<String, Option<egui::TextureHandle>>,
    /// Identifies this note's PDF to the render thread (changes when the file does).
    pdf_key: u64,
    /// Per note page: the PDF page rendered so far (its pixel width) and the width asked for.
    pdf_tex: HashMap<usize, (usize, egui::TextureHandle)>,
    pdf_asked: HashMap<usize, usize>,
    /// Translucent strokes' coverage textures, by (page, item): the pixel size they were built for,
    /// the texture and the content area it covers.
    cov: HashMap<(usize, usize), Option<CovTex>>,
}

pub struct App {
    root: PathBuf,
    lib: Folder,
    folder: PathBuf,
    open: Option<Shown>,
    selected: Option<PathBuf>,
    /// Scroll position, zoom and their motion.
    view: View,
    /// Where the page view was last drawn, for zooming about its centre from the buttons.
    canvas_rect: Rect,
    changed: Arc<AtomicBool>,
    /// None until a folder is open.
    watch: Option<Watch>,
    status: String,
    refreshed: String,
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
    /// Renders PDF pages off the UI thread.
    pdf: crate::pdfwork::PdfWorker,
    /// Builds stroke shapes off the UI thread.
    ink_worker: crate::inkwork::InkWorker,
    ink_gen: u64,
    /// Touchpad pinches, where the window system reports them (see pinch.rs).
    pinch: Option<(std::sync::mpsc::Receiver<crate::pinch::PinchEvent>, crate::pinch::Pinch)>,
}

/// What the system file dialog picked (none: cancelled or unavailable), and how long it was open.
type Picked = (Option<PathBuf>, Duration);

/// The built-in folder browser's state.
struct Browser {
    dir: PathBuf,
    dirs: Vec<Entry>,
    notes: usize,
    /// The notes in [dir], each openable on its own.
    files: Vec<(String, PathBuf)>,
}

impl Browser {
    fn at(dir: PathBuf) -> Browser {
        Browser { dirs: browse::list_dirs(&dir), notes: browse::notes_here(&dir), files: browse::list_notes(&dir), dir }
    }
}

/// `ONECOAT_DEBUG=1`: print input and file-dialog events to stderr, for bug reports.
fn debug() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("ONECOAT_DEBUG").is_some_and(|v| !v.is_empty() && v != "0"))
}

fn stamp(p: &Path) -> Option<(SystemTime, u64)> {
    std::fs::metadata(p).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

fn clock() -> String {
    let s = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Local time is not in std; UTC keeps this dependency-free.
    format!("{:02}:{:02}:{:02} UTC", s / 3600 % 24, s / 60 % 60, s % 60)
}

fn color(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, o: Options) -> App {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let changed = Arc::new(AtomicBool::new(false));
        let watch = o.chosen.then(|| Self::watcher(&cc.egui_ctx, &o.root, o.mode, o.poll, &changed));
        let mut app = App {
            lib: if o.chosen { scan(&o.root) } else { Folder { name: String::new(), path: o.root.clone(), color: None, notes: vec![], children: vec![] } },
            folder: o.root.clone(),
            root: o.root.clone(),
            open: None,
            selected: None,
            view: View::new(),
            canvas_rect: Rect::NOTHING,
            changed,
            status: String::new(),
            refreshed: clock(),
            retry_at: None,
            screenshot: o.screenshot.map(|p| (p, 0)),
            screenshot_at: Instant::now() + o.screenshot_delay,
            watch,
            mode: o.mode,
            poll: o.poll,
            recent: Recent::default_file().map(|f| Recent::load(&f)).unwrap_or_default(),
            dialog: None,
            browser: None,
            pdf: crate::pdfwork::PdfWorker::start(cc.egui_ctx.clone()),
            ink_worker: {
                let c = cc.egui_ctx.clone();
                crate::inkwork::InkWorker::start(move || c.request_repaint())
            },
            ink_gen: 0,
            pinch: {
                let c = cc.egui_ctx.clone();
                crate::pinch::listen(cc, move || c.request_repaint()).map(|rx| (rx, crate::pinch::Pinch::default()))
            },
        };
        if o.chosen {
            app.show_root(&cc.egui_ctx, o.open);
        }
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
        self.open_folder_at(ctx, dir, None);
    }

    /// Open the folder a single note is in, showing that note.
    fn open_note(&mut self, ctx: &egui::Context, note: PathBuf) {
        let note = note.canonicalize().unwrap_or(note);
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
        self.watch = Some(Self::watcher(ctx, &dir, self.mode, self.poll, &self.changed));
        self.root = dir.clone();
        self.lib = scan(&dir);
        self.open = None;
        self.selected = None;
        self.status.clear();
        self.refreshed = clock();
        self.view.reset();
        self.show_root(ctx, note);
    }

    /// Pick the folder and note to show in a freshly opened root, and remember the root.
    fn show_root(&mut self, ctx: &egui::Context, open: Option<PathBuf>) {
        self.folder = open
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| first_with_notes(&self.lib).unwrap_or(&self.lib).path.clone());
        let first = open.or_else(|| self.lib.find(&self.folder).and_then(|f| f.notes.first()).map(|n| n.path.clone()));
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
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() || std::env::var_os("ONECOAT_NO_PORTAL").is_some() {
            self.browser = Some(Browser::at(self.root.clone()));
            return;
        }
        if debug() {
            eprintln!("onecoat: asking the desktop for a {} (DBUS_SESSION_BUS_ADDRESS is set)", if note { "note" } else { "folder" });
        }
        let (tx, rx) = channel();
        let start = self.root.clone();
        std::thread::spawn(move || {
            let t = Instant::now();
            let d = rfd::FileDialog::new().set_directory(start);
            let picked = if note {
                d.set_title("Open note (view mode)").add_filter("xnotes note", &["xnote", "XNOTE"]).pick_file()
            } else {
                d.set_title("Open folder (view mode)").pick_folder()
            };
            if debug() {
                eprintln!("onecoat: file dialog returned {picked:?} after {:?}", t.elapsed());
            }
            let _ = tx.send((picked, t.elapsed()));
        });
        self.status = "Waiting for the file dialog…".into();
        self.dialog = Some((rx, note));
    }

    fn select(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.selected.as_ref() != Some(&path) {
            self.view.reset();
        }
        self.selected = Some(path.clone());
        self.load(ctx, &path);
    }

    /// (Re)read the selected note. A file that does not parse while it is being synced keeps the
    /// old picture on screen and is tried again shortly.
    fn load(&mut self, _ctx: &egui::Context, path: &Path) {
        let st = stamp(path);
        match Note::open(path) {
            Ok(note) => {
                let ink = note
                    .pages
                    .iter()
                    .map(|p| p.items.iter().map(|it| if let Item::Stroke(s) = it { Some(ink::ribbon(s)) } else { None }).collect())
                    .collect::<Vec<Vec<Option<ink::Ribbon>>>>();
                let translucent = std::sync::Arc::new(
                    note.pages
                        .iter()
                        .map(|p| p.items.iter().map(|it| matches!(it, Item::Stroke(s) if s.highlighter_alpha.unwrap_or(1.0) * s.rgba[3] as f64 / 255.0 < 0.999)).collect())
                        .collect::<Vec<Vec<bool>>>(),
                );
                let ink_bounds = ink
                    .iter()
                    .map(|p| {
                        p.iter()
                            .map(|r| match r {
                                Some(r) => r.centre.iter().zip(&r.half).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, (c, h)| {
                                    [b[0].min(c[0] - h), b[1].min(c[1] - h), b[2].max(c[0] + h), b[3].max(c[1] + h)]
                                }),
                                None => [0.0; 4],
                            })
                            .collect()
                    })
                    .collect();
                let aa = ink.iter().map(|p| p.iter().map(|_| None).collect()).collect();
                let pdf_key = note.pdf.as_ref().map_or(0, |b| pdf_key(path, b));
                self.ink_gen += 1;
                let ink = std::sync::Arc::new(ink);
                self.open = Some(Shown { path: path.to_path_buf(), stamp: st, note, ink, translucent, ink_px: 0.0, first_gen: self.ink_gen, ink_bounds, aa, textures: HashMap::new(), pdf_key, pdf_tex: HashMap::new(), pdf_asked: HashMap::new(), cov: HashMap::new() });
                self.status.clear();
                self.retry_at = None;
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

    fn refresh(&mut self, ctx: &egui::Context) {
        self.lib = scan(&self.root);
        self.refreshed = clock();
        if self.lib.find(&self.folder).is_none() {
            self.folder = first_with_notes(&self.lib).unwrap_or(&self.lib).path.clone();
        }
        let Some(sel) = self.selected.clone() else { return };
        if !sel.exists() {
            self.open = None;
            self.selected = self.lib.find(&self.folder).and_then(|f| f.notes.first()).map(|n| n.path.clone());
            if let Some(p) = self.selected.clone() {
                self.load(ctx, &p);
            }
            return;
        }
        if self.open.as_ref().is_none_or(|s| s.stamp != stamp(&sel)) {
            self.load(ctx, &sel);
        }
    }
}

fn first_with_notes(f: &Folder) -> Option<&Folder> {
    if !f.notes.is_empty() {
        return Some(f);
    }
    f.children.iter().find_map(first_with_notes)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let frame_start = Instant::now();
        if self.changed.swap(false, Ordering::SeqCst) {
            self.refresh(ctx);
        }
        if let Some(t) = self.retry_at {
            if Instant::now() >= t {
                self.retry_at = None;
                if let Some(p) = self.selected.clone() {
                    self.load(ctx, &p);
                }
            } else {
                ctx.request_repaint_after(t - Instant::now());
            }
        }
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
                    self.browser = Some(Browser::at(self.root.clone()));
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
        // Ctrl+Shift+O first: Ctrl+O would match it too.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::O)) {
            self.ask(true);
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.ask(false);
        }
        // A folder or a note dropped onto the window opens.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if let Some(p) = dropped.into_iter().next() {
            if p.is_dir() { self.open_folder(ctx, p) } else if crate::library::is_note(&p) { self.open_note(ctx, p) } else { self.status = format!("{} is not a folder or an .xnote file", p.display()) }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Q)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.top_bar(ui);
        self.folders(ui);
        self.pages(ui);
        self.canvas(ui);
        self.browser_window(ctx);
        self.screenshot(ctx);
        if debug() {
            let t = ctx.input(|i| i.time);
            let last_cpu = frame.info().cpu_usage.unwrap_or(0.0) * 1000.0;
            eprintln!("onecoat: frame t={t:.3} ui={:.2}ms prev_cpu={last_cpu:.2}ms y={:.1} zoom={:.3}", frame_start.elapsed().as_secs_f64() * 1000.0, self.view.offset[1], self.view.zoom);
        }
    }
}

impl App {
    fn top_bar(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::top("top").exact_size(40.0).frame(egui::Frame::new().fill(Color32::from_rgb(0xf3, 0xf2, 0xf1)).inner_margin(egui::Margin::symmetric(12, 6))).show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(egui::RichText::new("OneCoat Viewer").strong().color(ACCENT).size(15.0));
                ui.add_space(6.0);
                ui.menu_button("File", |ui| {
                    if ui.button("Open folder (view mode)…    Ctrl+O").clicked() {
                        ui.close();
                        self.ask(false);
                    }
                    if ui.button("Open note (view mode)…    Ctrl+Shift+O").clicked() {
                        ui.close();
                        self.ask(true);
                    }
                    if ui.button("Browse folders and notes…").on_hover_text("The built-in browser (works without a desktop file dialog, e.g. in Docker)").clicked() {
                        ui.close();
                        self.browser = Some(Browser::at(self.root.clone()));
                    }
                    let recent: Vec<PathBuf> = self.recent.folders.iter().filter(|f| f.is_dir() && **f != self.root).cloned().collect();
                    ui.add_enabled_ui(!recent.is_empty(), |ui| {
                        ui.menu_button("Open recent", |ui| {
                            for f in recent {
                                if ui.button(f.display().to_string()).clicked() {
                                    ui.close();
                                    self.open_folder(ctx, f);
                                }
                            }
                        });
                    });
                    ui.separator();
                    if ui.button("Quit    Ctrl+Q").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(" View mode ").background_color(Color32::from_rgb(0xf1, 0xe6, 0xf7)).color(ACCENT).size(12.0))
                    .on_hover_text("Read-only: notes are shown, never changed");
                ui.add_space(8.0);
                if self.watch.is_some() {
                    ui.label(egui::RichText::new(self.root.display().to_string()).color(Color32::from_gray(96)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    match &self.watch {
                        Some(w) => {
                            let live = if w.events { "Live" } else { "Live (polling)" };
                            ui.label(egui::RichText::new(format!("{live} · updated {}", self.refreshed)).color(Color32::from_rgb(16, 124, 16)));
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.0, Color32::from_rgb(16, 160, 16));
                        }
                        None => {
                            ui.label(egui::RichText::new("No folder open").color(Color32::from_gray(110)));
                        }
                    }
                    ui.add_space(16.0);
                    let mid = [self.canvas_rect.width() / 2.0, self.canvas_rect.height() / 2.0];
                    if ui.button("+").on_hover_text("Zoom in (Ctrl +, Ctrl+wheel, pinch)").clicked() {
                        self.view.zoom_at(1.25, mid);
                    }
                    if ui.button(format!("{:.0} %", self.view.zoom * 100.0)).on_hover_text("Back to 100 % (Ctrl 0)").clicked() {
                        self.view.zoom_at(1.0 / self.view.zoom, mid);
                    }
                    if ui.button("−").on_hover_text("Zoom out (Ctrl −)").clicked() {
                        self.view.zoom_at(0.8, mid);
                    }
                });
            });
        });
    }

    fn folders(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        egui::Panel::left("folders").default_size(230.0).frame(egui::Frame::new().fill(Color32::from_rgb(0xe9, 0xe8, 0xe7))).show(root, |ui| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("   Folders").strong().size(15.0));
            ui.add_space(4.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut rows = Vec::new();
                flatten(&self.lib, 0, &mut rows);
                let mut picked: Option<(PathBuf, Option<PathBuf>)> = None;
                for (depth, f) in rows {
                    let sel = f.path == self.folder;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
                    if sel {
                        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xf8, 0xf7, 0xf6));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(12));
                    }
                    let bar = f.color.map(color).unwrap_or(Color32::from_gray(180));
                    ui.painter().rect_filled(Rect::from_min_size(rect.min + Vec2::new(0.0, 6.0), Vec2::new(4.0, 20.0)), 2.0, bar);
                    let label = format!("{}  ({})", if depth == 0 { "All notes" } else { &f.name }, f.count());
                    ui.painter().text(
                        rect.left_center() + Vec2::new(14.0 + 14.0 * depth.saturating_sub(1) as f32, 0.0),
                        egui::Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(14.0),
                        if sel { Color32::BLACK } else { Color32::from_gray(50) },
                    );
                    if resp.clicked() {
                        picked = Some((f.path.clone(), f.notes.first().map(|n| n.path.clone())));
                    }
                }
                if let Some((folder, note)) = picked {
                    self.folder = folder;
                    if let Some(n) = note {
                        self.select(ctx, n);
                    }
                }
            });
        });
    }

    fn pages(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        let notes = self.lib.find(&self.folder).map(|f| f.notes.clone()).unwrap_or_default();
        egui::Panel::left("pages").default_size(220.0 + 96.0) // one inch (96 points) wider than before
           .frame(egui::Frame::new().fill(Color32::from_rgb(0xf8, 0xf7, 0xf6))).show(root, |ui| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("   Pages").strong().size(15.0));
            ui.add_space(4.0);
            if notes.is_empty() {
                ui.label(egui::RichText::new("   No notes in this folder").color(Color32::from_gray(110)));
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for n in notes {
                    let sel = self.selected.as_ref() == Some(&n.path);
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
                    if sel {
                        ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xde, 0xdc, 0xda));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(12));
                    }
                    ui.painter().text(rect.left_center() + Vec2::new(14.0, 0.0), egui::Align2::LEFT_CENTER, &n.title, FontId::proportional(14.0), Color32::from_gray(30));
                    if resp.on_hover_text(n.path.display().to_string()).clicked() {
                        self.select(ctx, n.path.clone());
                    }
                }
            });
        });
    }

    fn canvas(&mut self, root: &mut egui::Ui) {
        let status = self.status.clone();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(0xe6, 0xe6, 0xe6))).show(root, |ui| {
            if !status.is_empty() {
                ui.label(egui::RichText::new(format!("  {status}")).color(Color32::from_rgb(0xa4, 0x26, 0x2c)));
            }
            let Some(shown) = self.open.as_mut() else {
                ui.centered_and_justified(|ui| ui.label(egui::RichText::new(if self.watch.is_none() { "Choose a folder with your notes: File → Open folder (view mode), or Ctrl+O." } else if self.lib.count() == 0 { "No .xnote files in this folder yet.\nThis view updates as soon as one arrives." } else { "Pick a page on the left." }).size(16.0).color(Color32::from_gray(90))));
                return;
            };
            // Everything on the canvas scales with the zoom, so zooming about a point is exact.
            let z = self.view.zoom;
            let s = BASE * z;
            let ppp = ui.ctx().pixels_per_point();
            let (header, margin, gap) = (96.0 * z, 40.0 * z, PAGE_GAP * z);
            let cw = shown.note.pages.iter().map(|p| (p.width + p.insets[0] + p.insets[2]) as f32).fold(0.0, f32::max) * s + 2.0 * margin;
            let ch = header + shown.note.pages.iter().map(|p| (p.height + p.insets[1] + p.insets[3]) as f32 * s + gap).sum::<f32>() + 40.0 * z;
            let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
            let area = resp.rect;
            self.canvas_rect = area;
            {
                // Input: wheel and touchpad scroll, Ctrl+wheel and pinch zoom about the pointer,
                // dragging with a fling, and the page keys.
                let now = ui.input(|i| i.time);
                let view = &mut self.view;
                if resp.hovered() || resp.dragged() {
                    let pointer = resp.hover_pos().map_or([area.width() / 2.0, area.height() / 2.0], |p| [p.x - area.min.x, p.y - area.min.y]);
                    let zd = ui.input(|i| i.zoom_delta());
                    if zd != 1.0 {
                        view.zoom_at(zd, pointer);
                    }
                    if let Some((rx, pinch)) = &mut self.pinch {
                        for e in rx.try_iter() {
                            if let Some(f) = pinch.feed(e) {
                                view.zoom_at(f, pointer);
                            }
                        }
                    }
                    let wheels: Vec<(egui::MouseWheelUnit, Vec2, egui::Modifiers)> = ui.input(|i| {
                        i.events.iter().filter_map(|e| match e { egui::Event::MouseWheel { unit, delta, modifiers, .. } => Some((*unit, *delta, *modifiers)), _ => None }).collect()
                    });
                    for (unit, d, m) in wheels {
                        if m.command || m.ctrl {
                            continue; // zoom, handled above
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
                if let Some((rx, pinch)) = &mut self.pinch {
                    // A pinch over the side panels follows along but does not zoom the page.
                    for e in rx.try_iter() {
                        let _ = pinch.feed(e);
                    }
                }
                if resp.dragged_by(egui::PointerButton::Primary) || resp.dragged_by(egui::PointerButton::Middle) {
                    let d = resp.drag_delta();
                    view.drag([d.x, d.y], now);
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                if resp.drag_stopped() {
                    view.release(now);
                }
                let mid = [area.width() / 2.0, area.height() / 2.0];
                ui.input_mut(|i| {
                    use egui::{Key, Modifiers as M};
                    if i.consume_key(M::NONE, Key::PageDown) || i.consume_key(M::NONE, Key::Space) { view.page(1.0) }
                    if i.consume_key(M::NONE, Key::PageUp) || i.consume_key(M::SHIFT, Key::Space) { view.page(-1.0) }
                    if i.consume_key(M::NONE, Key::ArrowDown) { view.scroll_lines([0.0, 0.5]) }
                    if i.consume_key(M::NONE, Key::ArrowUp) { view.scroll_lines([0.0, -0.5]) }
                    if i.consume_key(M::NONE, Key::ArrowRight) { view.scroll_lines([0.5, 0.0]) }
                    if i.consume_key(M::NONE, Key::ArrowLeft) { view.scroll_lines([-0.5, 0.0]) }
                    if i.consume_key(M::NONE, Key::Home) || i.consume_key(M::COMMAND, Key::Home) { view.to_start() }
                    if i.consume_key(M::NONE, Key::End) || i.consume_key(M::COMMAND, Key::End) { view.to_end() }
                    if i.consume_key(M::COMMAND, Key::Plus) || i.consume_key(M::COMMAND, Key::Equals) { view.zoom_at(1.25, mid) }
                    if i.consume_key(M::COMMAND, Key::Minus) { view.zoom_at(0.8, mid) }
                    if i.consume_key(M::COMMAND, Key::Num0) { view.zoom_at(1.0 / view.zoom, mid) }
                });
                if view.step(now, [cw, ch], [area.width(), area.height()]) {
                    ui.ctx().request_repaint();
                }
            }
            let painter = painter.with_clip_rect(area);
            let off = self.view.offset;
            let x0 = area.min.x + ((area.width() - cw) / 2.0).max(0.0) - off[0];
            let origin = Pos2::new(x0 + margin, area.min.y - off[1]);
            // Title and date, the way OneNote heads a page.
            {
                let title = shown.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                painter.text(origin + Vec2::new(0.0, 22.0 * z), egui::Align2::LEFT_TOP, title, FontId::proportional(26.0 * z), Color32::from_gray(40));
                painter.line_segment([origin + Vec2::new(0.0, 60.0 * z), origin + Vec2::new(420.0 * z, 60.0 * z)], Stroke::new(1.0, Color32::from_gray(190)));
                if let Some(c) = &shown.note.created {
                    painter.text(origin + Vec2::new(0.0, 66.0 * z), egui::Align2::LEFT_TOP, c.replace('T', "  ").trim_end_matches('Z'), FontId::proportional(12.0 * z), Color32::from_gray(100));
                }
            }
            {
                let clip = area;
                let mut y = origin.y + header;
                // Stroke shapes: ask for them when the note or the zoom step changes, nearest pages
                // first; collect what the worker has finished.
                let px = quarter_octave(1.0 / (s * ppp));
                if shown.ink_px != px {
                    shown.ink_px = px;
                    self.ink_gen += 1;
                    let mut tops = Vec::with_capacity(shown.note.pages.len());
                    let mut yy = origin.y + header;
                    for p in &shown.note.pages {
                        let h = (p.height + p.insets[1] + p.insets[3]) as f32 * s;
                        tops.push((yy + h / 2.0 - area.center().y).abs());
                        yy += h + gap;
                    }
                    let mut pages: Vec<usize> = (0..shown.note.pages.len()).collect();
                    pages.sort_by(|a, b| tops[*a].total_cmp(&tops[*b]));
                    let order = pages.into_iter().flat_map(|p| (0..shown.ink[p].len()).map(move |i| (p, i))).filter(|(p, i)| shown.ink[*p][*i].is_some()).collect();
                    self.ink_worker.submit(crate::inkwork::Job { gen: self.ink_gen, px, ribbons: shown.ink.clone(), translucent: shown.translucent.clone(), order });
                }
                for d in self.ink_worker.finished() {
                    if d.gen < shown.first_gen || d.page >= shown.aa.len() || d.item >= shown.aa[d.page].len() {
                        continue; // made for a note shown before
                    }
                    match d.built {
                        crate::inkwork::Built::Mesh(m) => shown.aa[d.page][d.item] = Some((d.px, m)),
                        crate::inkwork::Built::Coverage(c) => {
                            let pixels: Vec<Color32> = c.alpha.iter().map(|&a| Color32::from_rgba_premultiplied(a, a, a, a)).collect();
                            let tex = ui.ctx().load_texture(format!("ink-{}-{}", d.page, d.item), egui::ColorImage::new([c.width, c.height], pixels), egui::TextureOptions::LINEAR);
                            let area = Rect::from_min_size(Pos2::new(c.x0, c.y0), Vec2::new(c.width as f32 * c.px, c.height as f32 * c.px));
                            shown.cov.insert((d.page, d.item), Some((d.px, tex, area)));
                        }
                    }
                }
                // PDF pages done since the last frame become textures.
                for done in self.pdf.finished() {
                    if done.key == shown.pdf_key {
                        let ci = egui::ColorImage::from_rgba_premultiplied([done.width, done.height], &done.rgba);
                        let tex = ui.ctx().load_texture(format!("pdf-{}-{}", done.key, done.page), ci, egui::TextureOptions::LINEAR);
                        shown.pdf_tex.insert(done.page, (done.width, tex));
                    }
                }
                for (pi, page) in shown.note.pages.iter().enumerate() {
                    // The paper (the page and its margins) and, inside it, the page's own content box,
                    // where its content and its PDF page are (PageMargins.kt: margins add paper outside).
                    let [ml, mt, mr, mb] = page.insets.map(|v| v as f32);
                    let paper = Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new((page.width as f32 + ml + mr) * s, (page.height as f32 + mt + mb) * s));
                    let rect = Rect::from_min_size(paper.min + Vec2::new(ml * s, mt * s), Vec2::new(page.width as f32 * s, page.height as f32 * s));
                    y += paper.height() + gap;
                    if !paper.intersects(clip) {
                        continue;
                    }
                    painter.rect_filled(paper.translate(Vec2::new(2.0, 3.0)), 2.0, Color32::from_black_alpha(30));
                    painter.rect_filled(paper, 0.0, page.style.page_color.map(color).unwrap_or(Color32::WHITE));
                    ruling(&painter, paper, s, &page.style, clip);
                    if let (Some(pdf_page), Some(bytes)) = (page.pdf_page, &shown.note.pdf) {
                        let (sw, sh) = page.source_size();
                        // Pixel width wanted: the page as shown, in quarter-octave steps so small zoom
                        // changes reuse the render, and at most ~16 megapixels.
                        let want = (sw as f32 * s * ppp).max(16.0);
                        let step = 2f32.powf((want.log2() * 4.0).round() / 4.0);
                        let cap = (16_000_000.0 * sw as f32 / sh as f32).sqrt();
                        let wpx = step.min(cap).round() as usize;
                        let hpx = ((wpx as f64) * sh / sw).round().max(1.0) as usize;
                        if shown.pdf_tex.get(&pi).map(|t| t.0) != Some(wpx) && shown.pdf_asked.get(&pi) != Some(&wpx) {
                            shown.pdf_asked.insert(pi, wpx);
                            self.pdf.ask(crate::pdfwork::Job { key: shown.pdf_key, bytes: bytes.clone(), note_page: pi, pdf_page, turn: page.pdf_turn, width: wpx, height: hpx });
                        }
                        match shown.pdf_tex.get(&pi) {
                            Some((_, tex)) => {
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
                    let at = |p: [f64; 2]| Pos2::new(rect.min.x + p[0] as f32 * s, rect.min.y + p[1] as f32 * s);
                    let page_painter = painter.with_clip_rect(paper.intersect(clip));
                    for (ii, item) in page.items.iter().enumerate() {
                        match item {
                            Item::Stroke(st) => {
                                let b = shown.ink_bounds[pi][ii];
                                let on_screen = Rect::from_min_max(Pos2::new(rect.min.x + b[0] * s, rect.min.y + b[1] * s), Pos2::new(rect.min.x + b[2] * s, rect.min.y + b[3] * s));
                                if !on_screen.intersects(clip) {
                                    continue; // off screen: nothing to draw
                                }
                                let Some(rib) = &shown.ink[pi][ii] else { continue };
                                let alpha = st.highlighter_alpha.unwrap_or(1.0) as f32 * st.rgba[3] as f32 / 255.0;
                                let to_screen = |p: [f32; 2]| Pos2::new(rect.min.x + p[0] * s, rect.min.y + p[1] * s);
                                if shown.translucent[pi][ii] {
                                    // Translucent ink: its union coverage drawn once, so a stroke
                                    // crossing itself stays one even layer.
                                    if let Some(Some((_, tex, area))) = shown.cov.get(&(pi, ii)) {
                                        let tint = Color32::from_rgba_unmultiplied(st.rgba[0], st.rgba[1], st.rgba[2], (alpha * 255.0).round() as u8);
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
                                let font = if t.face == "mono" { FontId::monospace(size) } else { FontId::proportional(size) };
                                let galley = page_painter.layout(t.text.clone(), font, color(t.rgba), t.width as f32 * s);
                                page_painter.galley(at([t.x, t.y]), galley, color(t.rgba));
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
                                let r = Rect::from_min_size(at([img.rect[0], img.rect[1]]), Vec2::new(img.rect[2] as f32 * s, img.rect[3] as f32 * s));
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
                }
            }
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
        });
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
        let places = browse::places(home.as_deref(), &[PathBuf::from("/notes")]);
        let r = egui::Modal::new(egui::Id::unique("open-folder")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.set_max_width(560.0);
            ui.heading("Open folder or note (view mode)");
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
                    let resp = ui.selectable_label(false, egui::RichText::new(format!("{title}    · note")).color(ACCENT)).on_hover_text("Open this note");
                    if resp.clicked() {
                        open_one = Some(path.clone());
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("{} note{} directly in this folder (subfolders are included when opened)", b.notes, if b.notes == 1 { "" } else { "s" }));
            });
            ui.horizontal(|ui| {
                if ui.button(egui::RichText::new("Open this folder").strong()).clicked() {
                    open = Some(b.dir.clone());
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if let Some(d) = go {
            *b = Browser::at(d);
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
            self.open_note(ctx, n);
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

fn flatten<'a>(f: &'a Folder, depth: usize, out: &mut Vec<(usize, &'a Folder)>) {
    out.push((depth, f));
    for c in &f.children {
        flatten(c, depth + 1, out);
    }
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

/// A cheap fingerprint of a note's PDF: its path, length and a sample of its bytes.
fn pdf_key(path: &Path, bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    bytes.len().hash(&mut h);
    for chunk in bytes.chunks(4096).step_by(16) {
        chunk[..chunk.len().min(64)].hash(&mut h);
    }
    h.finish().max(1)
}

/// [v] rounded to the nearest quarter octave (steps of 2^(1/4) ≈ 19 %).
fn quarter_octave(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 { 2f32.powf((v.log2() * 4.0).round() / 4.0) } else { 1.0 }
}
