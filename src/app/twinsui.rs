//! Twins in the vault (INTENTIONS 81): one note that came back in two places, merged into one
//! where the last move put it; asked about when it is not clear. The rules live in
//! `crate::sync::twins`.

use super::*;
use crate::sync::twins::{self, Env, Kept, Verdict};

/// Two files the user is asked about: one note, or a copy made on purpose?
pub(super) struct TwinAsk {
    a: PathBuf,
    b: PathBuf,
}

/// Run [f] with what this machine knows about the files (histories, arrival and change times).
fn with_env<R>(f: impl FnOnce(&Env) -> R) -> R {
    let now = crate::sync::history::now_ms();
    let arrived = |p: &Path| crate::platform::arrived_ms(p).unwrap_or(0);
    let settled = |p: &Path| {
        std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| twins::settled(d.as_millis() as u64, now))
    };
    let env = Env { history_dir: Box::new(History::folder_for), arrived: &arrived, settled: &settled };
    f(&env)
}

/// Every note in [f] and below.
fn note_refs(f: &Folder, out: &mut Vec<crate::library::NoteRef>) {
    out.extend(f.notes.iter().cloned());
    for c in &f.children {
        note_refs(c, out);
    }
}

impl App {
    /// After the vault was read: merge the twins whose case is clear, ask about one that is not.
    /// Only with smart sync; manual saving never merges.
    pub(super) fn find_twins(&mut self) {
        if !self.settings.smart_sync || self.busy() {
            return;
        }
        let mut notes = vec![];
        note_refs(&self.lib, &mut notes);
        let (waiting, found) = with_env(|env| (twins::waiting(&notes, env), twins::scan(&notes, env, &self.twins_kept)));
        if waiting {
            // Looked at again once the file has stopped arriving.
            let later = Instant::now() + Duration::from_millis(twins::SETTLE_MS + 500);
            self.retry_at = Some(self.retry_at.map_or(later, |t| t.min(later)));
        }
        let mut merged = false;
        for v in found {
            match v {
                Verdict::Merge { keep, drop } => merged |= self.merge_twin(&keep, &drop),
                Verdict::Ask { a, b } => {
                    if self.twin_ask.is_none() && !self.twins_later.contains(&a, &b) {
                        self.twin_ask = Some(TwinAsk { a, b });
                    }
                }
                Verdict::Leave => {}
            }
        }
        if merged {
            self.lib = scan(&self.root);
        }
    }

    /// Merge [drop] into [keep]. The open note, when it is one of them, is saved first and shown
    /// again from [keep].
    fn merge_twin(&mut self, keep: &Path, drop: &Path) -> bool {
        let involved = |p: &Path| p == keep || p == drop;
        if self.open.as_ref().is_some_and(|s| involved(&s.path)) {
            self.save_now();
            if self.open.as_ref().is_some_and(|s| s.session.dirty()) {
                return false;
            }
            self.open = None;
        }
        self.kept.retain(|k| !involved(&k.path));
        match with_env(|env| twins::resolve(keep, drop, env)) {
            Ok(r) => {
                if self.selected.as_deref().is_some_and(involved) {
                    self.selected = Some(keep.to_path_buf());
                    self.folder = keep.parent().map(Path::to_path_buf).unwrap_or_else(|| self.folder.clone());
                }
                let name = keep.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let folder = self.place_name(keep);
                let mut text = self
                    .trs(
                        format!("\"{name}\" came back twice: it was moved and changed on two devices. The two are merged into one, in {folder}. The other copy is kept in the history."),
                        format!("\"{name}\" war zweimal da: auf zwei Geräten verschoben und geändert. Beide sind zu einer Notiz zusammengeführt, in {folder}. Die andere Kopie liegt im Verlauf."),
                    )
                    .to_string();
                if r.conflicts > 0 {
                    text += &self.trs(format!(" {} parts both changed are on the page twice.", r.conflicts), format!(" {} Stellen, die beide geändert haben, stehen doppelt auf der Seite.", r.conflicts)).to_string();
                }
                self.tell(text, keep.parent().map(Path::to_path_buf));
                self.count("twins_merged", false);
                true
            }
            Err(e) => {
                self.status = format!("\"{}\" is in two places and could not be merged: {e}", keep.file_stem().unwrap_or_default().to_string_lossy());
                // Not tried again until OneCoat starts anew.
                self.twins_later.add(keep, drop);
                false
            }
        }
    }

    /// [en] or [de], in the user's language, for texts made at run time.
    fn trs(&self, en: String, de: String) -> String {
        if self.settings.language == crate::when::Language::German {
            de
        } else {
            en
        }
    }

    /// Where [p] is, as the user reads it: its folder inside the vault.
    fn place_name(&self, p: &Path) -> String {
        let dir = p.parent().unwrap_or(p);
        match dir.strip_prefix(&self.root) {
            Ok(r) if r.as_os_str().is_empty() => self.tr("the vault's top level", "der obersten Ebene").to_string(),
            Ok(r) => format!("\"{}\"", r.display()),
            Err(_) => format!("\"{}\"", dir.display()),
        }
    }

    /// The question about two files that may be one note.
    pub(super) fn twin_window(&mut self, ctx: &egui::Context) {
        let Some(ask) = self.twin_ask.as_ref() else { return };
        let (a, b) = (ask.a.clone(), ask.b.clone());
        if !a.exists() || !b.exists() {
            self.twin_ask = None;
            return;
        }
        let name = a.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let (pa, pb) = (self.place_name(&a), self.place_name(&b));
        let mut choice = None;
        let mut open = true;
        egui::Window::new(self.tr("Same note in two places", "Dieselbe Notiz an zwei Orten"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label(self.trs(
                    format!("\"{name}\" is in {pa} and in {pb}. Both started as the same note and both were changed since. Was it moved on one device and changed on another, or is it a copy made on purpose?"),
                    format!("\"{name}\" liegt in {pa} und in {pb}. Beide waren dieselbe Notiz, und beide wurden seitdem geändert. Wurde sie auf einem Gerät verschoben und auf einem anderen geändert, oder ist es eine gewollte Kopie?"),
                ));
                ui.add_space(8.0);
                if ui.button(self.trs(format!("Merge, keep it in {pa}"), format!("Zusammenführen, in {pa} behalten"))).clicked() {
                    choice = Some(Some((a.clone(), b.clone())));
                }
                if ui.button(self.trs(format!("Merge, keep it in {pb}"), format!("Zusammenführen, in {pb} behalten"))).clicked() {
                    choice = Some(Some((b.clone(), a.clone())));
                }
                if ui.button(self.tr("Keep both (a copy on purpose)", "Beide behalten (gewollte Kopie)")).clicked() {
                    choice = Some(None);
                }
            });
        match choice {
            Some(Some((keep, drop))) => {
                self.twin_ask = None;
                if self.merge_twin(&keep, &drop) {
                    self.lib = scan(&self.root);
                    if self.open.is_none() {
                        if let Some(p) = self.selected.clone() {
                            self.load(ctx, &p);
                        }
                    }
                }
            }
            Some(None) => {
                self.twin_ask = None;
                self.twins_kept.add(&a, &b);
                self.twins_kept.save();
            }
            None if !open => {
                // Closed: asked again the next time OneCoat starts.
                self.twin_ask = None;
                self.twins_later.add(&a, &b);
            }
            None => {}
        }
    }
}

/// Kept apart for this run only.
pub(super) type Later = Kept;
