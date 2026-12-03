// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use onecoat_viewer::app::{App, Options};
use onecoat_viewer::watch::{Mode, DEFAULT_POLL};

const USAGE: &str = "OneCoat Viewer: view xnotes .xnote files; the window updates when the folder changes
Copyright (C) 2026 the OneCoat authors. GPL-3.0-or-later: free software, no warranty.

USAGE
  onecoat-viewer [OPTIONS] [FOLDER | FILE.xnote]

  With no path: $ONECOAT_DIR, else the current folder.

OPTIONS
  --poll SECONDS     how often to look for changes without an event (default 1)
  --no-events        poll only (for network or FUSE mounts that send no change events)
  --screenshot FILE  save the window as PNG after it has drawn, then quit (for testing)
  --screenshot-delay SECONDS   wait this long before that screenshot (default 0)
  -h, --help         this help
  -V, --version      print the version
";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (mut target, mut mode, mut poll, mut screenshot, mut delay) = (None, Mode::EventsAndPolling, DEFAULT_POLL, None, Duration::ZERO);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("onecoat-viewer {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--no-events" => mode = Mode::PollingOnly,
            "--poll" => match args.next().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0) {
                Some(v) => poll = Duration::from_secs_f64(v),
                None => return usage("--poll needs a number of seconds"),
            },
            "--screenshot" => match args.next() {
                Some(v) => screenshot = Some(PathBuf::from(v)),
                None => return usage("--screenshot needs a file"),
            },
            "--screenshot-delay" => match args.next().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v >= 0.0) {
                Some(v) => delay = Duration::from_secs_f64(v),
                None => return usage("--screenshot-delay needs a number of seconds"),
            },
            o if o.starts_with('-') => return usage(&format!("unknown option {o}")),
            p if target.is_none() => target = Some(PathBuf::from(p)),
            _ => return usage("give one folder or file"),
        }
    }
    let target = target.or_else(|| std::env::var_os("ONECOAT_DIR").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
    let target = match target.canonicalize() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("onecoat-viewer: {}: {e}", target.display());
            return ExitCode::from(1);
        }
    };
    let (root, open) = if target.is_dir() { (target, None) } else { (target.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/")), Some(target)) };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1360.0, 860.0]).with_min_inner_size([640.0, 400.0]).with_title("OneCoat Viewer").with_app_id("onecoat-viewer"),
        ..Default::default()
    };
    let o = Options { root, open, mode, poll, screenshot, screenshot_delay: delay };
    match eframe::run_native("OneCoat Viewer", options, Box::new(move |cc| Ok(Box::new(App::new(cc, o))))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("onecoat-viewer: cannot open a window: {e}");
            eprintln!("  Is DISPLAY or WAYLAND_DISPLAY set? In Docker, see docker-compose.yml.");
            ExitCode::from(1)
        }
    }
}

fn usage(m: &str) -> ExitCode {
    eprintln!("onecoat-viewer: {m}\n\n{USAGE}");
    ExitCode::from(2)
}
