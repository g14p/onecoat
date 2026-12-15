// SPDX-License-Identifier: GPL-3.0-or-later
//! Renaming notes and folders in the library, as xnotes does it (Editor.renameDocument,
//! moveItemColor): the file or folder gets the new name and its colour tag in the parent folder's
//! `.xnote/colors.json` moves to the new name.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// [raw] trimmed, if it can name a file: not empty, no path separators or NUL, not hidden.
fn clean(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("the name is empty".into());
    }
    if name.contains(['/', '\\', '\0']) {
        return Err("a name cannot contain / or \\".into());
    }
    if name.starts_with('.') {
        return Err("a name cannot start with a dot (that would hide it)".into());
    }
    Ok(name.to_string())
}

/// Rename the note at [path] to [title], keeping its kind (`.xnote` or `.xcanvas` is added unless
/// typed). Returns the new path.
pub fn rename_note(path: &Path, title: &str) -> Result<PathBuf, String> {
    let name = clean(title)?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("xnote");
    let file = if name.to_ascii_lowercase().ends_with(&format!(".{}", ext.to_ascii_lowercase())) { name } else { format!("{name}.{ext}") };
    rename(path, &file)
}

/// Rename the folder at [path] to [name]. Returns the new path.
pub fn rename_folder(path: &Path, name: &str) -> Result<PathBuf, String> {
    let name = clean(name)?;
    if !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    rename(path, &name)
}

fn rename(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let parent = path.parent().ok_or("this cannot be renamed")?;
    let old_name = path.file_name().ok_or("this cannot be renamed")?.to_string_lossy().into_owned();
    let target = parent.join(new_name);
    if old_name == new_name {
        return Ok(target);
    }
    // Something else already has that name: refuse, unless it is this very item spelled with
    // other capitals (on a case-insensitive file system it reports as existing).
    let same_item = old_name.to_lowercase() == new_name.to_lowercase();
    if target.exists() && !same_item {
        return Err(format!("\"{new_name}\" already exists here"));
    }
    let histories = histories_of(path);
    if same_item {
        // Through a temporary name, so case-insensitive file systems take the new capitals.
        let tmp = parent.join(format!(".{old_name}.~renaming"));
        std::fs::rename(path, &tmp).map_err(|e| format!("cannot rename: {e}"))?;
        std::fs::rename(&tmp, &target).map_err(|e| format!("cannot rename: {e}"))?;
    } else {
        std::fs::rename(path, &target).map_err(|e| format!("cannot rename: {e}"))?;
    }
    move_color(parent, &old_name, new_name);
    follow(path, &target, histories);
    Ok(target)
}

/// The folder at [path] (a subfolder) moved to the vault's top [root], under its own name or,
/// when that is taken, the next free one ("Name 2" …). Its notes' histories go along. Already at
/// the top: left as it is. Returns the new path. (INTENTIONS 84)
pub fn move_folder_to_top(path: &Path, root: &Path) -> Result<PathBuf, String> {
    if path.parent() == Some(root) {
        return Ok(path.to_path_buf());
    }
    if !path.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    let name = path.file_name().ok_or("not a folder")?.to_string_lossy().into_owned();
    let target = root.join(crate::create::free_name(root, &name, ""));
    let histories = histories_of(path);
    std::fs::rename(path, &target).map_err(|e| format!("cannot move the folder: {e}"))?;
    follow(path, &target, histories);
    Ok(target)
}

/// The history folders of the notes OneCoat keeps versions of (src/sync/history.rs) at [path]
/// (a note, or a folder and everything under it), by their path under [path], found before it
/// moves (their names come from the paths as they are now).
fn histories_of(path: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut out = vec![];
    let mut walk = vec![PathBuf::new()];
    while let Some(rel) = walk.pop() {
        let p = if rel.as_os_str().is_empty() { path.to_path_buf() } else { path.join(&rel) };
        if p.is_dir() {
            for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                walk.push(rel.join(e.file_name()));
            }
        } else if crate::library::is_note(&p) {
            if let Some(h) = crate::sync::History::folder_for(&p).filter(|h| h.exists()) {
                out.push((rel, h));
            }
        }
    }
    out
}

/// The notes moved from under [old] to under [new]: their histories go along and note the move
/// (twins, src/sync/twins.rs, tell from it where the last move put a note).
fn follow(old: &Path, new: &Path, histories: Vec<(PathBuf, PathBuf)>) {
    for (rel, dir) in histories {
        let at = |root: &Path| if rel.as_os_str().is_empty() { root.to_path_buf() } else { root.join(&rel) };
        crate::sync::History::at(dir).move_to(&at(old), &at(new));
    }
}

/// Move the colour tag [old] → [new] in [dir]'s sidecar, when there is one. A sidecar that cannot
/// be updated only costs the colour, so failures are ignored.
fn move_color(dir: &Path, old: &str, new: &str) {
    if !dir.join(".xnote").join("colors.json").exists() {
        return;
    }
    let _ = update_colors(dir, |colors| {
        if let Some(c) = colors.remove(old) {
            colors.insert(new.to_string(), c);
        }
    });
}

/// Change the colour tags in [dir]'s sidecar `.xnote/colors.json` (made when missing), written whole.
fn update_colors(dir: &Path, f: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Result<(), String> {
    let file = dir.join(".xnote").join("colors.json");
    let mut v = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
    if !v.get("colors").is_some_and(Value::is_object) {
        v["colors"] = json!({});
    }
    f(v["colors"].as_object_mut().expect("an object"));
    if v.get("version").is_none() {
        v["version"] = json!(1);
    }
    std::fs::create_dir_all(dir.join(".xnote")).map_err(|e| format!("cannot keep the colour: {e}"))?;
    let tmp = file.with_file_name(".colors.json.~onecoat");
    std::fs::write(&tmp, v.to_string()).map_err(|e| format!("cannot keep the colour: {e}"))?;
    std::fs::rename(&tmp, &file).map_err(|e| format!("cannot keep the colour: {e}"))
}

/// Give the folder (or note) at [path] the colour [rgba], or none, in its parent's
/// `.xnote/colors.json` as xnotes writes it (`#rrggbb`).
pub fn set_color(path: &Path, rgba: Option<[u8; 4]>) -> Result<(), String> {
    let parent = path.parent().ok_or("this has no colour")?;
    let name = path.file_name().ok_or("this has no colour")?.to_string_lossy().into_owned();
    update_colors(parent, |colors| match rgba {
        Some([r, g, b, _]) => {
            colors.insert(name, json!(format!("#{r:02x}{g:02x}{b:02x}")));
        }
        None => {
            colors.remove(&name);
        }
    })
}

/// The desktop's trash (freedesktop.org Trash spec): `$XDG_DATA_HOME/Trash`, else
/// `~/.local/share/Trash`.
pub fn home_trash() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("Trash"))
}

/// Put the note or folder at [path] in the desktop's trash, from where the file manager restores
/// it. Returns where it went.
pub fn trash(path: &Path) -> Result<PathBuf, String> {
    trash_in(path, &home_trash().ok_or("no trash folder (HOME is not set)")?)
}

/// [path] moved into the trash folder [trash] (`files/` and `info/` inside it), its colour tag
/// forgotten. A name already in the trash is never replaced.
pub fn trash_in(path: &Path, trash: &Path) -> Result<PathBuf, String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    let name = path.file_name().ok_or("this cannot be deleted")?.to_string_lossy().into_owned();
    let (files, info) = (trash.join("files"), trash.join("info"));
    std::fs::create_dir_all(&files).and_then(|_| std::fs::create_dir_all(&info)).map_err(|e| format!("cannot use the trash: {e}"))?;
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && !path.is_dir() => (&name[..i], &name[i..]),
        _ => (name.as_str(), ""),
    };
    let when = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    let body = format!("[Trash Info]\nPath={}\nDeletionDate={when}\n", url_path(&path));
    // The info file first, made so that it fails when taken: that reserves the name.
    let mut n = 1;
    let target = loop {
        let candidate = if n == 1 { name.clone() } else { format!("{stem} {n}{ext}") };
        let info_file = info.join(format!("{candidate}.trashinfo"));
        let made = std::fs::OpenOptions::new().write(true).create_new(true).open(&info_file);
        match made {
            Ok(mut f) if !files.join(&candidate).exists() => {
                use std::io::Write;
                f.write_all(body.as_bytes()).map_err(|e| format!("cannot use the trash: {e}"))?;
                break (files.join(&candidate), info_file);
            }
            Ok(_) => {
                let _ = std::fs::remove_file(&info_file);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("cannot use the trash: {e}")),
        }
        n += 1;
    };
    let (target, info_file) = target;
    if let Err(e) = move_over(&path, &target) {
        let _ = std::fs::remove_file(&info_file);
        return Err(format!("cannot move it to the trash: {e}"));
    }
    if let Some(parent) = path.parent() {
        if parent.join(".xnote").join("colors.json").exists() {
            let _ = update_colors(parent, |c| {
                c.remove(&name);
            });
        }
    }
    Ok(target)
}

/// Something moved to the trash, with what it takes to put it back.
#[derive(Debug, Clone, PartialEq)]
pub struct Trashed {
    /// Where it was (absolute).
    pub original: PathBuf,
    /// Where it is in the trash's `files/`.
    pub trashed: PathBuf,
    /// Its colour tag in the parent's `.xnote/colors.json`, if it had one.
    color: Option<Value>,
}

/// [trash], remembering what [restore] needs.
pub fn trash_undoable(path: &Path) -> Result<Trashed, String> {
    trash_undoable_in(path, &home_trash().ok_or("no trash folder (HOME is not set)")?)
}

/// [trash_in], remembering what [restore] needs.
pub fn trash_undoable_in(path: &Path, trash: &Path) -> Result<Trashed, String> {
    let original = std::path::absolute(path).map_err(|e| e.to_string())?;
    let color = original.parent().zip(original.file_name()).and_then(|(dir, name)| {
        let text = std::fs::read_to_string(dir.join(".xnote").join("colors.json")).ok()?;
        serde_json::from_str::<Value>(&text).ok()?.get("colors")?.get(name.to_string_lossy().as_ref()).cloned()
    });
    let trashed = trash_in(&original, trash)?;
    Ok(Trashed { original, trashed, color })
}

/// Put [t] back where it was (Ctrl+Z after a delete): under its own name, or, when that was taken
/// meanwhile, under a free one beside it (`name 2`). Its colour tag comes back and its trash entry
/// goes. Returns where it is now.
pub fn restore(t: &Trashed) -> Result<PathBuf, String> {
    let dir = t.original.parent().ok_or("it has no place to go back to")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot put it back: {e}"))?;
    let name = t.original.file_name().ok_or("it has no name")?.to_string_lossy().into_owned();
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && !t.trashed.is_dir() => (&name[..i], &name[i..]),
        _ => (name.as_str(), ""),
    };
    let target = (1..)
        .map(|n| if n == 1 { dir.join(&name) } else { dir.join(format!("{stem} {n}{ext}")) })
        .find(|p| !p.exists())
        .expect("some name is free");
    move_over(&t.trashed, &target).map_err(|e| format!("cannot put it back: {e}"))?;
    if let (Some(trash), Some(file)) = (t.trashed.parent().and_then(Path::parent), t.trashed.file_name()) {
        let _ = std::fs::remove_file(trash.join("info").join(format!("{}.trashinfo", file.to_string_lossy())));
    }
    if let Some(c) = &t.color {
        let new_name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let _ = update_colors(dir, |colors| {
            colors.insert(new_name, c.clone());
        });
    }
    Ok(target)
}

/// Rename, or where that cannot cross file systems, copy and then remove.
fn move_over(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_all(from, to)?;
    if from.is_dir() { std::fs::remove_dir_all(from) } else { std::fs::remove_file(from) }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// [p] as the Trash spec's `Path=`: percent-encoded bytes, slashes kept.
pub(crate) fn url_path(p: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::new();
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The note at [path] with a free name in [dir]: its own name, else `name 2`, `name 3`, ...
fn free_target(path: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().ok_or("not a note")?.to_string_lossy().into_owned();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    Ok(dir.join(format!("{}{ext}", crate::create::free_title(dir, &crate::library::title_of(&name)))))
}

/// A copy of the note at [path] in the folder [dir], under a name no note there has. Returns
/// the copy's path. The copy is a note of its own: it gets its own `created` time, so it is never
/// taken for the same note moved elsewhere (a twin, src/sync/twins.rs).
pub fn copy_note(path: &Path, dir: &Path) -> Result<PathBuf, String> {
    copy_file(path, dir, true)
}

fn copy_file(path: &Path, dir: &Path, fresh: bool) -> Result<PathBuf, String> {
    let target = free_target(path, dir)?;
    // Written under a hidden name first, so nobody reads a half copy.
    let tmp = dir.join(format!(".{}.~onecoat-copy", std::process::id()));
    let fresh_bytes = fresh
        .then(|| std::fs::read(path).ok())
        .flatten()
        .and_then(|b| crate::doc::Doc::from_bytes(&b).ok())
        .filter(|d| d.manifest.get("created").is_some())
        .and_then(|mut d| {
            d.manifest_mut()["created"] = serde_json::json!(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            d.to_bytes().ok()
        });
    match fresh_bytes {
        Some(b) => std::fs::write(&tmp, b).map_err(|e| format!("cannot copy into {}: {e}", dir.display()))?,
        None => {
            std::fs::copy(path, &tmp).map_err(|e| format!("cannot copy into {}: {e}", dir.display()))?;
        }
    }
    std::fs::rename(&tmp, &target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("cannot copy: {e}")
    })?;
    Ok(target)
}

/// The note at [path] moved into the folder [dir], under a name no note there has (none is
/// replaced). Already there: left as it is. Returns the new path.
pub fn move_note(path: &Path, dir: &Path) -> Result<PathBuf, String> {
    if path.parent() == Some(dir) {
        return Ok(path.to_path_buf());
    }
    let target = free_target(path, dir)?;
    let histories = histories_of(path);
    let moved = match std::fs::rename(path, &target) {
        Ok(()) => target,
        // Another file system: copy (the same note: its created time stays), then remove the
        // original.
        Err(_) => {
            let t = copy_file(path, dir, false)?;
            std::fs::remove_file(path).map_err(|e| format!("copied, but cannot remove the original: {e}"))?;
            t
        }
    };
    follow(path, &moved, histories);
    Ok(moved)
}
