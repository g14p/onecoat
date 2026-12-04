// SPDX-License-Identifier: GPL-3.0-or-later
//! The app's icon and its desktop entry. On Wayland a desktop (KDE Plasma, GNOME) finds a
//! window's icon through the desktop entry named like its app id (`onecoat-viewer`), not from the
//! window itself. Started with `nix run` or from a build folder, no entry is installed, so the
//! desktop shows its default icon; then one is written to `~/.local/share` (once, and kept up
//! to date only while it is the one written here).

use std::path::{Path, PathBuf};

pub const SVG: &str = include_str!("../assets/onecoat-viewer.svg");
pub const PNG: &[u8] = include_bytes!("../assets/onecoat-viewer.png");
const ENTRY: &str = include_str!("../assets/onecoat-viewer.desktop");
const MARK: &str = "X-OneCoat-Written-By-App=true";
pub const NAME: &str = "onecoat-viewer";

/// The window icon (shown on X11 and in some task switchers).
pub fn icon() -> Option<eframe::egui::IconData> {
    let img = image::load_from_memory(PNG).ok()?.to_rgba8();
    Some(eframe::egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

/// The desktop entry for the program at [exe].
pub fn entry_for(exe: &Path) -> String {
    let exec = exe.to_string_lossy().replace('\\', "\\\\").replace(' ', "\\s");
    let mut out: String = ENTRY.lines().map(|l| if l.starts_with("Exec=") { format!("Exec={exec} %f\n") } else { format!("{l}\n") }).collect();
    out.push_str(MARK);
    out.push('\n');
    out
}

/// Install the entry and icon under [data_home] unless one is installed in [data_dirs] or
/// [data_home] already (by a package, or by the user). Returns the files written.
pub fn ensure(data_home: &Path, data_dirs: &[PathBuf], exe: &Path) -> std::io::Result<Vec<PathBuf>> {
    let file = format!("applications/{NAME}.desktop");
    if data_dirs.iter().any(|d| d.join(&file).is_file()) {
        return Ok(vec![]);
    }
    let entry = data_home.join(&file);
    let want = entry_for(exe);
    match std::fs::read_to_string(&entry) {
        Ok(had) if !had.contains(MARK) || had == want => return Ok(vec![]), // the user's own, or current
        _ => {}
    }
    let svg = data_home.join(format!("icons/hicolor/scalable/apps/{NAME}.svg"));
    let png = data_home.join(format!("icons/hicolor/256x256/apps/{NAME}.png"));
    for (p, bytes) in [(&svg, SVG.as_bytes()), (&png, PNG), (&entry, want.as_bytes())] {
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(p, bytes)?;
    }
    Ok(vec![entry, svg, png])
}

/// [ensure] for this user and this program; problems are only reported in debug output.
pub fn ensure_for_user() {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let Some(data_home) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".local/share"))) else { return };
    let dirs: Vec<PathBuf> = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into()).split(':').filter(|s| !s.is_empty()).map(PathBuf::from).collect();
    let Ok(exe) = std::env::current_exe() else { return };
    // A build folder's binary moves with every build: not worth an entry pointing at it.
    if exe.components().any(|c| c.as_os_str() == "target") && std::env::var_os("ONECOAT_DESKTOP_ENTRY").is_none() {
        return;
    }
    if let Err(e) = ensure(&data_home, &dirs, &exe) {
        if std::env::var_os("ONECOAT_DEBUG").is_some() {
            eprintln!("onecoat: cannot install the desktop entry: {e}");
        }
    }
}
