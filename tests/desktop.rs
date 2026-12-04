//! The desktop entry and icon, so KDE and GNOME show the app's icon on Wayland.

use onecoat_viewer::desktop::{ensure, entry_for, icon};
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ocv-desktop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn the_icon_decodes() {
    let i = icon().unwrap();
    assert_eq!((i.width, i.height), (256, 256));
    assert_eq!(i.rgba.len(), 256 * 256 * 4);
}

#[test]
fn an_entry_is_written_once_and_follows_the_program() {
    let home = tmp("home");
    let exe = Path::new("/nix/store/abc-onecoat-viewer-0.7.0/bin/onecoat-viewer");
    let wrote = ensure(&home, &[], exe).unwrap();
    assert_eq!(wrote.len(), 3);
    let entry = std::fs::read_to_string(home.join("applications/onecoat-viewer.desktop")).unwrap();
    assert!(entry.contains("Exec=/nix/store/abc-onecoat-viewer-0.7.0/bin/onecoat-viewer %f"));
    assert!(entry.contains("Icon=onecoat-viewer") && entry.contains("StartupWMClass=onecoat-viewer"));
    assert!(home.join("icons/hicolor/scalable/apps/onecoat-viewer.svg").is_file());
    assert!(ensure(&home, &[], exe).unwrap().is_empty(), "already current");
    let newer = Path::new("/nix/store/def-onecoat-viewer-0.8.0/bin/onecoat-viewer");
    assert_eq!(ensure(&home, &[], newer).unwrap().len(), 3, "a new build updates the entry it wrote");
    // An entry the user wrote is theirs.
    std::fs::write(home.join("applications/onecoat-viewer.desktop"), "[Desktop Entry]\nExec=my-wrapper\n").unwrap();
    assert!(ensure(&home, &[], exe).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn an_installed_package_needs_no_entry() {
    let home = tmp("pkg-home");
    let sys = tmp("pkg-sys");
    std::fs::create_dir_all(sys.join("applications")).unwrap();
    std::fs::write(sys.join("applications/onecoat-viewer.desktop"), "x").unwrap();
    assert!(ensure(&home, std::slice::from_ref(&sys), Path::new("/usr/bin/onecoat-viewer")).unwrap().is_empty());
    assert!(!home.exists());
    let _ = std::fs::remove_dir_all(&sys);
    assert!(entry_for(Path::new("/opt/My Apps/onecoat")).contains("Exec=/opt/My\\sApps/onecoat %f"));
}
