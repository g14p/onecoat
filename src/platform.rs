// SPDX-License-Identifier: GPL-3.0-or-later
//! What depends on the operating system. OneCoat runs on Linux only for now; everything here
//! follows the freedesktop.org specifications. md/platforms.md lists this and every other place
//! that changes once macOS or Windows are supported.
//!
//! The parts that read files or run programs are kept apart from the parts that only work on
//! text ([downloads_in], [browser_argv]), so the rules are tested without a desktop.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The home folder. (Windows: `USERPROFILE`; macOS: `HOME` as here.)
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute())
}

/// When the file at [path] arrived here (ms since 1970): its inode change time, which a sync
/// client's rename or write sets and which, unlike the modification time, it cannot set back.
/// (macOS: the same `st_ctime`; Windows: no such time, the creation time of the file.)
pub fn arrived_ms(path: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path).ok()?;
    Some((m.ctime().max(0) as u64) * 1000 + (m.ctime_nsec().max(0) as u64) / 1_000_000)
}

/// Where a file dialog starts (opening a vault, importing a PDF, settings, a picture …): the
/// home folder [home]; [fallback] only when there is none.
pub fn dialog_start(home: Option<PathBuf>, fallback: &Path) -> PathBuf {
    home.filter(|h| h.is_dir()).unwrap_or_else(|| fallback.to_path_buf())
}

/// The user's Downloads folder: as `user-dirs.dirs` names it (its line `XDG_DOWNLOAD_DIR`,
/// written in the desktop's language, e.g. "Downloads" or "Heruntergeladen"), else
/// `~/Downloads`. (macOS: `~/Downloads`; Windows: the Known Folder `FOLDERID_Downloads`.)
pub fn downloads() -> Option<PathBuf> {
    let home = home()?;
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|c| c.is_absolute()).unwrap_or_else(|| home.join(".config"));
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).ok();
    Some(downloads_in(&home, dirs.as_deref()))
}

/// The Downloads folder by the text of `user-dirs.dirs` [dirs] (`$HOME` stands for [home]).
/// A line pointing at home itself means the desktop has no Downloads folder: `~/Downloads`.
pub fn downloads_in(home: &Path, dirs: Option<&str>) -> PathBuf {
    let named = dirs.and_then(|text| {
        text.lines().filter(|l| !l.trim_start().starts_with('#')).find_map(|l| {
            let v = l.trim().strip_prefix("XDG_DOWNLOAD_DIR=")?;
            let v = v.trim().trim_matches('"');
            let p = match v.strip_prefix("$HOME") {
                Some(rest) => home.join(rest.trim_start_matches('/')),
                None => PathBuf::from(v),
            };
            (p.is_absolute() && p != home).then_some(p)
        })
    });
    named.unwrap_or_else(|| home.join("Downloads"))
}

/// [path] as people read it: under [home], as `~/…`. (Windows: as it is.)
pub fn shown_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// [path] as a `file://` URL, with what a URL cannot hold percent-escaped (UTF-8).
/// (Windows: `file:///C:/…` with `\` turned into `/`.)
pub fn file_url(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~!$&'()*+,;=:@".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The folders desktop entries are looked up in, most important first: `$XDG_DATA_HOME`
/// (`~/.local/share`), then `$XDG_DATA_DIRS` (`/usr/local/share:/usr/share`). On NixOS the
/// latter holds the system's and the user's profiles.
fn data_dirs() -> Vec<PathBuf> {
    let mut out = vec![];
    match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(p) => out.push(p),
        None => out.extend(home().map(|h| h.join(".local/share"))),
    }
    let sys = std::env::var("XDG_DATA_DIRS").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    out.extend(sys.split(':').map(PathBuf::from).filter(|p| p.is_absolute()));
    out
}

/// The desktop entry with the id [id] (e.g. `firefox.desktop`) in the first of [dirs] that has
/// it, under `applications/`; a `-` in the id may stand for a subfolder (`kde4-konq.desktop`
/// is `kde4/konq.desktop`), as the Desktop Entry spec has it.
pub fn desktop_file(id: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if id.contains('/') || id.starts_with('.') || !id.ends_with(".desktop") {
        return None;
    }
    // The id as it is, then with each `-` in turn as a folder.
    let mut names = vec![PathBuf::from(id)];
    for (i, _) in id.match_indices('-') {
        names.push(Path::new(&id[..i]).join(&id[i + 1..]));
    }
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join("applications").join(n))).find(|p| p.is_file())
}

/// The program's name in desktop entry [entry] (its `Name`, not a translated one).
pub fn app_name(entry: &str) -> Option<String> {
    let mut group = "";
    for line in entry.lines().map(str::trim) {
        if line.starts_with('[') {
            group = line;
        } else if group == "[Desktop Entry]" {
            if let Some(v) = line.strip_prefix("Name=") {
                return Some(v.trim().to_string()).filter(|n| !n.is_empty());
            }
        }
    }
    None
}

/// The command line that opens [url] in the program whose desktop entry is [entry]: its `Exec`
/// (of the `[Desktop Entry]` group, not its actions), split as the spec says, with `%u %U %f
/// %F` replaced by the URL and `%i %c %k` dropped; with none of them the URL goes last.
pub fn browser_argv(entry: &str, url: &str) -> Option<Vec<String>> {
    let mut group = "";
    let mut exec = None;
    for line in entry.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            group = line;
        } else if group == "[Desktop Entry]" {
            if let Some(v) = line.strip_prefix("Exec=") {
                exec = Some(v.trim());
            }
        }
    }
    let words = split_exec(exec?);
    let mut out = vec![];
    let mut placed = false;
    for w in words {
        match w.as_str() {
            "%u" | "%U" | "%f" | "%F" => {
                if !placed {
                    out.push(url.to_string());
                    placed = true;
                }
            }
            "%i" | "%c" | "%k" => {}
            _ => out.push(w.replace("%%", "%")),
        }
    }
    if out.is_empty() {
        return None;
    }
    if !placed {
        out.push(url.to_string());
    }
    Some(out)
}

/// An `Exec` value as words: spaces separate them, double quotes keep spaces in, a backslash in
/// quotes keeps the next character.
fn split_exec(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (vec![], String::new(), false, false);
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            '\\' if quoted => cur.extend(chars.next()),
            c if c.is_whitespace() && !quoted => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The desktop entry id of the default web browser: what opens `https` links
/// (`xdg-mime query default x-scheme-handler/https`), else `xdg-settings get default-web-browser`.
fn default_browser_id() -> Option<String> {
    let ask = |cmd: &str, args: &[&str]| {
        let out = Command::new(cmd).args(args).stderr(Stdio::null()).output().ok()?;
        let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && id.ends_with(".desktop")).then_some(id)
    };
    ask("xdg-mime", &["query", "default", "x-scheme-handler/https"]).or_else(|| ask("xdg-settings", &["get", "default-web-browser"]))
}

/// Open [path] in the default web browser (its name is returned), which comes to the front with it (a browser already
/// running opens a tab and raises its window; on Wayland the compositor may keep it behind).
/// Err when no browser is found or it would not start: then the caller opens the file another
/// way. (macOS: `open -b <bundle id of the default browser>`; Windows: the `http` handler's
/// command from `HKCU\…\UrlAssociations\http\UserChoice`.)
pub fn open_in_browser(path: &Path) -> Result<String, String> {
    browse(&file_url(path))
}

/// Open the web address [url] (http, https or mailto only) in the default web browser, which
/// comes to the front with it: a link in a PDF (INTENTIONS 127). Its name is returned.
pub fn open_url(url: &str) -> Result<String, String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")) || url.chars().any(char::is_control) {
        return Err(format!("not a web address: {url}"));
    }
    browse(url)
}

fn browse(url: &str) -> Result<String, String> {
    let id = default_browser_id().ok_or("no default web browser is set")?;
    let entry_path = desktop_file(&id, &data_dirs()).ok_or_else(|| format!("the default browser {id} has no desktop entry"))?;
    let entry = std::fs::read_to_string(&entry_path).map_err(|e| format!("{}: {e}", entry_path.display()))?;
    let argv = browser_argv(&entry, url).ok_or_else(|| format!("{} says no command to start", entry_path.display()))?;
    let mut child = Command::new(&argv[0]).args(&argv[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("{}: {e}", argv[0]))?;
    // Waited for on a thread, so a browser that hands the file to its running window and quits
    // leaves no zombie behind.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(app_name(&entry).unwrap_or(id))
}
