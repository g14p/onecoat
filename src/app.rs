// SPDX-License-Identifier: GPL-3.0-or-later
//! The window: folders and pages on the left, the open note on the right, refreshed whenever the
//! folder changes on disk.

use crate::browse::{self, Entry};
use crate::ink;
use crate::recent::Recent;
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
struct Shown {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    note: Note,
    /// Per page, per item: the ink triangles in content px (empty for non-ink items).
    ink: Vec<Vec<Vec<[f32; 2]>>>,
    /// Per page, per item: the ink's bounding box `[x0, y0, x1, y1]` in content px, so strokes
    /// outside the visible area are skipped while drawing.
    ink_bounds: Vec<Vec<[f32; 4]>>,
    textures: HashMap<String, Option<egui::TextureHandle>>,
}

pub struct App {
    root: PathBuf,
    lib: Folder,
    folder: PathBuf,
    open: Option<Shown>,
    selected: Option<PathBuf>,
    zoom: f32,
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
    /// The system folder dialog, while it is open on its own thread.
    dialog: Option<Receiver<Option<PathBuf>>>,
    /// The built-in folder browser, while it is open.
    browser: Option<Browser>,
}

/// The built-in folder browser's state.
struct Browser {
    dir: PathBuf,
    dirs: Vec<Entry>,
    notes: usize,
}

impl Browser {
    fn at(dir: PathBuf) -> Browser {
        Browser { dirs: browse::list_dirs(&dir), notes: browse::notes_here(&dir), dir }
    }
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
        let changed = Arc::new(AtomicBool::new(false));
        let watch = o.chosen.then(|| Self::watcher(&cc.egui_ctx, &o.root, o.mode, o.poll, &changed));
        let mut app = App {
            lib: if o.chosen { scan(&o.root) } else { Folder { name: String::new(), path: o.root.clone(), color: None, notes: vec![], children: vec![] } },
            folder: o.root.clone(),
            root: o.root.clone(),
            open: None,
            selected: None,
            zoom: 1.0,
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
        self.show_root(ctx, None);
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

    /// The desktop's own folder dialog (xdg-desktop-portal), on a thread so the window keeps
    /// drawing. Without a session bus there is no portal to ask: use the built-in browser.
    fn ask_for_folder(&mut self) {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() || std::env::var_os("ONECOAT_NO_PORTAL").is_some() {
            self.browser = Some(Browser::at(self.root.clone()));
            return;
        }
        let (tx, rx) = channel();
        let start = self.root.clone();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new().set_title("Open folder (view mode)").set_directory(start).pick_folder();
            let _ = tx.send(picked);
        });
        self.dialog = Some(rx);
    }

    fn select(&mut self, ctx: &egui::Context, path: PathBuf) {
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
                    .map(|p| p.items.iter().map(|it| if let Item::Stroke(s) = it { ink::mesh(&ink::ribbon(s)) } else { vec![] }).collect())
                    .collect::<Vec<Vec<Vec<[f32; 2]>>>>();
                let ink_bounds = ink
                    .iter()
                    .map(|p| {
                        p.iter()
                            .map(|t| t.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| [b[0].min(v[0]), b[1].min(v[1]), b[2].max(v[0]), b[3].max(v[1])]))
                            .collect()
                    })
                    .collect();
                self.open = Some(Shown { path: path.to_path_buf(), stamp: st, note, ink, ink_bounds, textures: HashMap::new() });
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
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
        if let Some(rx) = &self.dialog {
            match rx.try_recv() {
                Ok(Some(dir)) => {
                    self.dialog = None;
                    self.open_folder(ctx, dir);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => self.dialog = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            }
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.ask_for_folder();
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
                        self.ask_for_folder();
                    }
                    if ui.button("Browse folders…").on_hover_text("The built-in folder browser (works without a desktop file dialog, e.g. in Docker)").clicked() {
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
                    if ui.button("+").on_hover_text("Zoom in (Ctrl +)").clicked() {
                        self.zoom = (self.zoom * 1.1).min(4.0);
                    }
                    if ui.button(format!("{:.0} %", self.zoom * 100.0)).on_hover_text("Back to 100 %").clicked() {
                        self.zoom = 1.0;
                    }
                    if ui.button("−").on_hover_text("Zoom out (Ctrl −)").clicked() {
                        self.zoom = (self.zoom / 1.1).max(0.2);
                    }
                });
            });
        });
        let z = ctx.input(|i| i.zoom_delta());
        if z != 1.0 {
            self.zoom = (self.zoom * z).clamp(0.2, 4.0);
        }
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
        egui::Panel::left("pages").default_size(220.0).frame(egui::Frame::new().fill(Color32::from_rgb(0xf8, 0xf7, 0xf6))).show(root, |ui| {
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
            let s = BASE * self.zoom;
            let header = 96.0;
            let w = shown.note.pages.iter().map(|p| p.width as f32).fold(0.0, f32::max) * s + 80.0;
            let h = header + shown.note.pages.iter().map(|p| p.height as f32 * s + PAGE_GAP).sum::<f32>() + 40.0;
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                let (resp, painter) = ui.allocate_painter(Vec2::new(w.max(ui.available_width()), h), Sense::hover());
                let origin = resp.rect.min + Vec2::new(40.0, 0.0);
                // Title and date, the way OneNote heads a page.
                let title = shown.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                painter.text(origin + Vec2::new(0.0, 22.0), egui::Align2::LEFT_TOP, title, FontId::proportional(26.0), Color32::from_gray(40));
                painter.line_segment([origin + Vec2::new(0.0, 60.0), origin + Vec2::new(420.0, 60.0)], Stroke::new(1.0, Color32::from_gray(190)));
                if let Some(c) = &shown.note.created {
                    painter.text(origin + Vec2::new(0.0, 66.0), egui::Align2::LEFT_TOP, c.replace('T', "  ").trim_end_matches('Z'), FontId::proportional(12.0), Color32::from_gray(100));
                }
                let clip = painter.clip_rect();
                let mut y = origin.y + header;
                for (pi, page) in shown.note.pages.iter().enumerate() {
                    let rect = Rect::from_min_size(Pos2::new(origin.x, y), Vec2::new(page.width as f32 * s, page.height as f32 * s));
                    y += rect.height() + PAGE_GAP;
                    if !rect.intersects(clip) {
                        continue;
                    }
                    painter.rect_filled(rect.translate(Vec2::new(2.0, 3.0)), 2.0, Color32::from_black_alpha(30));
                    painter.rect_filled(rect, 0.0, page.style.page_color.map(color).unwrap_or(Color32::WHITE));
                    ruling(&painter, rect, s, &page.style, clip);
                    let at = |p: [f64; 2]| Pos2::new(rect.min.x + p[0] as f32 * s, rect.min.y + p[1] as f32 * s);
                    let page_painter = painter.with_clip_rect(rect.intersect(clip));
                    for (ii, item) in page.items.iter().enumerate() {
                        match item {
                            Item::Stroke(st) => {
                                let b = shown.ink_bounds[pi][ii];
                                let on_screen = Rect::from_min_max(Pos2::new(rect.min.x + b[0] * s, rect.min.y + b[1] * s), Pos2::new(rect.min.x + b[2] * s, rect.min.y + b[3] * s));
                                if !on_screen.intersects(clip) {
                                    continue; // off screen: nothing to draw
                                }
                                let tris = &shown.ink[pi][ii];
                                let alpha = st.highlighter_alpha.unwrap_or(1.0) as f32 * st.rgba[3] as f32 / 255.0;
                                let c = Color32::from_rgba_unmultiplied(st.rgba[0], st.rgba[1], st.rgba[2], (alpha * 255.0) as u8);
                                let mut mesh = Mesh::default();
                                for t in tris {
                                    let i = mesh.vertices.len() as u32;
                                    mesh.colored_vertex(Pos2::new(rect.min.x + t[0] * s, rect.min.y + t[1] * s), c);
                                    mesh.indices.push(i);
                                }
                                page_painter.add(Shape::mesh(mesh));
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
            });
        });
    }

    /// The built-in folder browser: places, the current folder's subfolders with their note
    /// counts, and Open.
    fn browser_window(&mut self, ctx: &egui::Context) {
        let Some(b) = self.browser.as_mut() else { return };
        let mut go: Option<PathBuf> = None;
        let mut open: Option<PathBuf> = None;
        let mut cancel = false;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let places = browse::places(home.as_deref(), &[PathBuf::from("/notes")]);
        let r = egui::Modal::new(egui::Id::unique("open-folder")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.set_max_width(560.0);
            ui.heading("Open folder (view mode)");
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
                if b.dirs.is_empty() {
                    ui.label(egui::RichText::new("No subfolders").color(Color32::from_gray(120)));
                }
                for e in &b.dirs {
                    let label = if e.notes > 0 { format!("{}    {} note{}", e.name, e.notes, if e.notes == 1 { "" } else { "s" }) } else { e.name.clone() };
                    let text = egui::RichText::new(label).color(if e.notes > 0 { Color32::BLACK } else { Color32::from_gray(90) });
                    let resp = ui.selectable_label(false, text);
                    if resp.clicked() {
                        go = Some(e.path.clone());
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
