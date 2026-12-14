//! What depends on the operating system (only Linux for now; md/platforms.md lists what changes
//! for macOS and Windows): the Downloads folder and handing a file to the default browser.

use onecoat_viewer::platform::{browser_argv, desktop_file, downloads_in, file_url};
use std::path::{Path, PathBuf};

#[test]
fn downloads_is_the_folder_the_desktop_names() {
    let home = Path::new("/home/anna");
    let dirs = "# written by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Schreibtisch\"\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads hier\"\n";
    assert_eq!(downloads_in(home, Some(dirs)), PathBuf::from("/home/anna/Downloads hier"));
    assert_eq!(downloads_in(home, Some("XDG_DOWNLOAD_DIR=\"/data/dl\"")), PathBuf::from("/data/dl"));
}

#[test]
fn without_a_name_for_it_downloads_is_home_downloads() {
    let home = Path::new("/home/anna");
    for dirs in [None, Some(""), Some("XDG_MUSIC_DIR=\"$HOME/Musik\""), Some("XDG_DOWNLOAD_DIR=\"$HOME/\""), Some("XDG_DOWNLOAD_DIR=\"relative\"")] {
        assert_eq!(downloads_in(home, dirs), PathBuf::from("/home/anna/Downloads"), "{dirs:?}");
    }
}

#[test]
fn a_file_url_escapes_what_a_url_cannot_hold() {
    assert_eq!(file_url(Path::new("/home/anna/Downloads/OneCoat Tastenkürzel.pdf")), "file:///home/anna/Downloads/OneCoat%20Tastenk%C3%BCrzel.pdf");
    assert_eq!(file_url(Path::new("/a/b#c?d%e.pdf")), "file:///a/b%23c%3Fd%25e.pdf");
}

fn argv(exec: &str) -> Option<Vec<String>> {
    browser_argv(&format!("[Desktop Entry]\nName=B\n{exec}\n\n[Desktop Action new-window]\nExec=wrong --new-window %u\n"), "file:///x.pdf")
}

#[test]
fn the_browser_is_started_as_its_desktop_entry_says() {
    assert_eq!(argv("Exec=firefox %u").unwrap(), ["firefox", "file:///x.pdf"]);
    assert_eq!(argv("Exec=/usr/bin/google-chrome-stable %U").unwrap(), ["/usr/bin/google-chrome-stable", "file:///x.pdf"]);
    assert_eq!(argv("Exec=\"/opt/my browser/brave\" --flag %U").unwrap(), ["/opt/my browser/brave", "--flag", "file:///x.pdf"]);
    assert_eq!(argv("Exec=env MOZ_ENABLE_WAYLAND=1 firefox --name %c %i %k %u").unwrap(), ["env", "MOZ_ENABLE_WAYLAND=1", "firefox", "--name", "file:///x.pdf"]);
    assert_eq!(argv("Exec=chromium").unwrap(), ["chromium", "file:///x.pdf"], "no field code: the file goes last");
    assert_eq!(argv("Exec=b 100%% %f").unwrap(), ["b", "100%", "file:///x.pdf"]);
    assert_eq!(argv("NoExec=1"), None);
}

#[test]
fn a_desktop_entry_is_found_in_the_data_folders_in_order() {
    let d = std::env::temp_dir().join(format!("oc-platform-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (user, system) = (d.join("user"), d.join("system"));
    for (dir, name) in [(&user, "firefox.desktop"), (&system, "firefox.desktop"), (&system, "kde4/konq.desktop")] {
        let p = dir.join("applications").join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "[Desktop Entry]\nExec=x %u\n").unwrap();
    }
    let dirs = vec![user.clone(), system.clone()];
    assert_eq!(desktop_file("firefox.desktop", &dirs), Some(user.join("applications/firefox.desktop")));
    assert_eq!(desktop_file("kde4-konq.desktop", &dirs), Some(system.join("applications/kde4/konq.desktop")));
    assert_eq!(desktop_file("none.desktop", &dirs), None);
    assert_eq!(desktop_file("../etc.desktop", &dirs), None);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_browser_is_named_as_its_entry_names_it() {
    use onecoat_viewer::platform::app_name;
    let entry = "[Desktop Entry]\nGenericName=Web Browser\nName[de]=Feuerfuchs\nName=Firefox\n\n[Desktop Action private]\nName=Private window\n";
    assert_eq!(app_name(entry).as_deref(), Some("Firefox"));
    assert_eq!(app_name("[Desktop Entry]\nExec=x\n"), None);
}

#[test]
fn file_dialogs_start_at_home() {
    use onecoat_viewer::platform::dialog_start;
    let home = std::env::temp_dir();
    let vault = Path::new("/vault/notes");
    assert_eq!(dialog_start(Some(home.clone()), vault), home);
    assert_eq!(dialog_start(None, vault), vault, "no home: where it started before");
    assert_eq!(dialog_start(Some(PathBuf::from("/no/such/home")), vault), vault);
}

#[test]
fn paths_at_home_are_shown_with_a_tilde() {
    use onecoat_viewer::platform::shown_path;
    let home = Path::new("/home/anna");
    assert_eq!(shown_path(Path::new("/home/anna/Downloads/a.pdf"), Some(home)), "~/Downloads/a.pdf");
    assert_eq!(shown_path(Path::new("/home/annabel/a.pdf"), Some(home)), "/home/annabel/a.pdf");
    assert_eq!(shown_path(Path::new("/data/a.pdf"), None), "/data/a.pdf");
}
