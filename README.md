# OneCoat Viewer

The first piece of OneCoat: a native viewer for xnotes `.xnote` files, written
entirely in Rust. It is its own app, not a browser page, and it edits too: move, delete
and resize what is on a page, add pictures and text, rename pages and folders. Point it
at a folder (for example your Nextcloud or other cloud folder) and it shows every
note in it. When a file is added, changed or removed (the phone syncs a page, say),
the window **updates by itself** within about a second. You can watch strokes appear while
another app edits a note.

It writes a note only when you change it, and always as a whole file (a hidden temporary
file, then a rename), so a sync client never picks up half a note.

## Run it on NixOS

```bash
cd onecoat-viewer
nix run . -- ~/Nextcloud/Notes          # a folder
nix run . -- ~/Nextcloud/Notes/Uni/Lecture\ 3.xnote   # or one note
```

The first run builds it and runs its tests, which takes a few minutes. Flakes must
be enabled (`nix.settings.experimental-features = [ "nix-command" "flakes" ];`).
To install it, run `nix profile install .`. It then runs as `onecoat-viewer` and
appears in your app menu as **OneCoat Viewer**. Or add the flake's
`packages.<system>.default` to `environment.systemPackages`. `nix run .` only
compiles again when the source changes: a `cargo build` or an edited README doesn't
trigger a rebuild.

It needs OpenGL. Any NixOS desktop has it (`hardware.graphics.enable`, which
display managers turn on). Both Wayland and X11 work.

## What it shows

* **Ink:** pen, pencil, calligraphy and taper strokes, shaped like the xnotes app shapes them,
  with smooth edges at any zoom. A highlighter stroke is one even layer: where a stroke crosses
  itself it doesn't get darker, but two highlighter strokes on top of each other do.
* **PDFs:** notes made on a PDF show its pages under the ink. The pages are rendered by
  [hayro](https://github.com/LaurenzV/hayro), in pure Rust. The viewer follows the page's turn,
  the space inserted into it and its margins, and re-renders sharply when you zoom.
* **Shapes, text boxes, images, tape** and the page ruling (lines, grid, dots).

Large notes stay smooth: ink and PDF pages are prepared in the background, the pages
nearest the screen first.

## Moving around

Moving around works like in the xnotes app:
* **Mouse wheel:** each notch glides, and quick notches in a row speed up.
* **Touchpad:** two-finger scrolling follows your fingers and keeps gliding after they lift.
* **Drag:** with the left or middle button, and a flick keeps it moving.
* **Zoom:** a touchpad pinch, Ctrl+wheel, or Ctrl + / Ctrl − / Ctrl 0 zoom around the pointer.
  winit doesn't report pinches on Linux, so the viewer listens for them itself: on Wayland
  through the compositor's pointer-gestures protocol (GNOME, KDE, Sway, Hyprland), and on X11
  through XInput 2.4 (X.Org 21.1 or newer). If neither is there, it says so on the terminal,
  and Ctrl+scroll still zooms.
* **Keys:** Page Up/Down, Space, Home/End and the arrow keys.

## Editing

| | |
|---|---|
| **Hand** (H) | Drag to scroll; a click selects the item under it |
| **Lasso** (L) | Draw a loop: everything it touches or goes round is selected, like in xnotes (locked items stay out, grouped items come along) |
| **Text** (T) | Click to start a text box, or into one to change it. Escape or a click outside ends it |
| Drag the selection | Moves it |
| Drag a picture's corner | Resizes it, keeping its shape (hold Shift to stretch) |
| Delete / Backspace | Deletes the selection |
| Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z | Undo, redo |
| Ctrl+V | Pastes a picture (or a copied picture file) under the pointer, or text as a new text box |
| Drop a picture file, or **Picture…** | Inserts PNG, JPEG or WebP. Pictures are stored as PNG, as xnotes does |
| Double-click a page or folder, or right-click → Rename… | Renames it. A folder keeps its colour |

Changes are saved about a second after the last one, and when you switch notes or close the window.

## When a note changes while you edit it

The window keeps your changes as a list of edits on top of the file as it was. When the file
changes on disk (the phone synced the same note):

* Nothing unsaved: the new version is simply shown.
* Unsaved edits: they are **replayed on the new version** (a rebase). Edits to different items
  combine without asking.
* You and the other device changed **the same item**: a panel on the right lists each such item.
  Their version is outlined in blue, yours in orange. Choose per item, then **Keep the chosen
  versions**, or **Keep both**, which saves yours as a copy ("Name (my version).xnote") and
  shows theirs.

This logic lives on its own in `src/sync/` (see its README) so that a later sync design can
replace it without touching the editor.

## Opening folders

**File → Open folder…** (Ctrl+O) opens your desktop's own folder dialog,
and **File → Open note…** (Ctrl+Shift+O) opens a single `.xnote`. You can
also drop a folder or a note onto the window.
Pick any folder with `.xnote` files in it (or in its subfolders) and the window
switches to it and watches it from then on. View mode is read-only.

* **File → Browse folders…** is a built-in browser. It offers Home, your cloud
  folders (Nextcloud, Dropbox, …) and `/`, and shows how many notes each folder holds.
  It works everywhere, and it is what *Open folder* uses when no desktop dialog is
  available (no xdg-desktop-portal, or inside Docker).
* **File → Open recent** lists the last eight folders. Started without a path, the
  viewer reopens the last folder. On the very first start it opens the browser.
  The list lives in `~/.config/onecoat/viewer.json`.

The desktop dialog comes from xdg-desktop-portal. If your desktop has no file
chooser for it (common with Sway or Hyprland), Ctrl+O opens the built-in browser and
says why. For the native dialog on NixOS, add a file chooser:

```nix
xdg.portal = { enable = true; extraPortals = [ pkgs.xdg-desktop-portal-gtk ]; };
```

If something does nothing, run with `ONECOAT_DEBUG=1` to print what the viewer
receives (keys, wheel, file dialog) to the terminal.

## Run it with Docker Compose

```bash
cd onecoat-viewer
xhost +SI:localuser:$(id -un)            # once per login: let your user's containers use the display
env UID=$(id -u) GID=$(id -g) NOTES_DIR=~/Nextcloud/Notes docker compose up --build
```

The window opens on your desktop and the notes folder is mounted read-only.
* **Wayland:** if `WAYLAND_DISPLAY` is set, the container connects to Wayland natively; otherwise it uses X11/XWayland.
* **No network:** the container has no network access.
* **GPU:** for GPU rendering, uncomment `devices: /dev/dri` in `docker-compose.yml`. Without it, Mesa renders in software, which is plenty for a viewer.

## Options

```
onecoat-viewer [OPTIONS] [FOLDER | FILE.xnote]     (no path: $ONECOAT_DIR, else the current folder)
  --poll SECONDS     look for changes this often even without an event (default 1)
  --no-events        poll only
  --browse           start with the folder browser open
```

**How it notices changes.** It listens for file-system events (inotify) and also
checks the folder every second, because some cloud mounts never send events (rclone, sshfs
and other FUSE drives). Either way it compares a fingerprint of all notes (name,
size and time), so a sync client writing many files gives one refresh. A note that
is only half-downloaded keeps the old picture on screen until it is complete.

## What it shows

* Folders that contain notes, at any depth, with the colours set in xnotes. Pages are listed by file name.
* Ink, drawn with the xnotes stroke engine's maths: pressure curve, smoothing, held ends and the calligraphy nib. Pen, highlighter and calligraphy all show.
* Text boxes, shapes (the shape types that xnotes stores only as `points` draw as their outline), images, tape, and page rulings (lines, dots, grid) with page colours.
* **Not yet:**
  * PDF backgrounds (annotated PDFs show the ink only)
  * typed text from `flow.xml`
  * audio
  * neon and dashed ink styles (shown as plain ink)
  * the speed pen's width rule and the calligraphy nib's head rules (both draw, slightly simplified)
  * anti-aliased ink edges, so very thin ink such as a taper's last stretch can look dotted

## Tests

`cargo test` runs 96 tests:
* **Conformance with the xnotes app:** the stroke-engine vectors from xnotes' own
  Kotlin tests (`tests/conformance.rs`): width formula, smoothing lag, zoom scaling,
  and the taper pen.
* **Robustness:** every truncation of a note, 3,000 random corruptions and bizarre
  manifests never crash it or produce NaN ink. A 2,000-stroke note reads and shapes
  in under a second.
* **Behaviour:** reading, ink, the folder tree, change watching (including the 1 s
  check), the folder browser and recent folders.
* **Editing:** writing notes back (`tests/doc.rs`), lasso and resizing (`tests/select.rs`),
  moving, deleting and inserting (`tests/editor.rs`), renaming (`tests/files.rs`), and saving,
  undo, rebase and conflicts when the file changes underneath (`tests/sync.rs`).

## Development

```bash
cargo test            # reader, ink, folder tree, change watching
cargo run -- ../sample-notes
```

| File | What |
|---|---|
| `src/note.rs` | reads `.xnote` (ZIP + manifest.json), forgiving like the xnotes reader |
| `src/ink.rs` | stroke samples → ribbon → triangles |
| `src/library.rs` | folder tree, colours, change fingerprint |
| `src/watch.rs` | file events + polling → refresh |
| `src/browse.rs`, `src/recent.rs` | the built-in folder browser and the recent folders list |
| `src/doc.rs` | a note as an editable document, written back as `.xnote` |
| `src/ops.rs` | edits (add, remove, replace an item; add a picture) and their inverses |
| `src/sync/` | session: saving, undo, rebase on outside changes, conflicts (replaceable) |
| `src/select.rs` | lasso and click hit-testing, picture resizing and placing |
| `src/editor.rs` | what gestures turn into: moving, deleting, inserting pictures, pasting |
| `src/files.rs` | renaming notes and folders |
| `src/app.rs` | the egui window |

The format is described in `../docs/xnote-format/`. The earlier, larger OneCoat
project (editor, Electron UI, specs) is kept in git under the tag `onecoat-0.2.0`
and the `onecoat` branch.

## License

GPL-3.0-or-later. See `LICENSE`. The libraries it uses (egui, winit, notify, zip,
image, serde_json) are MIT/Apache-2.0, which is compatible with the GPL. The file
format notes in `../docs/xnote-format/` describe the MIT-licensed xnotes app.
