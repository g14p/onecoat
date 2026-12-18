# OneCoat — the owner's intentions

Every design wish the owner has stated for OneCoat, so the app could be rebuilt from this file
alone, by someone who never saw the conversation.

## How this file is written

Each entry has two parts:

- **Request** — what the owner asked, with the date (2026), in their words where they matter.
  When a first attempt was rejected, the request says what was wrong with it.
- **Accepted change** — the change the owner accepted, with concrete values (sizes, keys,
  defaults, file paths) and where it lives in the code, so it can be redone exactly. Absolute
  values, never "wider than before". A change the owner has not tried yet is marked
  **Change (awaiting the owner's test)** instead, and becomes the accepted change once confirmed.
- A screenshot or sketch of the owner's is never just mentioned: the entry says briefly what it
  shows (owner, Dec 12: "never reference sth like a screenshot without explaining the context").

Words are used as in [GLOSSARY.md](GLOSSARY.md): a **folder** is what OneNote calls a section, a
**note** is what OneNote calls a page (one `.xnote` or `.xcanvas` file), a **page** is a page
*inside* a note. Sizes are in egui **points** (1 point = 1 pixel at 100 % display scale; 96 points
= 1 inch).

The code is in g14p/onecoat (local clone `/home/user/onecoat`, branch `main`). Until Dec 14 it was
the subfolder `onecoat-viewer/` of a local clone of shardulvs/xnotes-android (branch
`xnote-smart-sync`; earlier stages `onecoat`, `xnote-viewer`, `xnote-editor`), see 155.

---

## 1. What OneCoat is

### 1.1 Name and purpose
- **Request** (Nov 16): The app is called **OneCoat**. Its purpose is to serve the notes of the
  xnotes Android app ([shardulvs/xnotes-android](https://github.com/shardulvs/xnotes-android)) on
  a Linux desktop, organised well.
- **Accepted change**: the Rust crate `onecoat-viewer`; the window title and the top-left label say
  "OneCoat".

### 1.2 Understand and document the xnotes file format
- **Request** (Nov 16): Understand the xnotes note format carefully and document it in a folder so
  it is never forgotten, as the basis for the desktop app.
- **Accepted change**: `docs/xnote-format/` (01–06: the ZIP container and `manifest.json`, pages, items,
  PDF notes, `.xcanvas`, stroke rendering). `.xnote` = ZIP with `manifest.json` and `assets/`
  (e.g. `assets/source.pdf`). Reader: `src/note.rs`; editable form and writer: `src/doc.rs`.

### 1.3 The look of OneNote for Windows 10
- **Request** (Nov 16, repeated Nov 27 and Dec 4): The UI looks like OneNote for Windows 10. On
  Dec 4 the owner sent a screenshot of real OneNote as the reference: a "+ Notiz hinzufügen"
  button, a "+ Ordner hinzufügen" button, a book icon at the top left, a magnifier.
- **Accepted change**: from left to right: a **rail** (46 pt wide, fixed; book icon = show/hide the
  lists, magnifier = find notes), the **folder list** (230 pt by default, drag to resize; "+ Add
  folder" on top), the **note list** (316 pt by default, drag to resize; "+ Add note" on top),
  then the open note with its title and date above the first page. Top bar 40 pt high: File menu,
  tools, zoom, the "Live · updated HH:MM" label. Light theme, accent colour `#7719aa`
  (OneNote purple). An HTML mock-up of the OneNote UI was made on Nov 16 (branch `onecoat`).

### 1.4 Platform: Linux, NixOS first, no browser
- **Request** (Nov 27, Dec 3): It runs on NixOS. Wanted ways to run it: (1) download the zip,
  unzip, `cd`, `nix-shell`, `onecoat /path/note.xnote` opens the note; (2) `nix run`; (3) Docker
  Compose. It must not need a browser, but still look like OneNote.
- **Accepted change**: a native window (eframe/egui 0.38, OpenGL via glow, Wayland and X11). Today:
  `flake.nix` (`nix run`, and `nix develop` for a shell; built with crane, see 9.1), `Dockerfile`
  and `docker-compose.yml`. The `nix-shell` way (1) was built on branch `onecoat`
  (`onecoat-release/shell.nix`); the current viewer has no `shell.nix`.
  `onecoat [FOLDER | NOTE]`; options `--poll SECONDS` (default 1), `--no-events`. Builds are
  handed over as `dist/onecoat-viewer-<version>.zip`.
- **Open question**: should the `nix-shell` way come back for the current viewer?

### 1.5 Written in Rust
- **Request** (Nov 17, Dec 3): The core is in Rust; on Dec 3 "completely in Rust".
- **Accepted change**: everything is Rust, PDF rendering included (hayro, pure Rust).

### 1.6 Only xnotes files
- **Request** (Dec 4): "Only xnote files are our goal, not any Saber files."
- **Accepted change**: OneCoat reads and writes only `.xnote` and `.xcanvas`.

### 1.7 The files are the truth
- **Request** (Nov 16): The UI is only a light layer that takes the user's input and writes it
  into the xnotes folder.
- **Accepted change**: no database of its own; every edit is written into the note file. Side files are
  kept outside the synced folder (history, settings, search index), except the colours, which
  live where xnotes keeps them (`.xnote/colors.json` in the parent folder).

### 1.8 Strip down, then grow again (Dec 3)
- **Request** (Dec 3): "Strip down onecoat to a minimum (don't forget what we had before, keep it
  in git), build me an xnote file viewer, completely in Rust", runnable with `nix run` and Docker
  Compose, to view notes in cloud folders, refreshing automatically when something new arrives.
- **Accepted change**: the earlier work stays on branch `onecoat`; the viewer started on `xnote-viewer`.
  Editing was added back on Dec 4 (section 6).

### 1.9 The long-term vision (Nov 16–17), set aside on Dec 3
These were the first plans, before the owner asked for the stripped-down viewer (1.8). They are
the direction, not current work.

| Request (Nov 16–17) | State |
|---|---|
| Very good copy and paste of pictures, text and URLs, into and out of the app | Pasting pictures and text **in** works (6.3); copying **out** is not built |
| Videos shown with a pre-rendered thumbnail | Not built |
| Every kind of note that can sit in a Nextcloud folder viewable and editable, through a converter the owner develops in another chat; until then assume everything is xnotes | Set aside (only xnotes, 1.6) |
| Compatible with all open-source note formats and Samsung Notes, imported fast by a performant converter script | Set aside |
| Very good support for styluses and graphics tablets, with a **dedicated test suite for debugging that hardware** | Not built (OneCoat has no pen tool yet) |
| **All logs in one folder that is easy to find**, so testers can share it | Partly: the input log (Settings → Debug) |
| The UI exchangeable through a **custom CSS script** | Set aside (the native UI has no CSS) |
| Syncing through a shared Nextcloud folder, a non-cloud git repository and an always-running script | Replaced by the in-app sync (section 8) |
| A **Rust core with a CLI** for testing, e.g. `add_stroke(..)`, working "like sed, only the file holds strokes and pictures instead of characters"; the core takes commands from the UI; tests written first | Built on branch `onecoat`; today's equivalent is `src/ops.rs` (edits as operations), without a CLI |

---

## 2. How the work is done (standing rules)

| Request | Since | How it is followed |
|---|---|---|
| Write the tests first; use tests wherever they help; "do more tests while I test it" | Nov 17, Dec 3, Dec 4 | Each feature starts with tests in `tests/*.rs` |
| **Never `git push`** unless the owner says so explicitly | Dec 4 | Commits are local only; push requests from hooks are refused |
| After every answer, say how much disk space is left in the container | Dec 4 | The last line of every answer |
| Keep this file updated with every design wish, built or not, in the Request → Accepted change form with concrete values, so another agent can act on it without context | Dec 4 | This file |
| Keep a glossary, updated whenever a prompt needs it; when the owner says "page" but seems to mean a whole note, point it out | Dec 4 | `GLOSSARY.md` |
| Hand over builds as a zip to test on NixOS | Nov 17 | `dist/onecoat-viewer-<version>.zip`, sent with each version |
| Don't add menus for things that don't exist yet | Dec 4 | Followed |
| Keep the sync logic separate and replaceable; the owner will bring a modular zip to take ideas from | Dec 4 | `src/sync/` with its own README |
| When something looks wrong, check it with screenshots at different moments instead of guessing | Dec 3 | The app is driven in a virtual display (Xvfb + xdotool) and screenshotted |
| The user-facing README explains the app, including how OneNote words map to OneCoat words | Dec 4 | `md/LONG-README.md`, "Folders and notes (coming from OneNote)" |

---

## 3. Opening and watching folders

### 3.1 Open a folder
- **Request** (Dec 3): "File → Open folder (view mode)" picks a folder of xnotes files on the
  computer.
- **Accepted change**: File → Open folder… and File → Open note…, through the desktop's file dialog
  (xdg-desktop-portal, via `rfd`). The last folders opened are listed in the File menu, kept in
  `$XDG_CONFIG_HOME/onecoat/viewer.json`.

### 3.2 Refresh automatically
- **Request** (Dec 3): The folder is usually a cloud folder (Nextcloud); the app refreshes on its
  own when something new arrives.
- **Accepted change**: `src/watch.rs`: file-system events (inotify) plus polling every 1 s (for FUSE and
  network mounts that send no events; `--no-events` polls only). A refresh happens only when the
  folder's fingerprint (names, sizes, modification times) changed, so 30 files written by a sync
  client cause one refresh.

### 3.3 A file picker that always opens
- **Request** (Dec 4): "Right click → Import PDF doesn't open a PDF selection window!" (the first
  version relied on the desktop's file dialog alone).
- **Change (awaiting the owner's test)**: on the owner's NixOS/KDE the portal has no file chooser and answers "nothing picked"
  at once. An empty answer in under 700 ms now opens OneCoat's built-in file browser instead
  (`src/browse.rs`; `Pick::{Library, Pdf, Picture}` in `src/app.rs`). Without a session bus, or
  with `ONECOAT_NO_PORTAL=1`, the built-in browser is used directly.

---

## 4. Showing notes

### 4.1 Smooth ink
- **Request** (Dec 3): "Add anti-aliasing so thin ink doesn't look dotted."
- **Accepted change**: each stroke's ribbon (`src/ink.rs`, a port of xnotes' `StrokeEngine`) is drawn as a
  mesh with a feathered edge about 1 pixel wide, rebuilt for the current pixel size
  (`src/inkwork.rs`, off the UI thread). Strokes outside the visible area are skipped.

### 4.2 PDF notes show the PDF
- **Request** (Dec 3): Notes that contain a PDF showed only the strokes; they must show the PDF
  page under the ink.
- **Accepted change**: `src/pdf.rs` renders `assets/source.pdf` with hayro (pure Rust), following each
  page's `pdf_page`, turn, inserted room and margins; re-rendered sharply after zooming.

### 4.3 The highlighter never overlaps itself
- **Request** (Dec 3): One highlighter stroke that crosses itself keeps one even colour; only two
  *different* strokes add up where they cross.
- **Accepted change**: a translucent stroke is drawn as one coverage image (the union of its shape) with the
  stroke's alpha applied once (`src/inkwork.rs`, `Built::Coverage`).

### 4.4 Width of the note list
- **Request** (Dec 3): "The pages tab should be one inch wider." (The owner meant the list of
  notes, the middle column.)
- **Accepted change**: the note list starts at **316 points** wide (it was 220; +96 points = 1 inch), and
  can be dragged wider or narrower. `egui::Panel::left("pages").default_size(316.0)` in
  `src/app.rs`. The width dragged to is not remembered between runs.

### 4.5 The date under a note's title
- **Request** (Dec 4): The heading showed the time with milliseconds. Show the date, hours and
  minutes only; the time should be the **creation** date; follow the system's time zone.
  Later the same day: write the date out, in German *Dienstag, 8. November 2022* or English
  *Tuesday, 8th November 2022*; the language is a setting.
- **Accepted change**: `src/when.rs`: the note's `created` time from its manifest, converted to the
  computer's time zone, shown as the written-out date and then `HH:MM`, e.g.
  "Freitag, 4. Dezember 2026   00:00". Settings → Language: English or Deutsch (the default
  follows the system's `LANG`).

### 4.6 Version number in Settings
- **Request** (Dec 4): Show the version number in the settings.
- **Change (awaiting the owner's test)**: the first line of the Settings window reads "OneCoat <version>", e.g. "OneCoat 0.12.0" (from `Cargo.toml`), in
  the accent colour.

### 4.7 Canvases
- **Request** (Dec 4, see 7.1): new notes were canvases by default (since 0.12.0 they are
  landscape A4 notes; a canvas is made from the right-click menu).
- **Change (awaiting the owner's test)**: `.xcanvas` files (format in `docs/xnote-format/05-xcanvas.md`) are shown as one
  sheet: everything drawn plus 600 units of room around it, at least 2048 × 1536, growing in
  steps of 256 as things go past its edges (also to the left and up), on its background (grid,
  dots or lines). It opens with its drawing in view. A new canvas has a grid every 64 units. A
  canvas has no pages to add or delete, and takes no text boxes (the xnotes app drops text on a
  canvas). OneCoat has no pen yet, so on a canvas only pictures can be added.

---

## 5. Moving around: scrolling and zooming

### 5.1 Touchpad pinch zoom
- **Request** (Dec 3): "Zooming on a touchpad doesn't work." Versions 0.8.0, 0.9.0 and 0.9.1 were
  rejected: zooming stuttered and drifted (see 5.3).
- **Change (awaiting the owner's test)**: `src/pinch.rs` listens to the Wayland pointer-gestures pinch (KDE does not pass
  pinches as Ctrl+wheel). Zoom range 20 %–400 %; buttons "−", "+" and the percentage in the top
  bar.

### 5.2 Fast, smooth scrolling
- **Request** (Dec 3): "Scrolling behaviour is still a bit slow and also feels a bit jaggy" (the
  first version was rejected for this).
  (Dec 4) The scroll speed is adjustable in Settings. Keys **h j k l** scroll the note.
- **Accepted change**: Settings → scroll speed 0.25×–4× (10× since INTENTIONS 137), default 1×. Scrolling runs through the low-pass
  filter of 5.3. A flick keeps gliding and slows down. h/j/k/l scroll left/down/up/right.

### 5.3 Smooth zooming, even with uneven touchpad input
- **Request** (Dec 4): Many tests must ensure that scrolling and especially zooming are smooth even
  if the touchpad input is not; a **low-pass filter** for touchpad zoom and scroll; adjustable in
  **debug mode**, which is switched on in Settings. Later the owner sent videos and input logs
  (0.8.0, 0.9.0, 0.9.1) showing zooming that stuttered and drifted; each of those was rejected.
- **Change (awaiting the owner's test)**:
  - `src/smooth.rs`: the view follows the input through first-order filters in a row; defaults
    scroll τ = 12 ms, zoom τ = 30 ms, 2 stages; adjustable 0–120 ms in Settings → Debug, with
    "ignore scrolling while pinching" (default on). Input log: Settings → Debug.
  - 0.9.1: text no longer stalls a zoom. While zooming, text is laid out at one of a few sizes
    (eighth octaves) and scaled, instead of filling the font atlas anew each frame
    (`src/zoomtext.rs`; the worst frame went from 496 ms to 35 ms).
  - 0.10.0: the point under the fingers stays under the fingers, also on a page narrower than the
    window (the page is centred by the view itself, `src/view.rs`); a pinch stops any glide left
    over from scrolling.

### 5.4 Full screen
- **Request** (Dec 4): "Is F11 working?"
- **Accepted change**: F11 toggles full screen (changeable in Settings).

---

## 6. Editing (from Dec 4, branch `xnote-editor`, now `xnote-smart-sync`)

### 6.1 Rename notes and folders
- **Request** (Dec 4): Renaming of pages (the owner meant notes) and folders.
- **Accepted change**: double-click a note or folder, or right-click → Rename…; the name is typed in place.
  The file keeps its extension; a folder keeps its colour (its entry in `.xnote/colors.json`
  moves to the new name). Names that are empty, contain `/` or `\`, start with a dot, or are taken
  are refused (`src/files.rs`).

### 6.2 Lasso selection like xnotes
- **Request** (Dec 4): A lasso selection tool that behaves like xnotes'.
- **Accepted change**: tool **Lasso** (key S): draw a loop; everything it touches or goes round is selected;
  locked items stay out, grouped items come along. Drag to move; Delete/Backspace deletes.
  Tool **Hand** (key V): drag to scroll, click to select one item.

### 6.3 Pictures: insert, resize, paste
- **Request** (Dec 4): Insert pictures and resize them; Ctrl+V pastes them from the clipboard.
- **Accepted change**: **Picture…** (key I) inserts PNG, JPEG or WebP; dropping a picture file onto the
  window does too. Pictures are stored as PNG, as xnotes stores them. Dragging a corner resizes,
  keeping the shape (Shift stretches). Ctrl+V pastes a picture, a copied picture file, or text (as
  a new text box) under the pointer.

### 6.4 Text
- **Request** (Dec 4): Text should be insertable.
- **Accepted change**: tool **Text** (key T): click to start a text box, or click into one to change it;
  Escape or a click outside ends it.

### 6.5 Add and delete pages
- **Request** (Dec 4): Insert an empty page with Shift+I; a delete-page button with Shift+D.
- **Accepted change**: **New page** (Shift+I) adds an empty page after the one in view, the same size and
  paper. **Delete page** (Shift+D) deletes the page in view; Undo brings it back; a note keeps at
  least one page.

### 6.6 Right-click menu on folders and notes
- **Request** (Dec 4): Right-clicking a folder or a note brings up a menu to delete, rename, and
  (for folders) assign a colour.
- **Change (awaiting the owner's test)**: folder menu: Rename…, Colour (10 colours plus "No colour"), Delete…; note menu:
  Rename…, Delete…. Colours are written as `#rrggbb` to the parent folder's `.xnote/colors.json`,
  where xnotes keeps them, so the phone shows them too. (Superseded by 16: Delete no longer asks.)
  Delete asks first, then moves the file or
  folder to the desktop trash (`~/.local/share/Trash`, freedesktop Trash spec), from where a file
  manager restores it.

### 6.7 Shortcuts
- **Request** (Dec 4): Default shortcuts hand = V, lasso = S, insert image = I, insert empty page
  = Shift+I, hjkl scroll; Ctrl+, opens the settings; all shortcuts changeable there.
- **Accepted change**: all in Settings → Shortcuts (click one, press the new key; two actions never share
  a key — they swap). Defaults:

  | Action | Key | Action | Key |
  |---|---|---|---|
  | Hand | V | Undo | Ctrl+Z |
  | Lasso | S | Redo | Ctrl+Y (also Ctrl+Shift+Z) |
  | Text | T | Save | Ctrl+S |
  | Insert picture | I | Settings | Ctrl+, |
  | Insert empty page | Shift+I | Full screen | F11 |
  | Delete page | Shift+D | Search in the note | Ctrl+F, or / |
  | Scroll left/down/up/right | h / j / k / l | Find notes (magnifier) | Ctrl+Shift+F |
  | Add note (A4 landscape) | Ctrl+N | Show/hide the lists | Ctrl+Shift+B |
  | Add subfolder | Ctrl+Shift+N | Pen / Pencil / Highlighter | P / Shift+P / Shift+H |

---

## 7. Adding notes and folders, finding notes (OneNote-style, Dec 4)

### 7.1 "+ Notiz hinzufügen" / "+ Add note"
- **Request** (Dec 4): A OneNote-like "+" button to add a note; right-clicking it offers
  **import PDF** and **create note**. History of the default:
  1. First asked: default to a **new canvas**. The first version made a paged note instead and
     was rejected ("click on Add Note doesn't per default add a canvas, it adds a page"); 0.10.0
     made it a canvas.
  2. Then changed by the owner (Dec 4): "instead of making it default to a canvas note, make it
     default to a **landscape A4 paged note** if possible. It is because I need typed text."
     (A canvas takes no text boxes: the xnotes app drops text on canvases, see 4.7.)
- **Change (awaiting the owner's test)** (0.12.0): the button above the note list (Ctrl+N) makes
  an `.xnote` with **one empty A4 landscape page: 1753.94 × 1240.16 content px (297 × 210 mm at
  150 dpi)**, and `"new_page_size": {"size": "a4", "orientation": "landscape"}` in its manifest,
  so pages added later (New page / Shift+I here, or in the xnotes app) are landscape A4 too. It
  is named "Untitled" / "Unbenannt" (a number is added when the name is taken), in the folder
  shown, its name ready to be typed. `create::blank_note` in `src/create.rs`. Right-click menu:
  "New note (A4 landscape)", "New note (A4 upright)" (210 × 297 mm), "New canvas (no typed
  text)", "Import PDF…" (one page per PDF page, the PDF kept inside the note, as xnotes imports
  it). Dropping a PDF onto the window imports it too. Labels follow the language setting
  ("Notiz hinzufügen", "Neue Notiz (A4 quer)", "Neue Notiz (A4 hochkant)", "Neue Leinwand (ohne
  getippten Text)", "PDF importieren…").

### 7.2 "+ Ordner hinzufügen" / "+ Add folder"
- **Request** (Dec 4): A "+ Ordner hinzufügen" button.
- **Accepted change**: above the folder list (Ctrl+Shift+N): a new folder inside the folder chosen, its
  name ready to be typed.

### 7.3 Book icon: show/hide the lists
- **Request** (Dec 4): Something like OneNote's book icon at the top left to toggle the left
  sidebar.
- **Accepted change**: the book icon at the top of the rail (Ctrl+Shift+B) hides or shows the folder and
  note lists.

### 7.4 Magnifier: find notes in the folder
- **Request** (Dec 4): The magnifier (Lupe) searches the opened folder for notes whose **name,
  content, or text of a contained PDF** contains the typed string. It must be fast and efficient;
  take ideas from Joplin, ripgrep, pdfgrep.
- **Accepted change**: `src/finder.rs`: like Joplin, every note is read once into an index (title, text
  boxes, PDF text page by page), folded to lower case; a search is a substring scan in memory
  (the same SIMD search ripgrep's literal path uses). The index is kept on disk between runs; a
  note is read again only when its size or modification time changes. Results list the note and
  where the text was found. Separately, Ctrl+F or / searches inside the open note.

---

## 8. Saving and syncing

### 8.1 First sync logic
- **Request** (Dec 4): Keep the sync logic separate. For now: when something comes in while
  editing, try to rebase on it; otherwise let the owner resolve the conflict in the app (which
  becomes an editor in this branch).
- **Accepted change**: none — replaced the same day by 8.2. What was built: `src/sync/` (Store, Session, rebase); conflicts shown in the app.

### 8.2 Smart sync
- **Request** (Dec 4): The owner pasted a concept from another chat (`onecoat-syncbot.zip`). Think
  critically about it and its edge cases, write the plan as `sync_concept.md`, then implement it.
- **Accepted change**: `sync_concept.md` (31 edge cases) and `src/sync/`. Each edit is saved about 0.8 s
  after the last one. When the file changes elsewhere it is merged item by item against the
  version both sides started from (kept in `$XDG_DATA_HOME/onecoat/history/`). Moved items are
  recognised as moved, pages are aligned before items are compared, text in text boxes is merged
  word by word. An item changed on both sides is shown twice (theirs above yours) with a panel on
  the right to keep mine, theirs or both. Conflict copies made by sync clients (Nextcloud,
  Syncthing, …) next to the note are merged in.

### 8.3 Switching smart sync off
- **Request** (Dec 4): An option to switch the sophisticated sync off and go back to normal
  editing with manual saving, which overwrites what is on disk. The switch is in Settings and on
  right-click of the "Live · updated <date>" label.
- **Accepted change**: Settings → "Smart sync" (default on) and right-click of the label. Off: Ctrl+S
  writes the note over the file; leaving a note with unsaved edits asks Save / Discard / Cancel;
  a change on disk shows a bar to Save (mine) or Reload (theirs).

### 8.4 Explanations asked for
- **Request** (Dec 4): How git works in the sync context and why GitHub answered 403; how syncing
  works in depth.
- **Answer** (no change to the app): explained in the conversation. No git is used for syncing;
  the 403 was this container's access to the repository on GitHub, which is not the owner's.

---

## 9. Packaging

### 9.1 crane
- **Request** (Dec 4): How much would change to use crane, and is it popular? Then: "yep, then
  let's use crane".
- **Accepted change**: `flake.nix` builds with crane: the dependencies are built once as their own
  package, so a code change only compiles OneCoat again.

### 9.2 Docker Compose
- **Request** (Dec 3): Runnable with a Docker Compose file.
- **Accepted change**: `Dockerfile`, `docker-compose.yml` (the notes folder mounted, the window shown
  through the host's display).

---

## 10. Speed of opening notes (Dec 4)

- **Request** (Dec 4): After clicking a note it sometimes takes a while to load, especially
  many-page PDFs, on a powerful laptop. Explain why, and:
  1. cache notes already opened (A → B → A: A shows very fast);
  2. preload the first 4 pages of all notes in the current folder;
  3. on File → Open, preload the first page of each note in each subfolder.
- **Why it was slow** (measured): reading the note is quick (8 ms for a 150-page PDF note), but PDF
  pages are drawn in software at screen size, 40–110 ms per simple page and more for scans, on a
  single thread, and nothing was kept when switching notes. Notes with very many strokes take
  about a second to read the first time (14 MB of ink).
- **Change (awaiting the owner's test)** (0.11.0):
  - The last **8** notes opened are kept in memory as they were, with their undo history
    (`KEPT_NOTES` in `src/app.rs`); returning to one checks its file and merges outside changes.
  - Rendered PDF pages of all notes share one pool of **1 GB** (`PDF_MEMORY`; `src/pagepool.rs`):
    the pages seen longest ago make room; pages drawn in the current or previous frame are never
    dropped; preloaded pages only take free room.
  - Preloading (`src/pdfwork.rs`): the first **4** pages of each note in the folder shown
    (`PRELOAD_FOLDER_PAGES`), queued first whenever a folder is shown; when a folder is opened,
    the first **1** page of every note in it and all its subfolders (`PRELOAD_OTHER_PAGES`),
    queued after. Rendered at the current zoom, only while no page on screen waits.
  - Rendering runs on up to **4** threads (number of cores − 1).
  - Measured (150- and 84-page PDF notes): first open 73 ms; other notes of the folder 4–9 ms;
    returning to a note 0 ms; notes in a subfolder 3–10 ms. With `ONECOAT_DEBUG=1` the terminal
    prints the time from click to PDF shown.

---

## 11. The OneNote mapping in the README

- **Request** (Dec 4): Compared with OneNote, OneCoat has folders instead of sections and notes
  instead of pages; say so in the user-facing README.
- **Accepted change**: README section "Folders and notes (coming from OneNote)": Notebook = the folder
  opened (File → Open folder); Section = **subfolder** (left list); Page = **note** (middle list,
  an `.xnote` or `.xcanvas` file); Quick Notes = **Quick notes** (see 13.4). Links to
  `GLOSSARY.md`. (Until Dec 4 the README and UI said "folder" for a subfolder; changed with 13.4.)

---

## 12. Draw tools (Dec 4)

### 12.1 Pen, pencil, highlighter
- **Request** (Dec 4): "Enable me to have draw tools. For now it is sufficient to have one pen that
  can take OneNote-typical colours plus the ones present in the note (find out which colour palette
  that is), and a pencil, and a highlighter."
- **Change (awaiting the owner's test)** (version 0.13.0): three tools in the toolbar, each with a
  colour/width menu (the swatch beside the tool):
  - **Pen** (key P): an xnotes `pen` stroke, opaque, no pressure (mouse/touchpad give none;
    `pressure_enabled: false`). 16 colours: Black 000000, Grey 7a7574, White ffffff, Red e71224,
    Orange f7630c, Yellow ffb900, Green 16c60c, Turquoise 00b7c3, Blue 0063b1, Lavender 886ce4,
    Pink e3008c, Dark red a4262c, Brown 8e562e, Dark green 107c10, Dark blue 002050, Purple 5c2d91.
    Microsoft publishes no list of OneNote's pen colours; these are Windows' named accent colours,
    from which the Windows Ink / OneNote pen palette is built. Below them "In this note": the pen
    colours already used in the open note, most used first, at most 12 (not highlighter, not
    pencil). The colours in notes from the phone are xnotes' own swatches (`InkPalette`, dark
    theme: FF6B9A F2EEE6 A893FF 7DF4EA FFC247 00E676 FF5C5C 5C8CFF FF913C BEF03C 58C4FF 8E8E96
    B98257 7B8FE6 141414; light theme: D6336C 1A1726 5B3FD6 0F8A8A B7791F 1E8C45 D93030 2457E0
    E0661A 5E9A0A 0A84C2 6E6E78 8B5A2E 283C8C ECECEC). Widths 1, 2, 3, 5, 8, 12 px; default black 3.
  - **Pencil** (Shift+P): written as an xnotes `pen` stroke (xnotes has no pencil) in grey, alpha
    179 (70 %), width clamped to 1–8 px. Leads: Soft (6B) 2b2b2b, Medium (HB) 454545, Hard (2H)
    6e6e6e, and since Dec 9 Very hard (4H) 9a9a9a (INTENTIONS 97). Widths 1, 2, 3, 5, 8; default HB 2. A colour that is not grey is turned grey (the
    channels' mean).
  - **Highlighter** (Shift+H): an xnotes `highlighter` stroke, `highlighter_alpha` 0.35, width
    multiplier 1.0. Colours: yellow ffff00, lime 66ff00, turquoise 00ffff, pink ff66ff, orange
    ffa500, blue 60a0ff. Widths 8, 16, 24, 36; default yellow 16.
  - The stroke being drawn shows as it is drawn; a click draws a dot. A point is added every 0.5
    screen px. The cursor is a crosshair.

### 12.2 Pen strokes shown as pencil
- **Request** (Dec 4): "Every stroke of a pen that is saturated less than 30 % and where all
  channels have a similar weight so it does appear greyish, of an opacity of 70 % ± 20 %, and width
  between 1 and 8, recognised and rendered as a pencil stroke. You can use mip maps to make it more
  efficient to display those."
- **Change (awaiting the owner's test)**: `src/pencil.rs`. A stroke is pencil when its tool is
  `pen` and it has no `highlighter_alpha`; HSL saturation < 0.30; max channel − min channel ≤
  0.25 × max(mean, 16); opacity 50–90 % (compared in whole percent); `base_width` 1–8. It is drawn
  as one coverage image (so overlaps inside the stroke do not darken) multiplied by a tileable paper
  grain: 256×256 texels, 0.6 content px per texel (period 153.6 px), values 0.3–1; the grain has a
  2×2 box-filtered mip chain and is sampled trilinearly by the screen footprint. The coverage
  textures are drawn with mipmaps (linear).

---

## 13. The notes list and the title (Dec 4)

### 13.1 Rename from the title
- **Request** (Dec 4): A note shows its title in the notes tab and above the note content in the
  content tab; double-clicking the title in the content tab should rename the note, as right-click
  → Rename does in the notes tab.
- **Change (awaiting the owner's test)**: double-click the title above the content: a field
  (title size, 26 px × zoom) replaces it with the name selected; Enter renames, Escape cancels.
  Also F2 renames the picked note.

### 13.2 Picking notes like a file manager
- **Request** (Dec 4): One click on a note picks it (highlighted a bit darker grey); with Ctrl or
  Shift more can be picked with the arrow keys or clicks, as in a normal file manager.
- **Change (awaiting the owner's test)** (`src/notepick.rs`): click = pick only that note and show
  it; Ctrl+click = add/remove, without changing the note shown; Shift+click = the run from the last
  click without Shift; ↑/↓ move and show; Shift+↑/↓ extend the run; Ctrl+↑/↓ add the note moved
  to; Ctrl+A picks all. Picked rows: grey d2d0ce while the lists have the keyboard, dedcda after a
  click in the note. The note shown has a 3 px purple bar (7a3eb8) at its row's left. The lists
  have the keyboard after a click in them; a click anywhere else gives the keys back to the note.

### 13.3 Copy and paste notes into other subfolders
- **Request** (Dec 4): One has to be able to copy notes and insert them into other subfolders.
- **Change (awaiting the owner's test)**: Ctrl+C / Ctrl+X (or right-click → Copy / Cut) on the
  picked notes, then click a subfolder and Ctrl+V (or right-click the subfolder or a note → Paste
  here). Copy keeps the original; cut moves it (the note open stays open, saved first). A name
  already in the target gets " 2", " 3", …; nothing is ever replaced. The clipboard holds the notes
  as `file://` lines, so notes copied in a file manager can be pasted too. Delete with several notes
  picked moves them all to the trash (it asked once until 16 dropped the question).

### 13.4 Folder vs. subfolder; notes outside subfolders
- **Request** (Dec 4): "A subfolder is to OneCoat what a section is to OneNote. 'Folder' means the
  folder I open, where all my notes and subfolders are." Edge case: notes not in a subfolder are
  shown inside a folder called "Quick notes".
- **Change (awaiting the owner's test)**: (UI naming superseded by 19: "folder" and "vault".) The UI said *subfolder* ("+ Add subfolder" /
  "+ Unterordner hinzufügen", "New subfolder", dialogs). The top row of the subfolders list, which
  was "All notes (count of every note)" and showed only the notes directly in the folder, is now
  **Quick notes / Schnellnotizen (count of the notes directly in the folder)**; it is hidden while
  there are none and subfolders exist. GLOSSARY.md has folder, subfolder, Quick notes, notes tab,
  content tab, title, picked notes.

---

## 14. Pictures: right-click menu and resize cursor (Dec 4)

- **Request** (Dec 4): When a picture is selected for resizing, right-clicking it should offer copy
  and remove; while resizing, a resize cursor.
- **Change (awaiting the owner's test)**: right-click on a picture selects it (or keeps the
  selection it is in) and opens: Copy picture (Ctrl+C), Cut picture (Ctrl+X), Delete (Del). Other
  selections get Delete. Copy puts the picture's pixels on the system clipboard as an image, so
  Ctrl+V pastes it back here or in other programs. The cursor shows diagonal resize arrows (↖↘ on
  the top-left and bottom-right corners, ↗↙ on the others) over a selected picture's corner handle
  and while dragging it, and a move cross over the selection and while moving it.

---

## 15. Bugs reported

### 15.1 A new PDF note's text not found until the folder is reopened
- **Request** (Dec 4): "When adding a new PDF note containing a needle, this needle is not found
  by the search until I have reopened my xnotes folder in OneCoat."
- **Change (awaiting the owner's test)**: not reproduced (importing via "+ Add note" → Import PDF,
  then the magnifier or Ctrl+F, finds it). Two gaps closed anyway: the search in the note (Ctrl+F)
  reads the PDF text of whichever note is shown, also when the note changed while the bar was open;
  and the index of the magnifier is brought up to date whenever the folder changes on disk or a
  note is added, not only when the magnifier is opened.

---

### 15.2 A text box being typed covers the toolbar
- **Request** (Dec 5, screenshot from 0.11): while typing in a text box scrolled up past the top
  of the note, its text and dashed frame were drawn over the toolbar.
- **Change (awaiting the owner's test)** (0.14.1): the text field being typed (a floating layer
  over the note) is clipped to the note area, like everything else on the page.

---

## 16. Undo deleting notes and subfolders; no question before deleting (Dec 4)

- **Request** (Dec 4): Ctrl+Z should be able to undo the deletion of a note or folder; then the
  warning before deleting a note can go.
- **Change (awaiting the owner's test)**: Delete (right-click → Delete, or the Delete key with
  notes picked in the notes list) moves the notes or subfolder to the desktop trash at once, with
  no question (for subfolders too, as they come back the same way). Ctrl+Z (the toolbar's Undo
  too) puts the last deletion back from the trash: same place, same name (or "name 2" if the name
  was taken meanwhile; nothing is replaced), the subfolder's colour tag back in `colors.json`, the
  trash entry removed; restored notes are picked and the first shown. Ctrl+Y deletes it again.
  Ctrl+Z undoes whichever came last, the deletion or the last change in the open note; after a
  click in the lists it always undoes the deletion. Deletions can be undone back to the start of
  the session (`src/files.rs`: `trash_undoable`, `restore`).

## 17. Infos and warnings only in debug mode (Dec 4)

- **Request** (Dec 4): Make all warnings or infos be displayed only in debug mode.
- **Change (awaiting the owner's test)**: the message line above the note ("3 notes pasted",
  "Cannot rename: …", "Picture copied", …) is shown only in debug mode (Settings → Debug → Debug
  mode, or `ONECOAT_DEBUG=1`). Not affected: the sync bar and the conflict panel (they hold
  buttons to act on), the unsaved-edits question in manual-saving mode, and hover tooltips.

## 18. Installing on NixOS with flakes (question, Dec 4)

- **Request** (Dec 4): How to install OneCoat permanently on a NixOS that uses flakes, shown in the
  launcher; is a package.nix needed?
- **Accepted change**: answered in the README ("Installing it for good on a NixOS that uses
  flakes"): no package.nix; the flake already installs the desktop entry and icon; add it as a
  `path:` input of the system flake (with `inputs.nixpkgs.follows`) and its
  `packages.<system>.default` to `environment.systemPackages` (or `home.packages`); update with
  `nix flake update onecoat` + `nixos-rebuild switch`.

## 19. Naming in the UI: folder and OneCoat vault (Dec 4)

- **Request** (Dec 4): Don't call subfolders "subfolders" in the UI, just "folder". The folder
  with all the notes and folders inside is called the **OneCoat vault**, to avoid confusion.
- **Change (awaiting the owner's test)**: UI: "+ Add folder" / "+ Ordner hinzufügen", "New
  folder", "No notes in this folder", "choose a folder and press Ctrl+V"; File → **Open vault…**
  (Ctrl+O), "Browse for a vault or note…", "No vault open", the empty window says "Open your
  OneCoat vault, the folder with your notes and folders: File → Open vault, or Ctrl+O", the
  built-in browser's button "Open this folder as the vault". README's OneNote table: Notebook =
  **OneCoat vault**, Section = **folder**, Page = **note**, Quick Notes = **Quick notes** (the
  notes directly in the vault). GLOSSARY: vault, folder, folders list; "subfolder" and "section"
  noted as other words for a folder.


## 20. Formatted text boxes and Markdown typing (Dec 5, being planned)

- **Request** (Dec 5): Select text in a text box and right-click it to add formatting; take the
  kinds of formatting from the old `onecoat` branch (its ribbon: font, size, bold, italic,
  underline, strikethrough, highlight colour, font colour, bullets, numbering, indent, alignment,
  styles such as Heading 1). An OneCoat text box is split into many xnote text boxes when written
  to the note, a new box wherever the formatting changes, with correct coordinates (tested).
  A settings switch **"Type text as markdown"**: then a text box is typed as Markdown, e.g.
  `# Heading`, a paragraph, `* bullet point` / `* point 2`; written to the note is not the
  Markdown but the equivalent formatted text (heading in its own xnote box, the paragraph in
  another, the two bullets together in one). Colours in the Markdown with HTML tags, so colours
  survive switching between Markdown and formatted typing. The owner asked whether this is
  feasible and what questions there are.
- **Status: parked** (Dec 5, the owner: "for now drop the markdown idea but note it
  somewhere"). Kept here for later: a settings switch "Type text as markdown"; Markdown typed
  is written as the equivalent formatted text, colours via HTML tags
  (`<span style="color:#rrggbb">`). The splitting of formatted text into many xnote text boxes
  is not needed: formatted text goes into the flow (see 21), which the phone shows as it is.
  Note: xnotes itself has "Paste as Markdown" (CommonMark + GitHub tables, strikethrough, task
  lists, `==highlight==`, `$maths$`), so a later Markdown mode can follow its rules.

## 21. Typing into the flow, as the phone does (Dec 5)

- **Request** (Dec 5): xnotes types rich text (the owner checked: "in xnote android I can type
  text in all kinds of rich text formatting"). That is the **flow** (`flow.xml`), not the text
  boxes. "Let's keep text boxes but also add the flow. When there are already text boxes in a
  note, OneCoat needs to be able to edit them, if there is flow as well. OneCoat should by
  default use the flow. Also OneCoat should by default use Sans but allow others as well."
- **Change (in progress)**: OneCoat reads, shows, edits and writes the flow exactly as xnotes
  does (`format/FlowXml.kt`, `core/text/TextFlow.kt`, `core/text/FlowLayout.kt`): paragraphs
  with runs (bold, italic, underline, strikethrough, code, colour, highlight, size, font, links,
  maths kept as LaTeX), headings 1–6 (2.0, 1.75, 1.55, 1.4, 1.25, 1.1 × base size), bullet /
  numbered / checkbox lists, indent levels (48 px each), alignment, code lines, quotes and
  callouts, rules, page breaks, tables; margins 20 mm by default; base size 12 pt; default font
  **Sans** (on the phone Android's system sans, Roboto on most phones; OneCoat uses the same
  Roboto file the phone bundles), every font the phone ships offered too. Line height comes from
  the font (ascent + descent), as on the phone. The Text tool types into the flow; a click on an
  existing text box edits that box. Formatting: select text, right-click.
- **Shown since 0.21.0 (awaiting the owner's test)**: the flow is read from the note, laid out
  on its pages past a cover (`flowview.rs`) and drawn under the page's items (`flowdraw.rs`), in
  the phone's font files registered with egui one file at a time (variable families draw bold
  from the same file at weight 700; a family without italic is slanted). Text without a colour
  is (28, 28, 28) on light paper, as the phone draws it in its light theme, and light on dark
  paper. Search finds the flow's words.
- **Typing since 0.22.0 (awaiting the owner's test)**: with the **Text** tool on a note with
  pages, a click puts the caret into the flow (`flowtype.rs`, `flowedit.rs`); a click below the
  end adds empty lines down to it, so typing starts where clicked; a click on a checkbox ticks
  it; a click into an existing text box still edits that box (double-click with other tools). A
  canvas has no flow, so there the Text tool says so. Keys as in a text editor: arrows,
  Ctrl+arrows by word, Home/End, Ctrl+Home/End, Shift extends the selection, drag or
  double-click selects, Backspace/Delete (Ctrl: a word), Enter (on an empty list item or quote
  line it ends the list or quote), Tab / Shift+Tab indent, Ctrl+A, Ctrl+B/I/U, Ctrl+C/X/V (plain
  text), Escape leaves. Typing goes on in the style before the caret; Ctrl+B with nothing
  selected makes what is typed next bold. **Right-click** a selection (or at the caret): Bold,
  Italic, Underline, Strikethrough, Code; Text colour, Highlight, Size, Font (Sans first, the
  phone's 19 families); Paragraph (Body, Heading 1–3); List (none, bullets, numbers,
  checkboxes); Align; Quote; Cut, Copy, Select all. Every change is written to `flow.xml` in the
  note and saved like other edits; **Undo** takes back a word at a time (a word, an Enter or a
  pause of 2 s ends a step), a format change is one step. When the phone and OneCoat change the
  flow at the same time, the later save wins for the flow (the rest of the note merges as before).
  New text boxes are not made on pages any more: the Text tool types into the flow.
- **Question answered** (Dec 5): the note format has no line-spacing setting for the flow; line
  distance follows the font (table of the phone's fonts: Ubuntu 1.12 em … Source Sans 3 1.42 em
  per font size; Roboto 1.17 em).


## 22. Stroke eraser (Dec 5)

- **Request** (Dec 5): "also add a stroke eraser tool to onecoat".
- **Change (awaiting the owner's test)**: toolbar button **Eraser**, key **E** (changeable in
  Settings). It works like the phone's eraser in stroke mode (`EraseRule`): every stroke, shape
  outline or tape its circle touches is removed whole; a dropped colour fill is taken when wiped
  inside; pictures, text boxes and locked items are never erased. The circle has a 10 px radius
  on screen at any zoom and is drawn in place of the pointer. OneCoat sweeps the circle along
  the pointer's path, so a fast wipe can't jump over a thin line. Wiped items vanish at once;
  the deletion is written when the eraser lifts, as one Undo step (Ctrl+Z brings back the whole
  wipe). A single click erases under the circle too.

## 23. A OneNote-like top bar with icon buttons (Dec 5)

- **Request** (Dec 5): Make the top bar more OneNote-like; look at the old branch's screenshots
  (the `onecoat` branch's OneNote mock: a tab row Home / Insert / Draw / View / Help over a
  ribbon of small icon buttons in groups), but never make UI for something that doesn't work
  yet. Hovering a tool keeps showing its shortcut. Buttons more OneNote-ish and icon-like.
- **Change (awaiting the owner's test)**: two rows. **Tab row**: OneCoat, **File** (drawn as a
  tab; Datei in German) with its menu (open vault/note, browse, recent, **Settings…** added,
  Quit), tabs **Draw / Insert / View** (Zeichnen / Einfügen / Ansicht), the chosen one
  underlined in the accent purple; on the right the Saved/Unsaved label and the Live status.
  **Ribbon** (44 px): Undo and Redo first in every tab, then: Draw = Type, Lasso, Hand, Eraser |
  Pen, Pencil, Highlighter (a strip in each brush's colour under its icon) + colour/width of the
  tool in use | Delete (only with a selection); Insert = Picture, New page, Delete page (icon and
  word, pages only for notes with pages); View = zoom out, zoom %, zoom in | full screen, lists
  (shaded while shown). Icons: the xnotes app's line icons (`XnotesIcons.kt`, Lucide/Feather,
  24-unit grid) plus Lucide's hand, pen nib and pencil, drawn at 1.75-unit lines for the screen's
  pixel density. The tool in use is shaded lilac with a purple icon; hover shades grey; tooltips
  "Name (shortcut)". Left out because nothing behind them works yet: Home (clipboard, font,
  formatting, styles) and Help. The Draw tab is shown first.

## 24. Pencil that looks like graphite (Dec 5)

- **Request** (Dec 5): render the pencil lines like the owner's photo of grey graphite scribbles
  on white paper; compare on a fresh note, with a bigger pen size, zoomed in, first recreating
  the photo's strokes as vectors so it is comparable; use octaves and turbulence, Perlin noise and
  little snippets copied from the reference texture, getting pixelwise close, with an update on
  each try. A second reference: pencil strokes on rough grey recycled paper. Paper is never
  perfectly even, so there are artefacts that follow the paper's texture. Try 7 needed more
  high-frequency artefacts. The stroke should get darker the harder it is pressed; try 9 was
  not dark enough.
- **Accepted change** (Dec 5, "like this it looks good"; the pressure demo at 0.2, 0.5, 1.0
  and a 0→1 ramp): each pixel is placed in the stroke's own frame (distance and side off the
  centre line, length along it).
  - Core and edges: a dense core thinning to soft edges (from 0.45 to 1.1 half widths); the
    edge wanders by 10 %.
  - Ends: the set-down end fades over 2 half widths; the lifted end trails off over 3 half widths
    and narrows by 40 %.
  - Grain, in this order:
    - streaks along the stroke (3 octaves of Perlin, 8 × 1.6 content px);
    - the paper's tooth, fixed on the page (1.5 content px);
    - strips of grain cut from the first photo (×1.1); replaced in 0.17.1 by strips cut from the
      owner's own photo (see 26);
    - bumps cut from the second photo's paper, fixed on the page (0.8 content px a texel, ×0.12);
    - broad unevenness (±6 % over 30 content px);
    - flecks of 0.5 content px, half round and fixed on the page, half dragged along the
      stroke (×0.45).
  - Pressure: graphite darkness goes from 0.45 at no pressure to 1.55 at full pressure, and the
    width from 0.8 to 1.2 of the stroke's own. A mouse draws at pressure 0.5.
  - Opacity: the stored 70 % opacity is drawn as full graphite (max 0.6 of the paper covered at
    pressure 0.5).
  - While still being drawn, a pencil stroke is a plain line at 45 % (the graphite's measured
    average); its grain comes when it is put down.

## 25. Pencil that renders fast (Dec 5)

- **Request** (Dec 5): "now think how can we make this render fast and optimize it".
- **Change (awaiting the owner's test)**: the same look (the test page's pixels match the
  earlier renderer to 0.05 of 255 on average), built much faster:
  - Per stroke, what is the same for every pixel (mip levels, noise octaves, the width and end
    fades along the stroke) is worked out once.
  - Perlin noise reads its gradients from a table instead of computing sines and cosines.
  - The image is built in bands of 32 rows; a large stroke's bands are shared out between
    cores.
  - The ink worker builds several strokes at once (all cores but one), nearest first.
  - Pencil is never built finer than 0.25 content px a pixel (400 % zoom); further in, it is
    magnified, which looks the same (mean difference 0.7 of 255 at 800 %).
  - After an edit only the strokes it changed are built again, not the whole note, so a new
    stroke has its grain within a fraction of a second.
  - Timings for a page of 240 pencil strokes:

    | Zoom | Before | After |
    |---|---|---|
    | 100 % | 363 ms | 53 ms |
    | 200 % | 1.5 s | 0.15 s |
    | 400 % | 7.1 s | 0.54 s |
    | 800 % | 25.5 s | 0.53 s |

    Measure with `cargo run --release --example pencilbench`.

## 26. Publishable under GPL-3.0: notices, and only the owner's own photo (Dec 5)

- **Request** (Dec 5): a license audit — can everything be published under GPL-3? Where code is
  taken from others, under which license, with a Mermaid diagram of what is used. Then: add the
  third-party notice and the xnotes MIT notice. Of the two pencil reference photos, the first
  (grey scribbles on white paper) is not the owner's; the second (strokes on grey recycled
  paper) is.
- **Change (awaiting the owner's test)**:
  - `LICENSE_AUDIT.md`: the audit and the diagram. Everything is permissive and GPL-3.0
    compatible.
  - `THIRD-PARTY-NOTICES.txt`, generated by `tools/third_party_notices.py`, holds:
    - the xnotes MIT notice (Copyright (c) 2026 Shardul Vikram Singh);
    - Lucide (ISC) and Feather (MIT);
    - the fonts in the binary (UFL, OFL, MIT);
    - all 239 linked crates with their license files. Crates that ship no license file get the
      standard texts with their authors.
  - Every file ported from the xnotes app names it, and its MIT notice, in its header. So do
    `lib.rs`, `--help` and the README's License section.
  - The Nix package installs `LICENSE` and the notices to `share/doc/onecoat-viewer/`, and so
    does the Docker image. The Docker build now also copies `assets/`, which the program embeds.
  - The pencil grain no longer comes from the first photo. `tools/pencil_grain.py` cuts it from
    four traced strokes in the owner's photo, at 1 photo pixel a texel, smoothed 3.5 texels along
    the stroke into drag streaks, at the strength the look was tuned with (18.8 grey levels).
    The paper bumps were already from that photo.

## 27. Pencil: crossings, a pressed-in groove, crisper grain, glints (Dec 5)

- **Request** (Dec 5):
  - A pencil stroke that crosses itself should get darker at the crossing, as two strokes do;
    show one crossing itself heavily many times.
  - A really soft effect of the paper pressed down in 3-D where pencil lines are drawn.
  - The lines still look a bit too blurry.
  - A pencil line should have a few more white, reflecting pixels.
  - The overlapping effect should be a bit stronger.
- **Change (awaiting the owner's test)**:
  - **Crossings:** every pixel keeps the nearest point of up to two passes of the lead. Points
    more than 3 × (1.3 half widths + 1 pixel) apart along the stroke count as different passes,
    so a turn is one pass and a crossing is two. The two layers combine like separate strokes,
    1 − (1 − a)(1 − b), plus 0.5 · a · b, so graphite on graphite darkens a little more.
  - **Groove:** the line's coverage, blurred twice over 0.7 half widths, is a dent 0.6 content px
    deep, lit from the top left. Its upper-left wall is shadowed and its lower-right wall lit, at
    most 25 % black or white over the paper. On white paper only the shadow shows; on tinted
    pages both. Pencil textures now carry their own colour, graphite over that light and shade.
  - **Crisper:**
    - a firmer edge: the core thins from 0.6 to 1.0 half widths (was 0.45 to 1.1);
    - the photo grain drawn finer (0.5 content px a texel) and weaker (×0.7);
    - finer flecks (0.4 content px, ×0.6) and tooth (1.0 content px).
  - **Glints:** bright flecks of clean paper, ×1.2.

## 28. The phone's fonts ship as files next to the program (Dec 5)

- **Request** (Dec 5): the flow text uses the phone's fonts (19 families, 18 MB). After weighing
  files next to the program against fonts built into it, the owner chose files next to the
  program.
- **Change (built in 0.20.1)**: one folder per family, each with its `LICENSE.txt`:
  `<family>/regular.ttf`, `bold.ttf`, `italic.ttf`, `bolditalic.ttf`, as in the phone's
  `assets/fonts`. Where it goes:
  - Source zip and repository: `onecoat-viewer/fonts/`, an unchanged copy of the app's
    `assets/fonts` (the zip grows by about 18 MB). The plan was to read them from
    `../app/src/main/assets/fonts/` instead, so they aren't stored twice, but the zip and the
    Nix build have nothing outside `onecoat-viewer/`, which broke `nix run .` (see 37).
  - Nix package: `$out/share/onecoat-viewer/fonts/`.
  - Docker image: `/usr/local/share/onecoat-viewer/fonts/`.
  - The program looks, in order (`flowview::fonts_dir`):
    1. `$ONECOAT_FONTS`;
    2. `fonts/` next to the program, then `../share/onecoat-viewer/fonts/` from it;
    3. `~/.local/share/onecoat-viewer/fonts/`;
    4. the source tree's `fonts/`.

    Without fonts, flow text is measured on estimates and drawn in egui's built-in font.
  - The font licences (all SIL OFL 1.1, Ubuntu and Ubuntu Mono the Ubuntu Font Licence) are in
    `THIRD-PARTY-NOTICES.txt`; the full texts stay beside each family.

## 29. Pencil strokes look like graphite while they are drawn (Dec 5)

- **Request** (Dec 5): "please make pencil strokes render live while drawing. this is a necessary
  design choice to ensure user experience."
- **Change (awaiting the owner's test)**: the wet pencil stroke (see GLOSSARY) is built as graphite
  while the pen is down, the same look it has once put down.
  - The stroke is built on its own thread (`inkwork::WetWorker`), so drawing never waits for it.
    It always builds the newest points and skips the ones in between.
  - The few newest points not built yet are drawn as a plain grey line, until the next build
    catches up (usually a frame or two later).
  - While being drawn, the stroke's end isn't faded as a lifted pencil is; the fade appears when
    it is put down.
  - A very long stroke is built at most 3 million pixels big while it is drawn (a bit coarser
    when zoomed in far); when it is put down it is built at full detail.
  - Once put down, the live image stays on screen (up to 3 s) until the finished stroke is ready,
    so the stroke never flashes back to a plain line.

## 30. Pencil tuned to the owner's photos; a deposit model from the physics (Dec 5)

- **Request** (Dec 5): "Use these as reference and try to optimize the pencil appearance a bit
  more" (three of the owner's own photos of pencil swirls).
- **Change (awaiting the owner's test)**: the look model is darker and more even in the core,
  with fewer and smaller white flecks, a hairy edge, and grain that still shows where pressed hard.
  The values: glint 0.7 from 1.0, fleck 0.6, photo 0.65, dark_to 1.6, uneven 0.03, overlap 0.7;
  new: fuzz 0.15 (the edge pulled in and out by fine grain), knee 0.75 (graphite saturates softly
  past 75 %).
- **Request** (Dec 5): hard pressure is darker and more even, light pressure grainier. Model the
  pencil as a weighted sum of the paper's shape and bumps, the pencil's colour, the pressure
  (mountain tops only, or valleys too), and a stroke crossing itself in a new direction laying
  new graphite. Compare with recent research, model it, and show the result.
- **Change (awaiting the owner's decision)**: a deposit model (pencil_model.md, `src/tooth.rs`),
  built beside the look model and switched off (`physical: false`) until the owner chooses.

## 31. The deposit model improved, a blend, valley shadow and highlights (Dec 5)

- **Request** (Dec 5): the scientific model already looks better; improve it. Only if that brings
  it closer to real pencil, make hard-pressed lines darker and more even. Also try a linear
  blend of both models. Then: "both is too light still … a fake shadow … light falls in from
  left top direction setting shadow to some valleys in the mountain that is paper", and "add some
  fake specular reflection to the mountain tops when pressure gets high".
- **Change (awaiting the owner's choice)**: the deposit model now has:
  - load 0.35 → 1.2;
  - smear 1.8, only from load 0.55 up;
  - valley shadow 1.2, lit from the top left;
  - specular highlight 0.4, on light-facing peaks under a heavy load;
  - `blend`, a linear mix with the look model.

  Measured on the close-up: the hard-pressed core is as dark relative to the paper as in the
  owner's spiral photo. Still switched off (`physical: false`) until the owner chooses deposit,
  look, or a blend.

## 32. One crisp edge, one frayed edge: the pencil is tilted towards the hand (Dec 5)

- **Request** (Dec 5): "your pencil lines look ausgefranst on both sides. mine only on one side.
  this comes from how a pencil is held … left handed people hold it from the topleft which
  results in concise contrast on the southeast side of a line while the northwest side of a line
  is more ausgefranst."
- **Change (awaiting the owner's test)**:
  - Each side of a line gets the lead's edge facing it. Away from the hand the edge is crisp:
    it falls off between 0.88 and 1.02 half widths in the deposit model (0.88 to 0.98 in the
    look model).
  - On the hand's side the edge frays: 0.3 to 1.75 half widths (0.32 to 1.3), with the fibre
    fuzz only there.
  - A line running towards the hand frays a little on both sides.
  - Defaults: `hand` 225° (up-left, the owner's left-handed hold), `lean` 0.8. It works in both
    models.
- **Open**: a Settings choice (left- or right-handed, or the angle) if the owner wants one.

## 33. Little pressure, a thinner line (Dec 5)

- **Request** (Dec 5): "a pencil that has not a lot of pressure is likely giving a thinner line
  then in your example. Build this into the aspects and make it so".
- **Change (awaiting the owner's test)**:
  - Aspect 5 in pencil_model.md.
  - The line's half width is × (0.45 + 0.75 × pressure^0.7) in both models. That is 0.45 at no
    pressure, 0.91 at a mouse's 0.5, 1.2 at full; before it was 0.8 → 1.2.
  - A mouse's lines are a little thinner than before (0.91 instead of 1.0).
  - The image round a stroke now reaches 2.15 half widths, so the frayed edge of the tilted lead
    is never cut off.

## 34. Pencil on the graphics card, behind a setting (Dec 5)

- **Request** (Dec 5): pencil may be at most 3× as slow as pen. Then: "yes you can build the
  pencil on the graphics card but it has to be able to be toggled off in settings and per
  default it should be off for i am not sure if my graphics card is correctly supported and it
  should not crash. if "use GPU for strokes" is on all kinds of strokes are allowed to be
  rendered on GPU".
- **Change (awaiting the owner's test)**:
  - Settings → Drawing → **Use GPU for strokes**, off by default (`gpu_strokes` in
    settings.json).
  - When on, the ink workers only make each pencil stroke's **plan** (its segments and look
    numbers, quick); the window has the card draw it with a shader (`src/gpupencil.rs`) that
    runs the same steps as the processor, then reads the image back. Same for the stroke being
    drawn (wet).
  - At most 8 ms of card drawing a frame; the rest waits for the next frames.
  - Never a crash on a card that cannot: no OpenGL 3 / ES 3, a shader that fails, a framebuffer
    it cannot draw to, any GL error or a panic make OneCoat draw on the processor for the rest
    of the session. Settings then says why. Large images are drawn in 512 px blocks so no draw
    runs long enough for a driver to give up. `ONECOAT_GPU_BREAK=1` simulates a failing card.
  - Same image: against the processor, every pixel within 2 of 255 levels (look model, deposit
    model and the 50/50 blend, at 100, 200 and 400 %; `examples/gpucheck.rs`).
  - Pen strokes were already drawn by the card (meshes); translucent ink is not moved yet.
- **CPU speed-up before it** (same image, 0.07/255 mean difference): one page of 240 strokes on
  one thread 310 → 255 ms at 100 %, 1040 → 861 ms at 200 %, 1590 → 1527 ms at 400 %.
- **Not measured yet**: speed on a real graphics card. Here only Mesa's software renderer
  exists, which is no faster than the processor.

## 35. Crossings darken less (Dec 5, after 0.18.0)

- **Request** (Dec 5): "right now it looks too overkill dark when the same strokes overlaps or
  two different ones … the darkening due to overlap should reduced for 30% compared to
  currently. (it has to be noticable but not in an unrealistic way) do this only after the next
  release".
- **Change (awaiting the owner's test)**, after 0.18.0:
  - Where a stroke crosses itself, only part of what the second pass adds over the darker pass
    alone is kept: `cross` = 0.48 (1 was 0.18.0). Measured against a single line, a crossing now
    darkens 70 % as much as before (66 % in the deposit model), and stays clearly visible.
  - Card and processor draw it the same (within 2/255).
- **Two different strokes** (the owner: "yep thats okay for now build it"; first only with the
  card in 0.19.0, on the processor too since 0.20.0, see 36):
  - With "Use GPU for strokes" on, pencil strokes drawn one after another on a page are
    composited together on the card. It draws them laid over each other as usual and the
    darkest per pixel, and keeps `BETWEEN` = 0.3 of what layering adds over the darkest.
  - Measured against a single line, an overlap darkens 70 % as much as before at a mouse's
    pressure (light pressure about 81 %, hard 55 %); a test measures it.
  - Anything drawn between two pencil strokes (pen, text, pictures) ends the run, so the order
    stays as it was.
  - If the card cannot, strokes are laid over each other plainly, as before; Settings says why.
  - With the setting off, overlaps of different strokes are as before.

## 36. The card and the processor draw the same (Dec 5, the release after 0.19.0)

- **Request** (Dec 5): "but in the release after that gpu has to render the same appearance as
  cpu."
- **Change (awaiting the owner's test)**, 0.20.0:
  - Overlapping pencil strokes are composited on the processor (`src/layering.rs`), whoever
    drew the strokes. 0.19's compositing on the card is gone. So the overlap of two strokes
    darkens 30 % less with the setting on *and* off.
  - Every pencil image now lies on whole pixels, so the strokes of a cluster share one grid.
  - Pencil strokes drawn one after another form a run; within it, strokes whose images overlap
    (directly or through others) form a cluster, drawn as one image. Anything else drawn
    between them ends the run.
  - A cluster is made about 0.1 s after its strokes' images arrive, one page a frame. Until
    then, and while a stroke of it is moved, erased or resized, its strokes are drawn plainly.
  - Checked: the same note shown with the setting on and off is pixel-identical (only the clock
    in the status line differs).

## 37. `nix run .` failed in the flow font tests (Dec 5)

- **Report** (Dec 5): `nix run .` on the 0.18.0 zip stopped in the build's tests:
  `bold_measures_wider_than_regular` and `faces_map_to_the_phone_font_files` failed. The owner
  asked why, whether later versions are affected, and to fix it so the tests pass.
- **Why**: the flow tests measured with the phone's fonts from `../app/src/main/assets/fonts`,
  a folder of the xnotes repository. The zip (and so the Nix build) holds only
  `onecoat-viewer/`, so the fonts weren't there; without them every face measures on the same
  estimates, and bold came out as wide as regular. 0.19.0 and 0.20.0 fail the same way (checked
  on the 0.20.0 zip).
- **Change (awaiting the owner's test)**, 0.20.1: the fonts ship in `onecoat-viewer/fonts/`
  (see 28), the tests read them there, and the Nix package and Docker image install them.
- **Also asked**: rich text (the flow, see 21) soon, "at least v0.20 comes with flow and rich
  text". 0.20.0 had already shipped without it, so 0.21.0 shows it and 0.22.0 types into it.
- **Checked** (Dec 5): `nix build` of 0.20.1 with the owner's pinned nixpkgs and crane builds
  and passes all its tests (333, in release mode).

## 38. `nix run .` of 0.22.0 failed in an ink test (Dec 6)

- **Request** (Dec 6): "why does this fail? pls fix it" — `builds_every_stroke_in_the_order_asked`
  (tests/inkwork.rs) failed in the Nix build on the owner's computer.
- **Cause**: the stroke shapes are built by one thread per core but one; strokes are *taken* nearest
  first, but each comes back when it is *done*. The test asked for 20 strokes and expected the
  first 10 back to be (nearly) the first 10 asked. On a computer with many cores nearly all 20 are
  built at once and come back in whatever order they finish (the 4 translucent ones take longer),
  so the test failed there and passed on the 4-core build machine. OneCoat itself was right; the
  test depended on the number of cores. It has been in every version since the ink was built on
  several threads.
- **Change (awaiting the owner's test)**, 0.22.1: the ink worker can be started with a given number
  of threads (`InkWorker::with_threads`; the window still uses all cores but one). The order is
  now tested with one thread (exactly the order asked), and every stroke coming back once with 2,
  7 and 32 threads. The whole suite also passed three times on a fully loaded processor.

## 39. Debug builds (Dec 6)

- **Request** (Dec 6): "keep building in debug mode. otherwise i think build time increases and we
  dont want that. Instead tell me how i can build in debug mode as well."
- **Change (awaiting the owner's test)**: Claude keeps testing with debug builds (`cargo test`)
  as before. The flake gained a second package and app, **`debug`** (`nix run .#debug`, `nix build
  .#debug`): the same program and tests built with Cargo's `dev` profile. `nix run .` stays the
  optimized build, and its derivation is unchanged (so nothing is rebuilt). README "A debug
  build" also shows `nix develop` + `cargo run` / `cargo test`, which recompile only what changed.
  Shipped in 0.22.2 (Dec 6, asked for: "zip it as 0.22.2"); checked: `nix build .#debug` passes all
  365 tests in about 5 minutes.

## 40. A pen stroke after a pencil stroke (Dec 6)

- **Report** (Dec 6, with a screen video): "i did some pencil strokes in various sizes and then a
  pen stroke. now while drawing a pen stroke the last pencil stroke is highlighted in dark and when
  the pen stroke is finished it is not highlighted anymore and the pen stroke appears. desired
  behaviour is of course, that a pen stroke is drawn directly and independently of the pencil
  stroke."
- **Cause**: while a pencil stroke is drawn, its graphite is built on a thread and shown as a
  "wet" image; after it is put down the image is kept (up to 3 s) until the stroke's own shape is
  ready. The drawing of *any* stroke in progress used that image, not only the pencil's: during
  a pen stroke the last pencil stroke's image was painted again over that stroke (twice as dark),
  and the pen's line was only drawn past as many points as the old image had, so it was missing
  until put down. Since 0.17 (the wet pencil).
- **Change (awaiting the owner's test)**: the wet image is drawn only while the pencil stroke it
  belongs to is being drawn (`Wet::live`); the stroke just put down keeps its image as before.
  Tested in `app.rs` (`wet_tests`) and in the window: during a pen stroke after a pencil stroke
  the pencil keeps its grey and the pen line follows the pointer.

## 41. Click anywhere in the flow and write there (Dec 6)

- **Request** (Dec 6): "when i click anywhere in the flow the cursor must go to the typable
  position nearest to the click coordinates (inserting tabs and if necessary spaces on the fly)
  to simulate the freedom of writing anywhere that we had when using text boxes. (for this we
  also need that after clicking somewhere and starting writing after a carriage return, we stay
  as indented as the clicked position was and dont automatically return to the real start of the
  flows line." To be done before the coming release.
- **Today**: a click below the flow's end adds empty lines down to it (0.22); a click right of a
  line's end, or into an empty line's middle, puts the caret at the line's end / start.
- **Thoughts so far (to settle when building it)**:
  - A click past a line's end, or on an empty line, fills the gap with white space up to the
    click, so the caret lands where clicked; a click inside existing text still goes between the
    nearest characters.
  - On the phone a tab is as wide as a space (the phone's layout measures `\t` as a space, and
    OneCoat measures as the phone does), so tabs would not reach the clicked spot on the phone.
    So the gap is best filled with **spaces** (exact to about a space's width in that font), or
    with the paragraph **indent** (48 px steps, which the phone draws the same) plus spaces for
    the rest. Tabs only if the phone gets tab stops.
  - **Decided** (Dec 6, the owner: "yes use paragraph indent instead of tabs!"): the gap is filled
    with the paragraph indent (48 px steps, as many as fit before the click) and spaces for the
    rest; no tabs.
- **Change (awaiting the owner's test)**, 0.23.0, as decided above: with the Text tool, a click
  past a line's end, into an empty line or below the flow's end shows the caret where clicked
  (to the nearest space). What that takes (the empty lines down to it, the indent steps on an
  empty plain line, the spaces) is written with the first letter typed, as one Undo step with
  that word; a click and nothing typed, or a click or arrow key elsewhere, leaves the flow as it
  was. A line with text keeps its indent (only spaces are added after its text); list items,
  quotes and headings get spaces only; centred and right-aligned lines and tables keep the old
  click (nothing to fill). Clicks right of the margin stop a little inside it. A click less than
  most of a space past the text is a click at its end. **Enter** goes on in the same column:
  the new line gets the indent and spaces that reach it, written in the style they were
  measured in so they are as wide; on a plain line that starts with spaces, Enter keeps as many
  spaces (as code editors do). Lists, quotes and headings keep their own Enter (21).
  - The white space is only written once something is typed: a click and nothing typed leaves
    the flow as it was (no trailing spaces left behind).
  - "Stay as indented": Enter on such a line starts the next line at the same distance — with
    the same indent and leading spaces, as code editors do — so writing goes on in a column. It
    must not change what Enter does in lists, quotes and headings (21).
  - Undo takes the inserted spaces back with the first word typed.
  - **Request #b** (Dec 6): "my intention is to imitate the behavior of boxes as good as
    feasible using the flow [...] #a keep the indent of clicked position when cariage return
    comes (done already) #b do not push down already existing text in a line". Drag-and-drop
    boxes are not wanted (too much effort). Owner confirmed (Dec 6) the example: "dog"
    with "hello" typed to its right, "catfish" on the next line — Enter after "hello" moves
    the caret into the "catfish" line at the column (spaces filled in) instead of pushing
    "catfish" down; Backspace at that column goes back up without joining the lines.

## 42. How each release is checked (Dec 6)

- **Request** (Dec 6): "use the cheaper split as the rule. also do the release build after you
  sent the zip [...] while it runs execute the debug build and try out some edge cases that the
  app doesnt cover. (ask me which kind of edge cases are important to test first everytime)"
- **Rule (from 0.23.0 on)**:
  1. While developing: `cargo test` (debug build) and clippy.
  2. Before a zip is sent: `nix build .#debug` from inside the zip, with the owner's pinned
     nixpkgs and crane (catches what packaging breaks: files missing from the flake, a stale
     `Cargo.lock`, the build sandbox). The zip is sent when it passes.
  3. After sending: the release Nix build (`nix build .`, what `nix run .` runs) from the zip;
     a failure there is reported and fixed in a follow-up.
  4. Meanwhile: edge cases the app does not cover yet get unit tests (fixing what they find);
     the debug build is run in the window where a test cannot show it.
- **Changed** (Dec 8, 0.28.0): "from now on always send the zip before you start the debug
  build and release build". Step 2 no longer holds the zip back: the zip is sent as soon as it
  is made, then `nix build .#debug` and after it `nix build .` run from it, and their results
  (tests passed, or what failed and the fix) follow in a later message.
- **Added** (Dec 8, after 0.28.0 failed a test on the owner's machine that passed here): tests
  never depend on when files were written (note order is tested with fixed `created` times in
  the manifest); and before the Nix builds `cargo test` runs once more with the temp folder on
  another filesystem and one test thread, to catch "passes here, fails there" tests.
- **Changed** (Dec 6, after 0.24.0): "actually dont ask me every time for edge cases or at least
  dont make propositions. the things u list are usually worth having unit tests and if they
  dont then you should build some instead if nothing is pressing ask me nothing". Claude no
  longer asks which edge cases to try: it writes unit tests for the ones worth having, and asks
  nothing when nothing is pressing.

## 43. Edge cases tried after 0.23.0 (Dec 6)

- **Request** (Dec 6): "actually test all of them" — the phone round trip, click anywhere, ink,
  and long or damaged notes. Then: "stop the tests you are running (finish started tests tho
  first)".
- **Found and fixed (awaiting the owner's test, in the next zip)**:
  - A click below the last line before a page break wrote the typed text onto that line. Now a
    click past a line's end only counts when it is at that line's height.
  - Redo (and undo) left the caret where it was. It now goes to the end of what changed.
- **Found fine**:
  - Phone round trip: a note edited here and re-written by the phone's own code is
    byte-identical; 200 random flows give no difference in meaning.
  - Damaged `flow.xml` (cut off anywhere, random bytes, deep nesting, entity bombs, huge
    counts, odd page sizes) reads, lays out, paints and takes typing without a crash
    (`tests/flowrobust.rs`).
  - Ink edge cases.
- **Open questions for the owner**:
  - Ctrl+Z during a stroke undoes the previous stroke while the current one goes on. Keep that?
  - Typing cost on very long flows (about 40 ms per key at 118 pages, 115 ms at 393 pages in
    the release build). Could be cut by caching line breaking per paragraph.

## 44. Security audit of the repository (Dec 6)

- **Request** (Dec 6): "Afterwards do a security audit of the repo", then "put the security
  audit in the backlog for now".
- **Backlog**: not started.

## 45. Shortcuts for headings (Dec 6)

- **Request** (Dec 6): "first add shortcuts for heading 1,2,3 ( ctrl+1,2,3 )" (before #b of 41).
- **Change (awaiting the owner's test)**: while typing in the flow, Ctrl+1, Ctrl+2 and Ctrl+3 make
  the caret's line (or every line the selection touches) heading 1, 2 or 3, as the right-click
  Paragraph menu does, which now shows the shortcuts. The same shortcut on lines that already
  are that heading turns them back into body text. A heading is a whole line of the flow: on a
  line where text was written to the right by clicking there, the whole line becomes the heading.

## 46. Deleting to a line's start or end (Dec 6)

- **Request** (Dec 6): "make it so that Ctrl + backspace or Ctrl + u deletes everything in a flow
  line backwards from caret while Ctrl + K deletes everything in a line from cursor onward".
- **Changed again** (Dec 7, entry 58): Ctrl+Backspace deletes a word back again; only Ctrl+U
  deletes back to the line's start.
- **Change (awaiting the owner's test)**: in the flow, Ctrl+Backspace and Ctrl+U delete from the
  caret back to the start of the line shown (a wrapped paragraph loses only that line's part);
  Ctrl+K deletes on to its end. At that edge already, they act as Backspace or Delete (join with
  the line above or below). With a selection they delete the selection.
  - Ctrl+U was underline: underline moved to **Ctrl+Shift+U** (and stays in the right-click menu).
  - Ctrl+Backspace was "delete a word back": that moved to **Alt+Backspace**; Ctrl+Delete still
    deletes a word on.

## 47. Formatting shortcuts take the part of the line (Dec 6)

- **Request** (Dec 6): "clicking in a line and doing any formatting shortcut will per default
  result in applying this formatting to the whole line unless paragraph space or tabs are
  seperating it — some<clicked here> text 1 <paragraph space> some text 2 [...] There will be a
  setting to switch that off. in the example formatting will only be applied to some text 1".
  Then: "however when selecting text and applying formatting shortcuts this will apply ofc only
  to selected text".
- **Change (awaiting the owner's test)**: with nothing selected, Ctrl+B, Ctrl+I and Ctrl+Shift+U
  format the part of the shown line around the caret: up to a tab or a wide space (two or more
  spaces, as writing anywhere (41) leaves between parts), without the spaces at its ends. When
  all of that part has the format already, it is taken off; else put on (a partly bold part
  becomes all bold). Between parts, on an empty line or at a spot clicked in empty space, the
  shortcut sets how the next letters are typed, as before. A selection is formatted as it is.
  - Setting: Settings, Text, "Formatting shortcuts take the part of the line" (on by default;
    off: the shortcuts only set what is typed next).
  - Only the shortcuts: the right-click menu still formats the selection or what is typed next.

## 48. Triple click selects a line (Dec 6)

- **Request** (Dec 6): "tripple click should select a whole line btw".
- **Change (awaiting the owner's test)**: a triple click with the Text tool selects the line shown
  (from where Home goes to where End goes; in a wrapped paragraph, that one line).

## 49. Dragging selected text (Dec 6)

- **Request** (Dec 6): "selected text should be able to be dragged somewhere else".
- **Change (awaiting the owner's test)**: with the Text tool, a press on the selected text and a
  drag moves it; a marker shows where it lands; letting go puts it there with its formatting,
  still selected. Ctrl held when letting go copies instead. A drop into empty space (past a
  line's end, below the text) writes it there as typing would (41): with the spaces, indent
  and empty lines it takes; into the empty space of its own line it lands at the marker. A
  drop onto the selection itself changes nothing. One undo takes the move back.
  - What moves is the text with its character formatting; a moved whole line takes the kind
    (list, heading) of the line it lands in.

## 50. The editing rules kept apart and documented (Dec 6)

- **Request** (Dec 6): "make sure that all these editing rules are somewhat kept seperate and
  variable in the code and that they are well documented."
- **Change (awaiting the owner's test)**: the rules of 41 and 46–49 are in `src/flowrules.rs`:
  one `EditRules` value the typing reads, each rule a field with its default (how far past a
  line's end a click writes, the margin kept, the line's height slack, Enter keeping the
  column, what "the line" is — shown line or paragraph — for the line keys and the triple
  click, formatting the part of a line, what parts a line — 2 spaces, a tab — and dragging the
  selection). The module starts with a table of every rule, its field, default and INTENTIONS
  entry. Tests (`tests/flowrules.rs`) change each and check the typing follows.

## 51. F1 opens the help (Dec 6)

- **Request** (Dec 6): "please enable that F1 calls the help section in onecoat put in the
  backlog to write elaborate help pages."
- **Change (awaiting the owner's test)**: F1 (a shortcut that can be changed in the settings, and
  OneCoat menu → Help) opens a help window: pages listed on the left (Getting around, Tools,
  Writing in the flow, Saving and syncing), the page on the right. F-keys work while typing
  into the flow. The pages are text in `src/help.rs`, apart from the window.
- **Backlog**: write elaborate help pages (every tool, every shortcut, the editing rules with
  pictures, the phone round trip, sync), and German ones.

## 52. Edge cases of 0.24 as unit tests (Dec 6)

- Per 42 (as changed): `tests/flowedge.rs` covers the 0.24 features at the flow's corners —
  dragging whole lines to the flow's start, onto a later page, into a list item, onto a
  checkbox (lands at the line's start, does not tick it), with mixed formatting, and with
  nothing to drop; the part of a line after a tab or indent spaces, at a part's edges, on a
  wrapped paragraph's second line, on an empty flow or line, for italic and underline; the line
  keys at the flow's start and end and on a list item; headings on an empty flow and on a list
  item, and hand-picked colours kept; the triple click on an empty line and past the end. All
  passed as written: nothing to fix.

## 53. Tab never focuses the File menu; Alt does (Dec 6)

- **Request** (Dec 6): "i think pressing tab makes onecoat focus the "Datei" menu so it interrupts
  the editing flow. onecoat should not per keypress focus the datei menu unless the alt key is
  pressed".
- **Cause**: egui moves the keyboard focus between buttons with Tab; once the File menu had it,
  the flow stopped taking keys.
- **Change (awaiting the owner's test)**: Tab moves the focus only while a text field has it
  (settings, a rename); otherwise OneCoat keeps it from egui (`src/focuskeys.rs`) and uses it
  itself: in the flow, Tab and Shift+Tab indent as before. Tapping Alt alone (nothing else
  pressed with it) focuses the File menu; Enter opens it.

## 54. Fast strokes stay round (Dec 6)

- **Request** (Dec 6): "fix that the measurement frequency for new generated dots is to low so we
  get weird polygons when drawing fast circles. with any pen." (with a picture of polygonal
  circles).
- **Cause**: a stroke took one point per frame drawn (where the pointer was then), dropping every
  pointer move between frames, and the moves before egui decided the press was a drag.
- **Change (awaiting the owner's test)**: every pointer move is kept, from the press to the
  release (also the eraser's). Where two samples are still more than 1.5 screen pixels apart
  the stroke is curved through them (centripetal Catmull–Rom, `src/inkcapture.rs`): a circle
  drawn with ten samples per turn comes out round (within a few hundredths of its radius).
  Every sample stays in the stroke; the pressure is blended along the curve.

## 55. The debug build needs less disk (Dec 6)

- **Found** while checking 0.25.0: `nix build .#debug` from the zip ran out of disk on Claude's side
  (about 15 GB free). With full debug info each test program is about 470 MB, some 20 GB while
  the tests are built and run; the owner's machine needs that too.
- **Change (awaiting the owner's test)**: the debug build (`nix run .#debug`) keeps only line
  numbers as debug info (`CARGO_PROFILE_DEV_DEBUG = "line-tables-only"` in flake.nix, for the
  debug build only): a crash still names the file and line, the build needs about a third of the
  disk, and linking is faster. The release build is unchanged. `cargo test` by hand is unchanged
  too; with little disk, the same setting can be passed there as an environment variable.

## 56. No note count after folder names (Dec 7)

- **Request** (Dec 7): "Currently in onecoat behind each folders name there is a (N) indicating
  the number of contained notes. Remove that. It is redundant information as i can already see
  the notes contained".
- **Change (awaiting the owner's test)**: the folder list shows only the names (Quick notes too).
  The built-in folder browser (File → Browse folders) still says how many notes a folder holds:
  there the notes are not shown, and the count tells which folder is a vault.

## 57. J and K go page by page (Dec 7)

- **Request** (Dec 7): "also currently jk scrolls a few lines down every press. instead i want it
  to zoom in / out centering the whole page in few on the first press and on the 2nd it scroll
  move one page per keypress".
- **Change (awaiting the owner's test)**: J or K first fits the page nearest the window's middle
  into the window: whole, centred, with 12 points of room on each side. It zooms in or out to
  do it, in one smooth move. Once a page is shown so, J goes to the next page and K to the
  previous one, each fitted the same way. At the first or last page it stays.
  The view remembers nothing: whether a page is already fitted is read from where the view
  rests. So after any wheel, drag or pinch, the next press fits again first, and quick presses
  in a row count from where the move under way will end. The logic is in `src/pagefit.rs`
  and `View::fly_to`. The shortcuts keep their ids (`scroll_down`, `scroll_up`), so changed
  bindings stay; Settings calls them "Fit page, then next page" / "… previous page".

## 58. Ctrl+Backspace deletes a word, Ctrl+U the line back (Dec 7)

- **Request** (Dec 7): "ctrl backspace only should delete last word when editing text but ctrl u
  like always deletes the line backwards from caret."
- **Change (awaiting the owner's test)**: in the flow, Ctrl+Backspace deletes the word before
  the caret (as Alt+Backspace does, which stays). Ctrl+U still deletes from the caret back to
  the start of the line shown, and Ctrl+K on to its end (entry 46). The keys of the flow are
  mapped in one tested place, `focuskeys::flow_key`.

## 59. The customize mode ("Neu hier") and the profiles (Dec 7)

- **Request** (Dec 7): "develop a customize mode für Shortcuts: Onecoat fragt dich ob du diesen
  Paragraph abtippen kannst und diese Tools aktivieren kannst und legt dementsprechend die
  Shortcuts fest und generiert die settings.json. Im selben Schritt muss es möglich sein die
  settings.json zu exportieren und zu importieren. Der customize mode hat einen Button im
  Reiter 'Neu hier'." Then, in detail:
  - A practice note with headings, text and pictures, nothing formatted yet, four pages, the
    third empty.
  - "Willkommen in OneCoat! Eine Notizenapp. Bitte sag mir wie IT affin du bist!", with the
    answers "Ich vermeide Computer" / "Ich nutze Computer gerne". The second leads to "ich
    kenne mich standard mit windows software aus" / "ich habe schon öfter mal selber etwas
    programmiert und mag linux".
  - Three profiles, named for short in the glossary: Rentner, Winlover, Developer.
  - Each has a mascot: a farmer; a knight with a shield in Windows colours; a knight with a
    Neovim-logo shield riding a penguin.
  - Profiles must be easy to add later, and how to do it must be documented.
  - Decide in `profile.md` which features, shortcuts and tutorial parts suit which profile.
  - The Developer is asked about Markdown and vim motions, colouring with Ctrl+C+1,2,… and
    highlighting with Ctrl+H+1,2,… in OneNote's colours, through an embedded headless nvim
    with a Markdown renderer.
  - The Rentner gets the given texts: learning the keys for headings 1–3, bold ("Ich führe
    übrigens Buch …"), a bullet list and a numbered list; "Shortcuts ausdrucken" as a PDF;
    cancelling and carrying on later in "Neu hier"; then the YouTube video on syncing with
    Nextcloud.
  - The Winlover gets the given text and OneNote-like shortcuts.
  - Every step has a back button.
- **Change (awaiting the owner's test)**: as decided in `profile.md`.
  - A "Neu hier" tab after Ansicht. It is shown first at the very first start. Its buttons:
    - Einrichten… (the customize mode, with a new practice note)
    - Tutorial fortsetzen (only while a tutorial was stopped)
    - Shortcuts ausdrucken
    - Einstellungen exportieren…
    - Einstellungen importieren…
  - The customize mode's window sits at the bottom right. It shows a mascot, the text, and
    Zurück / Weiter (Überspringen while a step is not done) / Abbrechen. Its last page offers
    export and print.
  - Formatting the flow now has shortcuts of its own in the settings:
    - Heading 1–3: Ctrl+1/2/3
    - Bold: Ctrl+B
    - Italic: Ctrl+I
    - Underline: Ctrl+Shift+U
    - Bullet list (new): Ctrl+.
    - Numbered list (new): Ctrl+/
  - These act only while typing into the flow, and they come before the flow's built-in edit
    keys.
  - Learning a shortcut follows the rules in `profile.md`. The shortcut log (`usage.json`)
    reminds the Rentner of learnt shortcuts not used for a while.
  - The shortcut sheet is a hand-written PDF (Helvetica, WinAnsi encoding, so umlauts print).
  - The Developer's Markdown/vim mode is phase 2 (backlog). For now the answer is stored as
    `markdown_vim`.
  - The sync video's link: see 61.
- **Found on the way, and fixed**:
  - A note title with an umlaut where ".xnote" would start (e.g. "OneCoat Übung") crashed
    OneCoat (`library::title_of` sliced inside the character). There is a test now.
  - Pressing Ctrl+Alt+1 also sends Alt on its own. The settings window's "press the new
    shortcut" took that as the shortcut; it now waits for a key that is not Ctrl, Alt, Shift
    or Super.

## 60. No subfolders: new folders go into the vault; others' subfolders are marked (Dec 7)

- **Request** (Dec 7): "please fix the bug that where when i create a new folder in a vaults i
  accidently create a subfolder of another folder there should not be such things as
  subfolders. If they exist due to one of the other clients it should be displayed with a 30°
  tilted colorsymbol instead of with an erect one and the colorsymbol of the folder (update
  glossary) should be indented as well + plus a subfolder is not allowed to have another color
  then the superfolder above it. (you see i now say folder for folders in a vault and subfolder
  for folder is folders in a vault where a vault is the nextcloud synced folder that all my
  xnotes files live in)"
- **Change (awaiting the owner's test)**:
  - "+ Ordner hinzufügen" and Ctrl+Shift+N always make the new folder directly in the vault,
    whatever folder is chosen.
  - A subfolder that another client made shows indented with its name. Its colour mark is
    tilted 30° and has the colour of its top folder; a colour of its own in its sidecar is not
    shown.
  - A subfolder's right-click menu offers no colour ("Farbe: die des Ordners darüber").
  - Notes can still be made in a subfolder that exists.
  - The rows come from `library::rows` (tested).
  - GLOSSARY: vault, folder, subfolder, colour mark.

## 61. Video links come from video_urls.json (Dec 7)

- **Request** (Dec 7): "regarding the video: make a video_urls.json where the link is parsed
  from. for now use this https://www.youtube.com/watch?v=m98eVsopmI4"
- **Change (awaiting the owner's test)**:
  - `onecoat-viewer/video_urls.json` names each video and its link; the Nextcloud sync video
    is `"nextcloud_sync"`, set to the link above.
  - It is built into OneCoat, so a changed link needs a rebuild (`nix run .` does that).
  - A missing or empty link: the step says the video follows soon.

## 62. ~~The Developer types the text as Markdown in Neovim~~ – removed, see 64 (Dec 7)

- **Request** (Dec 7): "then build the developers markdown/vim editing". Asked whether the
  phone stores Markdown: "yeah so just to be sure the phone app uses markdown only as editing
  behavior . it does nowhere store embedded md right?" (it does not: flow.xml holds styled
  runs). A plan (the flow written as Markdown, edited in an embedded Neovim) was approved:
  "yes. that is good."
- Built (a Neovim panel below the pages, holding the text box as Markdown), then **removed**
  on the owner's word (Dec 7): "noo i dont want that kind of neovim buffer!! OneCoat is a place
  that should not look hacky remove that. The only thing i wanted was neovim keybinds for the
  developer profile that work inside the normal editing buffer for flow text." What was
  wanted instead is 64. The Markdown writer and reader are in the history (commit cf2a22a9),
  should they be wanted again.

## 63. Printing the shortcuts is offered only to the Rentner (Dec 7)

- **Request** (Dec 7): "Btw printing the tastenkuerzel should be only actively offered for the
  Rentner profile"
- **Change (awaiting the owner's test)**: the customize mode's last step shows "Shortcuts
  ausdrucken" and mentions printing only for the Rentner (`offers_print` in the profile). The
  "Neu hier" tab keeps the button for everyone.

## 64. Vim keys while typing, and vim's page keys, each switchable (Dec 7)

- **Request** (Dec 7): "The only thing i wanted was neovim keybinds for the developer profile
  that work inside the normal editing buffer for flow text. but there should be no signs of
  real nvim. Actually we dont even need the vim keybinds to be complete. there is no need for
  split windows and all that stuff we just want hjkl to move the caret while editing flow text
  and text box text and we want stuff like 5jdd to work. but this whole editing level vim mode
  should be able to be toggled off in settings. Also the note level vim mode (paging with jk )
  should be able to be toggled off in settings however both stay on per default in developer
  mode."
- **Change (awaiting the owner's test)**:
  - Built into OneCoat's own typing (`src/vimkeys.rs`), for the flow and for text boxes; no
    Neovim, no panel, no command line. The only sign: in normal mode the caret is a
    see-through block on its letter.
  - Clicking in to write starts out typing as always (insert mode). Escape goes to normal
    mode; Escape there stops typing (as Escape did before).
  - A line is a paragraph of the flow, or a line of a text box.
  - Normal mode: counts; h j k l (and the arrows), w b e W B E, 0 ^ $, gg G (with a count: that
    line), { }, f F t T ; ,; operators d c y > < with any of these, doubled (dd, cc, yy, >>)
    and with iw aw; x X D C s S Y p P J r; i a I A o O; u and Ctrl+R; v and V with motions,
    d c y > < J p r o. Ctrl shortcuts (bold, headings, copy …) keep working in normal mode.
  - In the flow, yanked text keeps its formatting, yanked lines their kind (list item,
    heading …); `cc` keeps the line's kind; `o` in a list goes on with the list; `>` and `<`
    indent the paragraph. Each command is its own undo step (`u` is the note's undo).
  - A text box has its own undo for `u`: a command, or all typed between i and Escape, at a
    time.
  - Settings → Text: "Vim keys while typing" (off by default; the Developer preset turns it
    on) and "Vim keys on the page" (h l, J K page by page, /; on by default as before; off:
    those keys do nothing). The Developer's step now says both are on and where to switch
    them off; other presets switch vim keys while typing off again.

## 65. Importing a PDF starts in the home folder (Dec 8)

- **Request** (Dec 8): "when making a new note from pdf it opens the folder dialogue. i want it
  to open per default the home folder of my computer"
- **Change (awaiting the owner's test)**: the file dialog of Import PDF… (right-click on + Add
  note) starts in `$HOME`; only when that is not a folder does it start in the folder shown, as
  before (`editor::pdf_dialog_start`).

## 66. Notes sorted by dragging, and subnotes, kept outside the notes (Dec 8)

- **Request** (Dec 8): "in the notes tab i want to be able to sort notes by drag and drop while
  notes order is per default the creation order". A first idea, a sidecar file next to the
  notes, was rejected: "no sidecar file, is there no date embedded in .xnote format? its
  priority that we do not extend the format". Then: "build it with such a
  note-display-order.json file but outside of the xnote folder. it should be located at root
  level of the onecoat vault in a .onecoat folder. the file stores the drag drop order and
  stores which note is a subnote of another note so that all subnotes of a note can be
  collapsed like its the case in onenote. this json is not to store anything file content
  specific and explicitly only is there to enable onecoat to display the notes folder in a
  more organized way. These features can be toggled in the settings per default switched off
  in developer mode and rentner profile only winlover has them on per default. A note can be
  made a subnote by rightclick -> make subnote and automatically belongs to the first note
  above it that has a lower indent. when selecting a parent note the subnotes are selected
  with. Instead of rightclicking there is a "Tab" and "Shift Tab" shortcut to indent selected
  notes per shortcut. […] Remember that the json has to deal with events such as notes being
  deleted or renamed (even to names that once belonged to formerly deleted notes!)"
- **Change (awaiting the owner's test)** (`src/noteorder.rs`, the notes list in `src/app.rs`):
  - **The format is not extended.** Nothing is written into a note. The creation time is the
    `created` field the phone already writes into every note's `manifest.json`
    (`library::manifest_created`); a note without one (older files, copies made elsewhere)
    counts as made when its file was (its birth time, else its last change).
  - **Default order** (both switches off, or a folder never sorted): oldest note first; notes
    made at the same moment by name.
  - **The file**: `<vault>/.onecoat/note-display-order.json`, written atomically. Per folder
    (key: its path inside the vault with `/`, `""` for Quick notes) a list of entries:
    `file` (the file name), `created` (the manifest time, to know the note again), `level`
    (0 top, 1 subnote, 2 sub-subnote; no deeper), `collapsed`, and for a note gone `gone`
    (when it went). An `about` line says it holds nothing of the notes and may be deleted.
    The `.onecoat` folder starts with a dot, so the phone and file managers leave it alone;
    it syncs along with the vault, so the order is the same on every computer.
  - **Knowing notes again**: a note is its entry when name and `created` time agree; a note
    renamed outside OneCoat is found by its `created` time; renamed in OneCoat, its entry is
    renamed with it (also a note with no time). Folder renames take their entries along.
  - **Deleted notes** keep their entry for 30 days, marked `gone`, so an undone delete (Ctrl+Z)
    puts the note back in its place and level. A new note that gets a deleted note's name is
    a different note (its `created` time differs): it does not take the old place, and the
    old entry is dropped when a note is renamed to that name.
  - **New notes** (and notes the file does not name) come last, in creation order.
  - **Settings → Notes list**: "Sort notes by dragging" and "Subnotes", each on its own; off
    by default and in the Rentner and Developer presets, on in the Winlover preset. Off, the
    file is kept but not used: switched on again, the order is back.
  - **Dragging** (when sorting is on): a note is dragged up or down; a purple line shows where
    it lands; it takes its subnotes along. Let go outside the list: nothing moves.
  - **Subnotes** (when on): Tab makes the picked notes subnotes, Shift+Tab takes them a level
    back out (also right-click → "Make subnote" / "Make it less of a subnote"). A subnote
    belongs to the first note above it with a lower level; it can be at most one level deeper
    than the note above. Subnotes are indented 18 points a level. A note with subnotes has a
    triangle before it that folds them away (kept in the file); the arrow keys step over
    folded notes. Clicking a parent picks its subnotes with it (Ctrl+click lets them go with
    it), so copying, moving or deleting it takes them along.

## 67. No bar before the shown note (Dec 8)

- **Request** (Dec 8): "in notes tab the selected note should be in a darker grey tone yes but
  not have a purple bar icon in front of its name. That kind of decoration suggests the note is
  a folder which confuses users."
- **Change (awaiting the owner's test)**: the purple bar at the left of the shown note's row is
  gone. Picked notes are grey `#dedcda` (`#d2d0ce` while the list has the keyboard); the shown
  note, when not picked, `#e6e4e2`.

## 68. Printing the shortcuts, exporting settings, file dialogs at home (Dec 8)

- **Request** (Dec 8): "Shortcuts ausdrücken should be storing the PDF under Downloads and then
  focus the default Browser and open the PDF in the default browser and open the print
  dialog". On Safari: only Linux for now, "but in future we may also support mac and windows.
  Keep that in mind when developing functions and handling paths maybe to keep a list of things
  that need change once we support other platforms." Then: "einstellungen exportieren doesnt
  do anything rn btw it seems. At least no message or anything where the file was created. It
  would be nice if it stores it in Downlaods folder and says so." And: "whenever the file
  selection dialogue is called f.e. for selecting a vault or for for importing settings the
  default folder should be the home folder."
- **Change (awaiting the owner's test)**:
  - Everything that depends on the operating system goes into `src/platform.rs`;
    `platforms.md` lists it and every other Linux-only place, with what macOS and Windows need.
  - **Print shortcuts**: the PDF goes into Downloads (the folder `user-dirs.dirs` names, else
    `~/Downloads`) as "OneCoat Tastenkürzel.pdf" / "OneCoat shortcuts.pdf" ("… 2.pdf" next to an
    older one), and opens in the default web browser (the `https` handler's desktop entry),
    which comes to the front. The PDF asks to be printed when opened (`/OpenAction` with
    `this.print(…)`): Firefox opens the print dialog by itself (checked with Firefox 161);
    Chrome/Chromium show the PDF but do not run the request for a file, so the notice says to
    press Ctrl+P. No browser found: the PDF opens as before.
  - **Export settings**: no dialog any more; `onecoat-settings.json` ("… 2.json" next to an
    older one) goes into Downloads.
  - **Notices**: the status line only shows in debug mode, which is why export looked like it
    did nothing. What comes of something asked for (exported, imported, printed, and errors of
    those) is now shown in a box at the bottom of the window, whatever the debug setting, for
    15 s, with "Open folder" and "Close"; paths under home read `~/…`.
  - **File dialogs** (open vault, open note, import PDF, import settings, insert picture, and
    the built-in browser) start in the home folder (`platform::dialog_start`).

## 69. A palette for every setting; the settings window by topic, with a search field (Dec 8)

- **Request** (Dec 8): "also add a command palette on Ctrl P to search for settings. all
  settings need to be available there. Also add a search field to the settings window and
  increase its size a little. also sort the shortcuts and settings in the settings window
  regarding to topics."
- **Change (awaiting the owner's test)**:
  - `src/settingslist.rs` is the one list of every setting and every shortcut, each with its
    topic, English and German name and help; the window and the palette both show it, and a
    test makes sure every shortcut and every on/off setting is in it once.
  - **Topics**, in this order: Saving and undo · Moving around · Tools and drawing · Pages and
    pictures · Typing and formatting · Notes and folders · Search · Language, help and
    settings · Debug. Under each: its settings, then its shortcuts.
  - **Settings window**: 600 points wide (was 440), 80 % of the window high, the same height
    while searching; a search field at the top (focused when the window opens) that keeps
    only what matches. A search looks through both names, the topic, the help and a shortcut's
    default keys, every word in any order. The smoothing settings show only in debug mode
    unless searched for. Titles and names follow the language setting.
  - **Palette** (new shortcut "Search settings", Ctrl+P by default, also File → Search
    settings…): a field near the top of the window, up to 12 matches under it with their topic
    and current value (On/Off, the keys, the language, the number). Arrows pick, Enter or a
    click acts: an on/off setting flips (the palette stays open showing the new value), the
    language goes to the next; a slider or a shortcut opens the settings window showing only
    it, a shortcut already waiting for its new keys. Escape, Ctrl+P again or a click elsewhere
    closes it. Closer matches come first (name equal, then starting with, then holding the
    words).


## 70. Usage metrics: how often each OneCoat event is used (Dec 8)

- **Request** (Dec 8): "also add a usage metrics mode that is per default off! This mode is
  different from the recording mode that we have to start and stop logged events from the
  touchpad. instead the usage metrics mode is **not** logging keys or mouse positions that are
  pressed but whenever a onecoat event such as "make this text bold" or "Fullscreen" or
  "Clicked on 'new note'" or so is used then the counter for that event is increased. In the
  settings when debug mode is the option to open a second pop up window showing the jsons
  contents as a bar chart with the onecoat events sorted after usage frequency. Keeping on the
  usage metrics mode will help us as well to identify less used features and to remove them.
  The json will be structured like { "eventname" : { "usages since start": 32, "last-usage" :
  03.12.2026}, } … this file is to be used as metrics to improve our app so its content should
  be quite anonymous apart from usage behaviour."
  Then: "the usage metrics mode is what the Rentner profile was anyway relying on for its
  memorize functionality"; "the chart window should have the option to hide nonused events and
  only highlight them. also to display events with same usage number on the same bar. I think
  btw that fontsize can at the most be 11 … the window needs to be around 80% of the screen";
  "also the json should be exportable -> lands in downloads". The proposals (file per
  computer, ISO dates without time, "counting since", "by shortcut", unused events shown,
  switching off keeps the file and a reset deletes it, merged with the Rentner's reminders)
  were answered with "now build it all".
- **Change (awaiting the owner's test)**:
  - Setting **Usage metrics** (topic "Language, help and settings"), **off by default**; the
    Rentner preset turns it on, the other profiles leave it off.
  - While on, each OneCoat event used is counted in `~/.config/onecoat/metrics.json` (beside
    settings.json, per computer, never in the vault): every shortcut's action, and the buttons
    and menus (tools, zoom, full screen, new note / canvas / folder, import PDF, open vault,
    rename, delete, copy, cut, paste, folder colour, dragging a note or text, subnotes, the
    format menu, pictures, print / export / import, the customize mode, the palette, a setting
    changed, export of the metrics). Never keys, mouse positions, text, or names of notes or
    folders.
  - The file: `{"counting since": "2026-12-08", "events": {"bold": {"usages since start": 32,
    "by shortcut": 30, "last usage": "2026-12-08"}}}`; dates ISO, day only. `src/metrics.rs`;
    a test makes sure every event the app counts is one the chart knows.
  - **Chart** (debug mode: "Show as a chart…" under the setting): a window of 80 % of the
    screen, resizable, scrolling; a horizontal bar per number of uses, most used first, the
    events used that often listed beside it in font size 11, wrapping; hovering the names
    shows each one's last use and how often by shortcut. "Show unused events" adds a last bar,
    in orange, of the events never used. "Find:" highlights the bar holding the event typed.
    "Export…" writes metrics.json into Downloads ("metrics 2.json" next to an older one) and
    says so in the notice; "Reset metrics" deletes the file, counting starts again.
  - Switching it off keeps the file; nothing more is counted.
  - **The Rentner's reminders** now read the counts and last use from the metrics:
    `usage.json` keeps only when a shortcut was learnt and last recalled. The counts of an
    older usage.json go into the metrics once, at start. With the metrics off the reminders
    stop, and the setting says so for the Rentner.

## 71. Help as a question field that shows the way by clicking through it (Dec 8)

- **Request** (Dec 8): "the help window should be a lean "Type your question:" command palette
  like window with an answers field below. It should appear centrally in onecoat around 33%
  screenwidth and screenheight. for example i type "How to Insert PdF" and it offers below
  "Inserting a PDF into a new note (Not possible with existing ones, No Shortcut exists)" and
  some other results. When I click it it simulates a mouse clicking its way through the correct
  buttons showing if its doing rightclick or left click in a speed of (0.6 seconds per click)
  highlighting the last button for 1 second in yellow and then closing again what it has
  opened. Is that feasible? Especially what about the possibility of writing a question in the
  search bar and getting actual results without having a big llm in there?"
- **Request** (Dec 8): "instead of a left click right click label can you draw a left right
  clicking mouse icon?" → beside the painted pointer, a small drawn mouse whose left or right
  button lights up (and dips) on each click, instead of a text label.
- **Request** (Dec 8): "okay then just do it but make sure that the help pages are well
  maintainable (especially as you said that they can be generated from shortcuts that sounds
  promising because then they might automatically change when the shortcuts change)"
- **Change (awaiting the owner's test)**:
  - **F1** (and File → Help: ask a question…) opens "Type your question:" in the middle of the
    window, a third of its width and height, the answers below (arrows, Enter or a click; Escape
    or a click elsewhere closes it). Each answer: its title, then what is not possible and its
    shortcut ("Shortcut: Ctrl+B", read from the settings when shown) or "No shortcut".
  - **Answers** (`src/howto.rs`): about 40 written by hand for buttons and menus, plus one
    **generated** for every setting and every shortcut from `src/settingslist.rs` (the way to it:
    File → Settings…, its name typed into the search, its row lit). A shortcut's keys are never
    written into the answers. A shortcut's own answer ranks below a written one saying the same.
  - **Matching without a language model**: lower case, umlauts plain, filler words dropped (how,
    to, wie, ich …), endings cut, words of the same meaning joined (insert = import = add =
    einfügen …), one typo forgiven (two in long words), rare words count more. 30 example
    questions in `tests/howto.rs` must find their answer first.
  - **The walk**: the clicks are made-up egui input (menus really open); a drawn pointer moves
    0.4 s and clicks, 0.6 s a click; a drawn mouse beside it lights its left or right button
    while clicking; the last button is lit yellow for 1 s, not pressed; then the menus close,
    the ribbon tab and the settings window go back to how they were. The real mouse is never
    moved and is ignored meanwhile; Escape stops. A button that is not there (e.g. no folder to
    show it on) ends the walk after 2 s with a notice.
  - **Maintenance**: every button a how-to names is in `TARGETS` and marked where it is drawn
    (`helpui::mark`); a test checks both. README: "Adding a how-to".
  - The old help pages stay, under File → Help pages.

## 72. The caret shows and blinks where clicked, also in an empty note (Dec 8)

- **Request** (Dec 8): "also fix that when i click into an empty note the cursor doesnt show.
  not even blink. it should show and blink where i clicked when i am in text mode"
- **Change (awaiting the owner's test)**: a note without any text yet had no laid-out text, so
  no caret was drawn (typing worked). Now it is drawn from a layout of the empty text. The
  caret of the flow blinks: on right after a click, a move or typing, then off and on every
  0.53 s (`flowtype::caret_shown`, tested). A selection does not blink.

## 73. Help demos slower; twice as slow for the Rentner (Dec 8)

- **Request** (Dec 8): "make the intervals for clicks longer during help demos: 1s per click and
  2 seconds does it stay on the last button. for rentner profile the time is doubled."
- **Change (awaiting the owner's test)**: a click of a demo takes 1 s (0.6 s moving there, then
  the click), the last button stays lit 2 s; with the Rentner profile 2 s and 4 s
  (`howto::Pace`, tested). Replaces the 0.6 s and 1 s of 71.

## 74. The folder and note lists in OneNote's greys (Dec 8)

- **Request** (Dec 8): "this is how onenote does the grey tones in the notes and folder tab. Can
  you adapt the grey tones to that?" (a screenshot of OneNote's lists)
- **Change (awaiting the owner's test)**, measured from the screenshot: both lists on #FAFAFA
  (the folder list was a darker #E9E8E7), the shown folder and the shown or picked notes
  #E6E6E6 (picked notes while the list has the keyboard a little darker, #DCDCDC), a row under
  the pointer #F0F0F0, names #333333, the line between the lists (and menu separators) #E0E0E0.
  The colours are together as `LIST_*` in `src/app.rs`.

## 75. A selected picture has eight handles and stretches one way (Dec 8)

- **Request** (Dec 8): "also onenote makes selected images look like this allowing x and y scale
  independently please add this to onecoat to" (a screenshot of OneNote's selected picture: a
  dashed frame with eight small white squares)
- **Change (awaiting the owner's test)**: a picture selected alone shows eight small white square
  handles on its dashed frame: the four corners and the middles of the four edges
  (`select::handles`, tested). An edge handle moves only its side, so the picture stretches
  wider or taller alone (`select::resize` handles 4–7, tested). The corners work as before:
  they keep the shape, and with Shift they stretch freely. The pointer shows up-down or
  left-right arrows over an edge handle. Only the picture's box changes, as before, so the
  format is not extended.

## 76. A Share button at the top right that explains sharing through Nextcloud (Dec 8)

- **Request** (Dec 8): "on the top right add a similar but not exact same button for sharing a
  onecoat vault. but when you click it. There is just a link to nextcloud on how to share a
  nextcloud folder with sb else. And screenshots are included. also a link to a video tutorial
  that i will make on youtube" (with a screenshot of OneNote's purple "Share ⌄" button)
- **Change (awaiting the owner's test)**: a purple rounded "Share" ("Teilen") button at the far
  right of the top bar, while a vault is open. Like OneNote's, but with its own sign (three
  joined dots) and no arrow. It opens the window "Share this vault": five short steps to share
  the vault's folder in Nextcloud (naming the folder), two of Nextcloud's own screenshots (the
  share sidebar; the "You received … as a share" notice), a link to Nextcloud's sharing guide
  and the line for the YouTube video. OneCoat itself shares nothing.
- **Decided**: the screenshots are from the Nextcloud User Manual (CC BY 3.0), credited under
  them and in `assets/nextcloud/CREDITS.md`. The video link is `share::VIDEO` in `src/share.rs`;
  until it is set the window says "coming soon". The question help answers "share my notes"
  with a walk to the button.

## 77. Usage metrics on by default (Dec 8)

- **Request** (Dec 8): "mach nutzungsstatistik per default an"
- **Change (awaiting the owner's test)**: the usage metrics (70) are on by default; picking a
  profile no longer turns them off (the Rentner still turns them on). They still count only
  which OneCoat event was used, how often and on which day, kept on this computer.
- **Decided**: a settings.json that already holds "usage_metrics": false keeps it, since an off
  that is written down may be someone's choice; it can be turned on in the settings. Replaces
  "off by default" in 70.

## 78. A long PDF renders ahead while you read (Dec 8)

- **Request** (Dec 8): "when in a 200 page pdf i can page through the pdf but each page loads
  only when i click on j so that feels slow. Can you make it preload the next 10 pages while i
  am resting on one of the pages, Should we maybe even load the whole pdf like firefox does
  while the user is reading? (prioritizing pages close to the current one)"; then "its all the
  time just rendering pdf pages thats annoying for the user"
- **Change (awaiting the owner's test)**: yes, the whole PDF, nearest first. While a page is in
  view the open note renders ahead: the next 10 pages, then the 3 before, then the rest outward
  (one after, one before) (`pdfwork::ahead_order`, tested). They wait behind the pages on screen
  and go before the first pages of other notes. They are kept to half of the 1 GB PDF memory
  (`ahead_count`, tested): a 200-page PDF at a normal zoom fits whole, a huge zoom gets fewer.
  When the page in view, the zoom or the note changes, the list is made anew; not while
  zooming. Checked live: a 200-page PDF of 2,500 lines a page, after 6 s of rest, showed each
  of 8 pages paged with J within a quarter second, never "Rendering PDF page…".

## 79. A note dropped among subnotes becomes one (Dec 8)

- **Request** (Dec 8): "A thing that has yet to be done: in the notes tab dragging a non
  indented note below a note that has indented sub notes makes the dragged note also a subnote"
- **Change (awaiting the owner's test)**: a dragged note takes the level of the row it is
  dropped before, which is the level the purple drop line is drawn at. Dropped right below a
  note with subnotes (or between its subnotes), it becomes a subnote there too; dropped below
  the last subnote, it stays a note of its own. Its own subnotes move with it, one level
  deeper or higher with it. A folded note's subnotes are skipped: dropped right below it, the
  note goes after them (`noteorder::drag`, tested; checked live).

## 80. Paging fast through a long PDF: optimized renderer, low-res first (Dec 8)

- **Request** (Dec 8): "once i scrolled down 40 pages really fast with j i get the same issue..";
  then "yes i think low res render for the 100 closest pages might be an idea. depends on how
  low res it is"
- **Found**: the debug build (the one in use) compiled the PDF renderer unoptimized: a page took
  850 ms instead of 20 ms, so paging fast left it far behind, and the asks for every page
  scrolled past were still rendered first.
- **Change (awaiting the owner's test)**:
  - Debug builds compile the libraries optimized (`[profile.dev.package."*"] opt-level = 3`;
    OneCoat's own code stays debug): 853 → 18 ms for a page of 2,500 lines at 1200 px.
  - Low-res: a quarter as wide (a sixteenth of the pixels, at least 64 px; `pdfwork::low_size`).
    The 100 pages nearest the one in view get one first, before any sharp page ahead
    (`ahead_plan`, tested). A page on screen with nothing yet asks for one before its sharp
    render. A low-res render never replaces a sharper one.
  - Asks for pages no longer on screen are dropped (`Queue::keep_shown`, tested).
  - Checked live: a 60-page PDF of 20,000 lines a page, J pressed 40 times 50 ms apart right
    after opening: page 40 showed 0.15 s after the last press, sharp 0.5 s later; "Rendering
    PDF page…" never showed.

## 81. One note in two places: merged, kept where the last move put it (Dec 8)

- **Request** (Dec 8): "please make sure the merge logic also can detect if a file was moved and
  then altered on machine a and altered on machine b in this case we keep a and merge in
  changes but we move the resulting file to the position where the client moved it that
  touched the file the last"
- **Decided** (after the problems were raised): "the note stays where the last move put it. Only
  if both machines moved it to different places does the later move win"; merge silently only
  when it is clear, ask otherwise, with "keep both" remembered; a copy OneCoat makes gets a
  fresh `created` time. The format is not extended: no ids are added.
- **Change (awaiting the owner's test)**:
  - Two notes with the same manifest `created` are twins when this machine's history says so
    (`src/sync/twins.rs`, 11 tests): this machine moved the note away from the other file's
    place; or it knows only one of the two and both changed since a version it has (the other
    device moved it). Both moved: the later wins, the other device's move as late as its file
    arrived here (`platform::arrived_ms`, the inode change time).
  - The history now notes each place a note had (`places.json`) and moves along with the note
    when OneCoat renames or moves it.
  - Merged with the same three-way merge as an open note; the file not kept goes into the
    history ("twin"), the open note is saved first and shown from the kept place. A notice at
    the bottom says what happened.
  - Both files known here and both changed since a shared version: the window "Same note in two
    places" asks: merge and keep it in one folder or the other, or keep both (remembered in
    `~/.local/share/onecoat/twins-kept.json`).
  - Looked for when the vault is opened and whenever it changes, once a file has been still for
    5 s (a sync client writes in parts). Only with smart sync.

## 82. Clicking a folder or note reacts at once, also on a cold start (Dec 8)

- **Request** (Dec 8): "sometimes especially on cold start clicking on a folder or a note takes
  quite long for onecoat to react. Is that due to preloading notes? Can we make this feel more
  fast somehow? Maybe resorting the loading order in a way that loads already before clicking
  the respective folder or at least loads the first and preselected note very quick when
  clicking on a folder. Fix it somehow please."
- **Found**: not the PDF preloading. Opening a note ran on the window's thread: a big
  handwritten note (14 MB of strokes) froze the window for 2.1 s on its first click (unpacking,
  remembering a version in the history, shaping the ink).
- **Change (awaiting the owner's test)**:
  - Notes open on a thread (`src/opener.rs`, 5 tests), the note and its ink shaped there too.
    A click waits at most 40 ms (small notes show at once); otherwise the list shows the
    choice, the page says "Opening…", and the window goes on. Worst frame on that note:
    2119 ms → 42 ms.
  - Resting the mouse 0.12 s on a note, or on a folder (its first note), opens it before the
    click; the click then shows it in 0 ms (checked live).

## 83. New folders take OneNote's section colours in turn (Dec 8)

- **Request** (Dec 8): "right now new folders created get a grey color but i want them to get
  permutated new color so that the first folder i create is blue, next red, next green , .. ,
  blue , red , green , ..."; then "make it in the order that onenote uses", with a screenshot
  of a OneNote notebook's section tabs as "an example of onenote permutation order": green,
  yellow, teal, purple, orange, cyan, light blue, dark purple, silver, red, blue, magenta.
- **Change (awaiting the owner's test)**: "+ Add folder" colours the new folder with the next
  of those twelve (`create::SECTION_COLORS`, `next_section_color`: as many on as there are
  folders already, hidden ones not counted; tested), then starts again. The colour is written
  to `.xnote/colors.json` as any colour picked by hand, so xnotes shows it too. The order follows
  the screenshot, so the first is green, not blue; one line to change if blue should come
  first.

## 84. Folders sorted by dragging; a subfolder moved to the top by right-click (Dec 8)

- **Request** (Dec 8): "also please enable drag and drop for folders (sections) It should not
  be possible to create yourself folders in folders for now (this is to not encourage too
  nested folder structures in vaults) in the opposite - it should be possible to deindent a
  folder per rightclick -> move folder to normal vault level. the info about folder display
  order has to be saved somewhere. just use the json file we used for storing custom note
  order"
- **Change (awaiting the owner's test)**:
  - A folder is dragged up or down among the folders beside it; a line shows where it goes.
    It is never dropped into another folder: only the order changes. Always on (not tied to
    "Sort notes by dragging").
  - The order is kept in `.onecoat/note-display-order.json` under `"folder_order"` (by folder
    name, per parent folder; "" is the vault's top). Folders not in it (new ones) come last;
    renames follow (`noteorder::arrange_folders`, `drag_folder`, `folder_moved_up`; tested).
  - Right-click a subfolder → "Move to the vault's top level": it moves to the top (the next
    free name if its own is taken; `files::move_folder_to_top`, tested), right after the
    folder it was in, keeping the colour it showed; its notes' histories go along, and the
    open note follows.
  - Checked live: Gamma dragged above Alpha; Beta/Sub moved up comes right after Beta.

## 85. Vim's window keys between the panes; vim keys in the lists; vim off for Rentner and Winlover (Dec 8)

- **Request** (Dec 8): "for the vim paging mode Ctrl+w h should navigate one tab to the left and
  Ctrl+w l one to the right between the 3 tabs (folder , note , content tab)"; then "also i
  want to be able to use jk to browse thru the notes and folder, typing ciw or ( F2 key for non
  vim mode) for a rename and i want h and l to indent an dedent folders and notes in vim page
  mode. There is two different vim keybind modes: the vim page mode when active does all the
  nice things like paging with jk plus what i just said before and the vim edit mode does
  things like jk to move a line down or up (what is already implemented). with mode i just mean
  a collection of keybinds. All vim modes are deactivated for the Rentner and Winlover"; and
  "default mode is developer mode tho".
- **Change (awaiting the owner's test)**:
  - With "Vim keys on the page": Ctrl+W h / Ctrl+W l move between the three panes, folder list
    ← notes list ← page, stopping at the ends as vim does (`src/panes.rs`, tested). The pane
    with the keyboard shows its row in the darker focus grey. Not while typing; in the flow only
    in vim's normal mode. A hidden sidebar opens.
  - In the folder and notes lists: j k (and the arrows) browse, opening what they land on; h
    takes a level out, l one in: a note becomes a subnote and back (with "Subnotes" on); a
    subfolder goes to the vault's top, and l does nothing on folders (none go into another,
    INTENTIONS 84); ciw renames; F2 renames also without vim keys (`panes::ListKeys`,
    tested).
  - Both vim modes are off for the Rentner and the Winlover (before: page keys on for all), on
    for the Developer and by default for a new install (the developer's settings). A settings
    file that already says which stays as it is.
  - Checked live: Ctrl+W h twice to the folders, j to the next folder, ciw opens the rename
    field, Ctrl+W l to the notes, j picks the next note, h on a subfolder moves it to the top.

## 86. Renaming in the lists looks like OneNote's (Dec 8)

- **Request** (Dec 8): a screenshot of OneNote for Windows 11 renaming a section: "in onenote
  windows 11 desktop renaming a section (corresponds to renaming a folder in onecoat) looks like
  this. can you make it more similar?"
- **Change (awaiting the owner's test)**: the name field in the folder and notes lists is a plain
  white box with square corners and a thin grey line (no rounded corners, no blue focus ring),
  the name at its place in the row and selected in light blue, the row behind it unshaded; the
  colour mark of a folder stays beside it. Renaming the title above a note is unchanged.


## 87. A note is renamed in its title, as in OneNote (Dec 8)

- **Request** (Dec 8): a screenshot of OneNote: "in onenote also renaming a page doesnt
  highlight the note name in the note tab but in the content tab can you make this aspect more
  similar to onenote? (dont highlight the note name in the note tab while renaming but in the
  content tab)".
- **Change (awaiting the owner's test)**: every rename of a note (double-click on its row, right
  click → Rename, F2, ciw) edits the title above its content: no box, the name at its place and
  size, selected in OneNote's grey, the line under it kept. A note not open yet opens first; the
  page scrolls up to the title. The note's row in the list stays as it is (shaded, unchanged).
  Folders are still renamed in their row (INTENTIONS 86). Enter renames, Escape leaves it.
  Checked live with a double-click on a row and with F2.

## 88. A sort button above the notes list (Dec 8)

- **Request** (Dec 8): "also use a sorting icon that can be clicked like in this screenshot …
  when the sorting icon is left clicked you can choose between alphabetical or createdtime or
  custom order. It automatically switches to custom order when dragdropping notes".
- **Change (awaiting the owner's test)**: right of "Add note" a sort icon (an arrow down beside
  lines growing shorter). A click opens: Alphabetical, Date created, Custom order (as dragged);
  the current one is marked. Each folder keeps its own choice, in
  `.onecoat/note-display-order.json` under "sort" (follows folder renames); the default is
  custom order. Alphabetical ignores case; alphabetical and by date show the notes on one level.
  Dragging a note (or indenting it with Tab/h/l) in a folder sorted another way switches it to
  custom order, starting from the order shown; the custom order kept before is replaced then.
  Choosing custom order again without dragging brings back the one kept, subnotes and all.
  With "Sort notes by dragging" switched off (Rentner) custom order is not offered and the notes
  are as made unless alphabetical is picked. (`noteorder::Sort`, tested.)

## 89. Icons in a folder of the source code; pen icons in OneNote's manner (Dec 8)

- **Request** (Dec 8): a screenshot of OneNote's pen icons (Windows 11): "also do the icons of
  the pen like tools a bit more in this style. you need to invent one similar but for a prism
  shaped pencil with its paint and mine being in the color it draws in. of course you cannot
  exactly copy the icons of onenote due to license problems but draw similar tools. … all icons
  … can be found in a folder at runtime but if some are missing those are generated on start.
  (defaults however to use existing icons from the folder so that a useer can modify them to
  their gusto) after quiting the program the icons should therefore remain and not be deleted";
  then "they should be in an icon folder in the source code" and "i meant more like that junior
  devs or artists should be able to simply find them when they wanna help".
- **Change (awaiting the owner's test)**:
  - Every icon of the toolbar, the rail and the sort button is an SVG file in
    `onecoat-viewer/icons/` (24 × 24 grid), with a README for artists. OneCoat draws the files
    there; one missing is written on start from OneCoat's own design (`src/icons.rs`); a file
    that is there is never overwritten or deleted, also not on quitting; one OneCoat cannot read
    is skipped (its own design shown) and left as it is. `currentColor` is the line colour,
    magenta #ff00ff the drawing colour. The folder is found beside `Cargo.toml` (running from the
    source code), else in `share/onecoat-viewer/icons` of the installed program (the Nix package
    copies it there), or where `$ONECOAT_ICONS` says.
  - The pen, pencil and highlighter are seen from the front, tip down, as in OneNote (drawn anew,
    not copied): the pen white with a band and tip in its colour; the highlighter broad with a
    cap band and a slanted chisel in its colour; the pencil a hexagonal prism, its paint in its
    colour with two edges showing, scalloped bare wood, and the lead in its colour. The colour
    strip under these buttons is gone: the icon shows the colour.
  - What we think: the files cost about 10 KB in all; they make the look of OneCoat easy to
    find and change without Rust, which helps artists and new contributors.

## 90. The magnifier searches the whole vault (Dec 8)

- **Request** (Dec 8): "the search button on the left should per default btw search in all
  folders of a vault not just in the selected one".
- **Change (awaiting the owner's test)**: the magnifier in the rail (and its shortcut) searches
  every folder of the vault. Below the field a tick box "Only in "<folder>"" narrows it to the
  folder chosen when the search opened (shown only when that is not the vault's top). A match in
  a note's text or PDF names its folder beside the place ("Work · PDF page 2").
  (`finder::scope_for`, tested; checked live.)

## 91. C opens the colours (Dec 8)

- **Request** (Dec 8): "the shortcut c should btw activate the color selection (from typical
  onenote palette and from the colors that are in the note already)".
- **Change (awaiting the owner's test)**: C opens the colour menu of the pen in hand: OneNote's
  colours, the note's own ("In this note", for the pen) and the widths. With no drawing tool in
  hand it takes the pen first and shows the Draw tab. Not while typing; in the lists vim's ciw
  keeps its c. Changeable in Settings → Shortcuts like every shortcut. Checked live.

## 92. A new canvas is white, without a pattern, and opens zoomed in (Dec 9)

- **Request** (Dec 9): "per default a canvas should not use grid background (how is btw the name
  of those backgrounds in xnotes? write it in glossary.) a canvas should per default use white
  background in onecoat and also it should open the new note zoomed in like in this picture"
  (the picture showed the title at about 125 %). Also: when a renamed note is a search result,
  its name and its place were written over each other.
- **Change (awaiting the owner's test)**:
  - A new canvas is written with the pattern "none" and the paper colour white
    (`"background": {"pattern": "none", …, "paper_color": [255,255,255,255]}`); xnotes calls
    these backgrounds *pattern* (none, lines, dots, grid) and, for a custom one, *template* (see
    GLOSSARY). No format extension: the keys are xnotes' own.
  - A new canvas opens at 125 % (`NEW_CANVAS_ZOOM`). The zoom is set outright, so it does not
    glide back to the zoom of the note before (`View::set_zoom`, tested; checked live).
  - Search results: a long note name ends in "…" before the place label, and the search index
    is renewed after a rename (tested).

## 93. A and % add a note of the default kind, chosen in the settings (Dec 9)

- **Request** (Dec 9): "in the notes tab pressing % or a should create an new note using the
  default note type which currently is A4 quer. The default note type is also what is created
  when pressing the "+ Notiz hinzufügen" Button. The default note type should be selectable in
  the settings".
- **Change (awaiting the owner's test)**: Settings → Notes → "New notes are": A4 landscape
  (default), A4 upright or Canvas. "+ Add note", Ctrl+N, and A or % in the notes list (A
  without Shift; % as typed, as in vim's netrw) all add a note of that kind, with its name
  field open. Right-click on "+ Add note" still offers every kind. (Tested; checked live.)

## 94. The notes list is 2.8 inches wide and keeps its width (Dec 9)

- **Request** (Dec 9): "the width of the notes tab should be stored in settings and be adjustable
  per slider additionally to dragging the notes tab wider manually. Also no action should reset
  the notes tab to its original width. Check that nothing does that…" and "should be 3.2 inches
  wide in total".
- **Change (awaiting the owner's test)**:
  - The width is a setting (`notes_width`, 3.2 in at first, 2.8 in = 269 points since Dec 9 by default, 1.5–8 in). Settings →
    Notes → "Width of the notes list" is a slider in inches; dragging the list's right edge
    changes the same setting and saves it when let go.
  - Why it was reset before: egui kept the dragged width itself and shrank it whenever there
    was less room for a frame (e.g. while a window or the search took space), and that smaller
    width stayed. Now the list is drawn at exactly the width in the settings and egui keeps none.
    Only the slider, the drag and importing settings change it (checked by search through the
    code; checked live across search, creating, renaming and deleting notes).
  - **Request** (Dec 9, later): "change default width of notes tab to 2.8 inches". Done: the
    default is now 2.8 in (269 points); a width already saved in the settings is kept (tested).

## 95. C and the colour button both open and close the colour menu; keys inside it (Dec 9)

- **Request** (Dec 9): "currently c opens the color menu and clicking closes but both should open
  and close the menu: clicking on the color button and pressing c. Also add shortcuts for inside
  the color menu: pressing c5 should change the pensize to 5 and pressing cr3 should change the
  color to onecoat red and pensize 3, pressing cg3 instead makes it onecoat green, cy3 yellow,
  co4 makes orange pencolor and pensize 4, cb9 makes black pencolor and pensize 9, cw1 makes
  white color and size 1. these shortcuts can be seen as well when mouse hovering the color
  palette".
- **Change (awaiting the owner's test)**:
  - C and a click on the colour button each open the menu when it is closed and close it when it
    is open. (Since 0.32 a click could only close it: C's own opening had replaced egui's
    toggle on click.)
  - While the menu is open: R red, G green, Y yellow, O orange, B black, W white (the palette's
    colours; the highlighter's G is its lime, and the pencil has only greys, so it has no
    letters) keep it open; a digit 1–9 sets the width to that number and closes it. So C 5,
    C R 3, C G 3, C Y 3, C O 4, C B 9 and C W 1 do what was asked. Upper or lower case is the same.
  - The tooltips show it: a swatch "Red (R)", a width "Width 5 (5)", and the colour button
    explains the keys. (`colorkeys`, tested; checked live.)

## 96. Export a note as a PDF, the pencil with its grain (Dec 9)

- **Request** (Dec 9): "can you build a pdf export feature for onecoat?", then "xnotes also has pdf
  export btw. Just for onecoat i would like to have the nice pencil strokes on there that are
  characteristic to onecoat." and "make the pdf export default to Ctrl+e as a shortcut".
- **Change (awaiting the owner's test)**:
  - **Ctrl+E** (Settings → Shortcuts, "Export the note as a PDF"), **File → Export as PDF…** and
    **right-click a note → Export as PDF…** write the note to `Downloads/<note name>.pdf` (" 2"
    when taken); a message says where, with "Open folder". The open note is exported as shown,
    unsaved edits included; a note picked in the list is read from its file. It runs on its own
    thread, the status line counting the pages.
  - Every page is drawn by OneCoat itself (`pagerender.rs`) at 300 dpi, as the window draws it:
    paper colour, template or pattern, the imported PDF page, the typed text (the phone's fonts),
    then the items — pencil with its grain and pressed-paper light, overlapping pencil strokes
    composited as on screen, the highlighter and translucent ink see-through, text boxes,
    shapes, tape and pictures. A PDF page per page, the paper's size (margins included); a
    canvas is one page the size of its drawing.
  - Each page is one picture in the PDF (`pdfexport.rs`, written by hand, Flate-compressed RGB).
    What we decided: that is what keeps the pencil's grain exactly; the price is that text in
    the exported PDF is not selectable or searchable, and an imported PDF is redrawn as pixels.
    xnotes' own export stays the one for vector PDFs with real text.
  - In the Winlover profile Ctrl+E stays OneNote's search (Find notes) and the export takes
    Find notes' old key (Ctrl+Shift+F).
  - Tested (pen, pencil grain, highlighter, pattern, text box, flow, PDF page, the PDF read back);
    checked live: drawn pen, pencil and highlighter, Ctrl+E, the file compared with the screen.
- **Decided** (Dec 9): replaced by INTENTIONS 98 — the export is now vector with real text; the
  pictures-per-page way and its grain are gone. Ctrl+E, the menus and the Winlover key stay.

## 97. A lighter pencil lead; which pen colours count as pencil (Dec 9)

- **Request** (Dec 9): "please add for the pencil as selectable an even lighter grey", and "we
  wanted make all pen strokes that are done with the "Pen" tool an that are not of full opacity
  and that are not too saturated to be taken as pencil writing. Can you render me a colour palette
  or so to vizualize which colors currently are mapped to pencil and which ones stay rendered as
  pen?"
- **Change (awaiting the owner's test)**: the pencil's colour menu has a fourth lead, **Very hard
  (4H)** 9a9a9a (German "Sehr hart (4H)"), after 2H; the leads go dark to light.
- `examples/pencil_map.rs` prints, from `pencil::is_pencil` itself, which colours are pencil (HSL
  grids per saturation, the pen palette, opacities, widths); the chart sent was drawn from it. What
  it showed about the rule as it stands (12.2): greys and near-greys at 50–90 % opacity and 1–8 px
  are pencil; 91–99 % opacity is still pen (not only 100 %); light pastels up to about 30 %
  saturation count as pencil, while darker colours of 15 % saturation and more stay pen (the "all
  channels similar" test is relative to the colour's brightness); pen-palette Black, Grey and White
  drawn translucent are pencil. The rule itself is unchanged.

## 98. PDF export as vectors and real text, like xnotes (Dec 9)

- **Request** (Dec 9): "why can text in the pdf not be selected?", "how do other apps do it?", then
  "also just simplify the pdf export so that all strokes are exported as usual as vector format and
  text as text like xnote does it. after all if you really like the look of a drawing you can still
  screenshot that. how much will this make the pdf export faster?"
- **Change (awaiting the owner's test)** (`src/pdfexport.rs`; `pagerender.rs` removed):
  - Strokes are vector paths: a stroke of even width is its centre line stroked with round ends; a
    stroke whose width changes is its ribbon's outline (with round ends and a round joint where it
    turns sharply) filled once. One paint per stroke, so translucent ink crossing itself stays one
    layer, as on screen. Pencil is a plain translucent grey line (no grain), highlighter
    see-through at its strength. Shapes, tape and the flow's bullets, boxes and fills are vectors;
    pictures are embedded (with their transparency).
  - Text — the flow and text boxes — is real text: Type 3 fonts built from the same font files'
    glyph outlines the window uses (the weight on a variable font's axis, faked italic/bold as on
    screen), only the glyphs used, each with a ToUnicode map: it can be selected, copied and
    searched, any script included, and looks the same in every reader.
  - What stays a picture (300 dpi): an imported PDF page under a page and a template. The imported
    page's own text is put over its picture, invisible, so it can be selected and searched too.
  - Measured (`cargo run --release --example exportbench`, 10 A4 pages, each 240 strokes, typed
    text and a text box): before 5.6 s and 19.4 MB, now 0.16 s and 1.2 MB — about 35 × faster
    and 16 × smaller.

## 99. The pen is xnotes' Speed pen: the speed fountain pen (Dec 9)

- **Request** (Dec 9): "there is also a pen tool in onecoat. which tool does it correspond to ?
  xnotes has speed, calligraphy, pen, ..", then "make instead onecoats pen map to the xnotes speed
  tool and also in onecoat call it speed fountain pen." and "yeah i want onecoat to be able to show
  speed strokes as xnotes does."
- **Change (awaiting the owner's test)**:
  - Showing: `ink.rs` now carries xnotes' speed pen (`StrokeEngine.speedFactorsOver`, `speedWidths`):
    the nib's raw travel per moving ms in a ±25 ms window (a step slower than a tenth of the top
    speed counts as holding still), made a width factor `1 − strength·smoothstep(0, top, v·scale)`,
    blurred along the path by a triweight bell of `speed_smoothing × width`. A stroke that kept its
    widths at pen-up (the samples' 5th element, all of them) is drawn from those; otherwise from
    its times (4th element). `note.rs` reads `speed_strength`, `speed_top`, `speed_smoothing` and
    `speed_scale`. xnotes' own speed tests (StrokeEngineTest) are in `tests/conformance.rs`,
    ported unchanged, and pass.
  - Drawing: the pen (P) is now called **Speed fountain pen** (German "Speed-Füller") and writes
    tool `speed`, `speed_strength` 0.8 (xnotes' default), no pressure (mouse and touchpad give
    none). While drawing, OneCoat notes when the pointer passed where; every sample gets its time
    from that (whole ms, the capture's curved-in samples by their place along the way), the
    widths are worked out once and kept (5th element), and `speed_scale` is the zoom (screen
    points a content px), as xnotes writes it. The line thins live while drawing.
  - Not written by OneCoat: stabilization (never in a file in xnotes either), neon.
  - Answered along the way: which of xnotes' Speed pen settings land in the note (width, colour,
    pressure and sensitivity as `pressure_min_factor`, speed, smoothing, top speed, neon — copied
    into every stroke) and which only in the tool's settings (stabilization; "constant size" is
    baked into the width).

## 100. Deleting a stroke draws no other stroke again (Dec 10)

- **Request** (Dec 10): "While deleting pencil stroke A a stroke not even overlapping with A is
  rerendered some how … Reconsider if its necessary to rerender them at all … if not maybe you can
  optimize this logic so old penstrokes dont need to be rerendered".
- **Found**: after an edit the window kept a stroke's finished ink (pencil picture, coverage, mesh)
  only when the item at the *same place in the page's list* was unchanged. Deleting A moves every
  later item up one place, so all of them counted as changed and were drawn again. There was no
  reason for it.
- **Change (awaiting the owner's test)**: `layering::carried` matches each item after the edit to
  an equal item before it (the same start and end first, then in order); its finished ink moves
  along to its new place. Only new or changed items are drawn again; the page's composite of
  overlapping pencil strokes is put together again from the kept pictures (no pencil is drawn
  again for that). Tests: `tests/carry.rs`.

## 101. Colour pencils: a light touch leaves less colour (Dec 10)

- **Request** (Dec 9–10): "do you think u can just render every stroke made with "Pen" tool to
  pencil and while doing so invent colour pencils? I would like to see the quality …", then "they
  should get brighter / more opaque on less pressure as less material is taken of and transfered
  onto the paper".
- **Study, not in the app** (`examples/colour_pencils.rs`, sheets sent): ten invented colours plus
  graphite through the pencil renderer; no graphite glints; wax over wax blends like paint (a
  weighted geometric mean, so blue over yellow is green); the pigment left follows the pressure
  ((0.15 + 0.85·p)^1.6), so a light touch is pale and see-through and hard pressure deep and
  saturated. Turning every pen stroke into colour pencil in the app waits for the owner's word.

## 102. Draw on the touchpad after a tap (Dec 10)

- **Request** (Dec 10): "regarding drawing on a touchpad, can you make a setting that can be
  checked which enables the pen already on taptapdrag ? I think my touchpad sometimes requires a
  clickdrag to draw but that feeels unintuitive".
- **Change (awaiting the owner's test)**: Settings → Tools → "Draw on the touchpad after a tap"
  (off by default). With a drawing tool, a tap arms the pen; moving within half a second draws
  from the tap, no button held. A touchpad tells no app when the finger lifts, so the stroke ends
  when the pointer rests 0.3 s, at the next tap (which arms the next stroke) or at a click. A tap
  with no move after it leaves a dot, as before (half a second later). A click held down draws as
  before. Taps reach OneCoat only with tap-to-click on in the system's touchpad settings; where the
  system's own tap-and-drag is on, it already gives a held click and drew before. No
  system-specific code. Logic in `src/tapdraw.rs`, tests in `tests/tapdraw.rs`.

## 103. An About tab in the settings window, from now on (Dec 10)

- **Request** (Dec 10): "from now on (-> Intentions) please in the settings window there should
  be also an about tab. the version should go there also a small bullet point summary of what
  changed in this version plus the licensing of onecoat should be disclosed there".
- **Decided (standing rule)**: the settings window keeps an **About** tab beside **Settings**,
  and every release fills it.
- **Change (awaiting the owner's test)**: the tab shows:
  - OneCoat and its version, which moved there from the top of the settings window;
  - "New in X": a short bullet list in English or German, taken from the version's section in
    `CHANGES.md`;
  - the licence: GPL-3.0-or-later with its no-warranty line, the works by others it contains
    with their licences, and, folded away, the GPL's full text and `THIRD-PARTY-NOTICES.txt`.
  `tests/about.rs` fails while the running version has no section in `CHANGES.md`, so a release
  cannot forget its list. The help (F1) finds it under "version" and "licence".

## 104. gg and G in vim paging (Dec 10)

- **Request** (Dec 10): "then pls add gg and G shortcuts to the vim paging mode".
- **Change (awaiting the owner's test)**: with "Vim keys on the page" on and not typing, **gg**
  shows the first page fitted, **G** (Shift+G) the last, gliding there as J and K do. As in vim,
  the two g's need no hurry; any other key between starts over. Both are shortcuts that can be
  changed in Settings → Moving around (gg: the key pressed twice). Tests: `tests/settings.rs`,
  `tests/pagefit.rs`.

## 105. Ctrl+ and Ctrl− only zoom (Dec 10)

- **Request** (Dec 10): "bugfix : ctrl+ seems to for no reason scroll down scroll back up and
  then zoom in instead of simply zooming in. Ctrl - as well".
- **Found**: in each frame the window took the zoom for laying out the pages *before* moving the
  view on, and the scroll offset *after*. While a zoom glided, every frame drew the pages at the
  previous frame's zoom but at the new offset: the page jumped up, then caught up. A zoom key
  (25 % at once) made it plain; pinch and Ctrl+wheel had it too, in smaller steps.
- **Change (awaiting the owner's test)**: zoom and offset are both taken after the view has moved.
  Measured live (zoom slowed down, frames captured): the page gap went 593 → 590 → 587 → 615 …
  before, and 593 → 607 → 619 → 623 → 624 after, which is just the zoom about the window's middle.

## 106. Counts before the vim page keys: 4j, 22k (Dec 10)

- **Request** (Dec 10): "also feature: j and k in paging mode should also allow things like 4j
  or 22k or so".
- **Change (awaiting the owner's test)**: with "Vim keys on the page" on and not typing, digits
  typed first are a count, as in vim:
  - **4j** / **22k** show the page that many pages on or back, fitted, stopping at the first
    and last page;
  - **5G** or **5gg** shows page 5;
  - **3h** / **3l** scroll three times as far.
  Any other key drops the count; a 0 first is no count. Nothing shows the count while it is
  typed. Tests: `tests/settings.rs` (Count) and `tests/pagefit.rs` (step_by, numbered).

## 107. The input log records taps and clicks (Dec 10)

- **Request** (Dec 10): "can you make the Input log in the settings also record taps and clicks?"
- **Change (awaiting the owner's test)**: besides wheel, pinch, pointer moves and the view, the
  log (Settings → Debug → Input log) now has a line for:
  - every button going down and up, with its place and Shift/Ctrl/Alt (`button Primary down at
    812.0,433.5 mods=-`). A touchpad tap arrives as such a click only when the system's
    tap-to-click is on; a tap with no button line never reached OneCoat;
  - every touch of a touchscreen (`touch 7 Start at …`), and the pointer leaving the window;
  - what the page made of it: `page: click x2 (tool Draw(Pen))`, `page: drag Primary starts` /
    `ends`;
  - with "Draw on the touchpad after a tap": each of its steps (Start, Dot, End).
  Test: `tests/inputlog.rs`.

## 108. Big pens in the toolbar (Dec 10)

- **Request** (Dec 10): "currently pen icons are quite small. can you make them bigger and arrange
  them like so? ofc their resolution should be larger as they are larger in case you stored them
  as raster images." (with a sketch: the three pens about two and a half times as tall as the
  other icons, upright side by side after the eraser).
- **Change (awaiting the owner's test)**: the toolbar is 64 points high (was 44) on every tab;
  the speed fountain pen, the pencil and the highlighter are tall buttons, 38 × 54 points, each
  drawn 54 points high in the colour it draws in. The other buttons stay as they were, centred
  in the row. The icons are SVG files drawn at the size and screen density they are shown at, so
  they are as sharp large as small (`tests/icons.rs`).

## 109. Shift or Ctrl click adds to the selection and takes out of it (Dec 10)

- **Request** (Dec 10): "when selecting images per click i would like that i can use Shift or
  ctrl to click and add other images to selection", then "also removing an image from selection
  should work with shift or ctrl".
- **Change (awaiting the owner's test)**: with the Hand or Lasso tool, Shift+click or Ctrl+click
  on an item adds it (with its group) to the selection, or takes it out when it is in it already;
  taking out the last one leaves nothing selected. It works for every item a click can select
  (pictures, strokes, text boxes), not only pictures. A Shift/Ctrl click beside every item keeps
  the selection; a plain click selects only the item clicked, as before. An item on another page
  starts a new selection there (a selection is on one page). Tests: `tests/select.rs`.

## 110. Keyboard modes, and shortcuts listed by mode (Dec 10)

- **Request** (Dec 10): "i see that there are many modes in onecoat and many events that have to
  be handled. please restructure the settings file to list the shortcuts in the order depending
  in which mode i am in. F.e. i think it should be one navigation mode in that i can do Ctrl+w+h
  to one tab left and Ctrl+w l to go one tab right. navigation mode has this submode i call
  paging mode where i can do j or k or G to page the note. Then in paging mode i can do all these
  things like v,p, Shift+p to use the tools like hand,pen,pencil etc. Maybe you can also
  restructure the code to use such modes if it helps for organization".
- **Decided**: the keyboard is in one mode at a time, decided once per frame (`src/modes.rs`):
  an **overlay** (a shortcut being set, the colour menu), **typing** (a field, a text box, the
  note's text, or vim's normal mode in it), or **navigation** in one of the three panes. On the
  page, navigation is **paging mode**. Every shortcut has a scope: everywhere, panes (Ctrl+W h/l,
  in navigation and vim's normal mode), paging, lists, typing (`Action::scope`).
- **Change (awaiting the owner's test)**: the settings window lists the shortcuts under these
  modes, in this order: Everywhere, Panes (navigation), Paging mode, Folder and notes lists,
  Typing, each with a line saying when it works. Under each mode, the keys that cannot be changed
  (Ctrl+W h, 4j, arrows, Home/End, Delete, Escape, the list keys, vim's normal mode keys …) are
  shown greyed out beside the ones that can. The settings that belong to a mode (vim keys on the
  page, vim keys while typing) are at its top. Paging mode's keys (tools, paging, page changes)
  now work only on the page, no longer while the folder or notes list has the keys. Tests:
  `tests/modes.rs`, `tests/settingslist.rs`.

## 111. Panes named, two notes side by side, and the command line (Dec 10)

- **Request** (Dec 10): "update the glossary with the idea of modes. also update it regarding the
  fact that we now call the folder tab "folder pane" the notes tab "notes pane" and the content
  tab "content pane" however settings window is called a window or "subwindow" as it is floating
  and movable. The two panes "folder pane" and "notes pane" together build a unit called
  navigation panes. so in the "navigation notes pane" mode please add that i can type "v" and it
  opens the other note in parallel, hiding the two left tabs. this should also be possible via
  rightclick the note -> "split vertical left" open in parallel. From that point on i naturally
  should be able to switch between those two notes using Ctrl+w h and ctrl+w l. typing :q in one
  of the notes will then close the note and reopen the folder tab and notes tab". Then: "also
  merge the :q command line with the ctrl-p command line. in vim mode it is fired by :q in the
  rentner and winlover profiles where vim mode is off by ctrl+p. :qa closes onecoat completely :q
  closes the current pane, while using :q in the folder pane or notes pane will close both like
  ctrl+shift+B does".
- **Decided**: the words are in `GLOSSARY.md`: folder pane, notes pane, content pane, navigation
  panes (folder and notes pane as one), window / subwindow (floating, movable: settings, help …),
  mode, navigation mode, paging mode, side by side, command line. In the code the content pane
  is `Pane::Content`.
- **Change (awaiting the owner's test)**:
  - `v` in the notes pane (with vim keys) or right-click a note → "Split vertical left: open
    beside" opens it on the left of the note shown, with the keys; the navigation panes hide.
    Since j and k show each note they reach, `v` on the note shown opens the note shown before
    it on the right (browse to a note with j, press v: both are side by side). The note with the
    keys has a purple frame; Ctrl+W h / l move the keys between the two, a click on the other
    note too. Each note keeps its own view, selection, typing, undo and render workers
    (`src/app/splitui.rs`, `src/split.rs`).
  - The palette is the command line: with vim keys `:` opens it with the colon typed (in
    navigation, and in vim's normal mode in the text); Ctrl+P opens it always. `:q` (also `:quit`,
    `:close`, `:q!`) closes the pane the keys are in: one of two notes side by side (the other
    fills the content pane, the navigation panes come back), the only note (the keys go to the
    notes pane), or in the folder or notes pane both navigation panes (as Ctrl+Shift+B). `:qa`
    (`:qall`, `:quitall`) closes OneCoat. Without vim keys the commands are found by name
    ("close", "quit", "beenden"). With manual saving and edits not saved, `:q` leaves the note
    and says to save first. Tests: `tests/split.rs`, `tests/panes.rs`.

## 112. Scrolling and zooming exactly as in Firefox; touchpad zoom behind a setting (Dec 10)
- **Request**: "Please reconsider the whole scoll and zoom logic and make scrolling behave exactly
  like in firefox. Thoroughly test with screenshots that is behaves the same and look into
  forefox code as well. You can discard what is said before about how zooming should behave or
  be smoothed etc and the corresponding debug settings. I gave up to teach you remotely what i
  want in this setting i think its better you look at how firefox does it and implement it in a
  way the display behaves the same. and please put zooming with the touchpad altogether behind a
  setting that is per default off." Then: "you can make release 0.35 after the zooming works
  correctly".
- **Decided**: Firefox's model replaces the earlier ones (INTENTIONS on smoothing, low-pass
  filters, pinch-ignoring and their debug settings are void). Numbers from Firefox's source
  (layout/generic/ScrollAnimationBezierPhysics, apz) and measured on Firefox 161 under Xvfb:
  - Wheel notch: 6 lines × 19 px = 114 px, Bezier glide of clamp(2 × average of the last three
    notch intervals, 50, 200) ms (no history: 200 ms). A notch mid-glide retargets and keeps the
    speed (first control point from the current velocity, second at (0.6, 1)). Notches add up
    exactly.
  - Arrow keys 3 lines (57 px), Page Up/Down and Space the window less 2 lines, Home/End: 150 ms.
  - Touchpad (pixel deltas) moves at once; after the fingers lift it flings with friction
    0.002/ms, from 0.5 px/ms, stopping under 0.01 px/ms.
  - Zoom: Firefox's levels 20 %…500 % (`ZOOM_STEPS`), one per Ctrl+wheel notch, Ctrl± and the
    buttons, at once, keeping the top of the view; Ctrl 0 to 100 %.
  - Touchpad zoom (pinch, Ctrl with two fingers) only with Settings → Moving around → "Zoom with
    the touchpad", off by default. Removed: scroll/zoom smoothing, filter stages, ignore
    scrolling during a pinch.
- **Change (awaiting the owner's test)**: `src/view.rs` rewritten (`smooth.rs` gone),
  `tests/view.rs` 18 tests on the Firefox numbers. Side by side with Firefox (same Xvfb, same
  xdotool input): two notches 228 px in ~135 ms vs Firefox ~150 ms; arrow 57 px in ~145 vs ~170
  ms with the same curve; PageDown the same curve to within 5 %. Found on the way: keys glided
  from the last frame's clock (after an idle they jumped); `View::set_clock` fixes it. Under
  xdotool (XTest) winit reports one wheel click twice (press and release); real wheels go
  through XInput valuators and give one notch.

## 113. Highlighter colour menu keys: size in tens first, then the colour (Dec 10)
- **Request**: "for the highlighter color menu btw shortcuts should work in a way that c1r does
  the highlighter in pensize 10 in a low opacity red. and c2g in pensize 20 low opacity green
  etc."
- **Decided**: in the highlighter's colour menu a digit is the width in tens (1 = 10 … 9 = 90)
  and the menu stays open until it also has a colour; the letter may come first too (C Y 4 =
  yellow, 40). "Low opacity" is the highlighter's own 35 % strength (`HIGHLIGHTER_ALPHA`). The
  highlighter had no red: red (#ff3030) is added to its colours. Pen and pencil keep C R 3
  (digit = width, closes the menu).
- **Change (awaiting the owner's test)**: `src/colorkeys.rs` (`closes`, tens for the
  highlighter), `tests/colorkeys.rs`.

## 114. The pen in use sinks onto the page and has drawn a little stroke (Dec 10)
- **Request**: "Could you please move the pen tools a bit to the right and make them go down a few
  millimeters when selected? Also make a very small stroke beneath for more user immersion. i
  build you reference like images for the pen or pencil tool but please also do for the
  highlighter". Then: "also make the pens images and strokes plus pencil lead and pen and
  highlighter lead change color when a different color is selected".
- **Decided**: 14 pt more room before the pens; the pen in use sinks 11 pt (about 3 mm, over the
  ribbon's edge) with no box behind it, and a short curl leaves its tip in its colour (the
  highlighter: a short broad translucent band from its chisel). Body band, lead/tip and the curl
  all take the chosen colour.
- **Change (awaiting the owner's test)**: `pen_button` in `src/app.rs`. Then: "then pen tools and
  stroke should though not get out of bounds": resting pens sit 5 pt higher and the one in use
  sinks 6 pt, so pen and stroke stay inside the ribbon (clipped to it).

## 115. The pencil icon shows its lead's grade (Dec 10)
- **Request**: "also make sure that the pencil icon has on it the B HB or 4H sing when the User
  changes color of pencil like following:" (the example image did not arrive).
- Then the owner's picture of a dark pencil with "4H" in white between its two edge lines,
  turned a quarter, and: "the text should be 90 deg rotated like i showed"; the picture was
  "blurred accidentally".
- **Change (awaiting the owner's test)**: the grade from the lead's name (6B, HB, 2H, 4H) is
  written small and white between the pencil body's two edge lines, along the pencil, reading
  upwards (as in the picture). `pencil_grade` in `src/app.rs`.

## 116. A more three-dimensional pencil (Dec 10)
- **Request**: "can you make the pencil more 3d?"
- **Change (awaiting the owner's test)**: the pencil icon is lit from the left: a lighter left
  face, a shadowed right face and a sheen on the middle one; the sharpened wood is lighter on
  the left and darker on the right; the lead has a small highlight. All shading is white or
  black over the lead's colour, so every grade keeps it. `PENCIL` in `src/icons.rs` and
  `icons/pencil.svg` (the app reads that file before its built-in drawing).

## 117. Every pen tool in 3D, with black outlines; the tools named in the glossary (Dec 10)
- **Request**: "update pen tools to glossary a name for pen pencil highlighter eraser etc. yes
  okay now the pencil or any pen tool for that matter gets that 3d effect. Also they should have
  black borders not purple."
- **Change (awaiting the owner's test)**: pen and highlighter shaded like the pencil (lit from
  the left: light left face, shadowed right face, shaded band, cap and tip); the pen tools'
  outlines are black whether in use or not. `src/icons.rs`, `icons/*.svg`, `pen_button`.
  GLOSSARY: pen tools / drawing tools, pen (speed fountain pen), pencil, highlighter, eraser,
  hand, lasso, text tool.

## 118. Split marks (s, v), selection marks (ms, Shift+J/K) and paging the other note (Dec 10)
- **Request**: "when in split view i want that i can press Shift j or Shift k to page the *other*
  note without switching the focus permanently using Ctrl+w j or Ctrl +w k. So Shift should in
  content mode (when in split view) shift temporarily shift the focus to the other content
  window to be able to page in it without leaving your own!"
- **Request**: "i want to be able to type ms ("mark for selection") on a note in the notes pane.
  To select and deselect it. also Shift +j / k should enable me to select multiple notes below
  or above it."
- **Request**: "i want to be able to type mv ("mark for vertical split") on a note to it receives
  a small split view icon … mv should also unmark from split view and only 2 files can be seen in
  split view at a time. also when i have marked a note for split view i need to be able to go to
  another folder to select the other note and mark that for split view. the first time i press mv
  on a note it marks it for right split view the second time on the same time unmarks it. if i
  already marked one for right split view and press mv on another note it becomes marked for left
  split view." With two pictures: a small rounded box split in two at the row's right end, the
  marked half white, the other grey.
- Then: "for now it should start the split as soon as soon as v is typed. also please i want to
  change some shortcuts from before. it should be "s" not "mv""
- **Change (awaiting the owner's test)**:
  - In the notes pane (vim keys) `s` marks the note for the split view: the first mark is right,
    the next note marked is left; `s` again on a marked note unmarks it; a third note takes the
    left place. Marks stay while you go to other folders. The row shows the split icon (marked
    half white). `src/splitmarks.rs`.
  - `v` opens the split at once: both marked notes (left and right); with only one marked, that
    one on its side and the note under the cursor on the other. Opening clears the marks. With
    no marks `v` works as before.
  - `ms` marks or unmarks the note under the cursor for selection; Shift+J / Shift+K select on
    to the notes below / above.
  - Beside another note, in the page, Shift+J / Shift+K page the other note; the keys stay in
    your own (`other_page_keys` in `src/app/splitui.rs`).
- **Decided** (by me, following "don't ask about edge cases"): a third `s` replaces the left
  mark; with one mark and the cursor on that same note, `v` falls back to the old split.

## 119. The notes pane's right border no longer shines through the settings window (Dec 10)
- **Request**: "bugfix: please fix that the notes pane right border shines through the settings
  window"
- **Change (awaiting the owner's test)**: the border's drag strip is drawn in the background
  layer, so windows cover it.

## 120. New notes are A4 upright and open zoomed in (Dec 10)
- **Request**: "make the default note type created A4 hochkant but also make sure that it zooms in
  when creating such a new note" (with a screenshot of a new note shown small).
- **Change (awaiting the owner's test)**: "+ Add note", Ctrl+N and A or % make an A4 upright
  note unless another kind is chosen (Settings, Notes). A new upright note opens zoomed in so its
  page fills the pane's width, its title still in view (`pagefit::fill_width`). Settings saved
  before hold the old default (A4 landscape) under `new_note`: that turns into upright once; the
  kind is now saved as `new_note_kind`. The button's tooltip names the kind set.

## 121. Ink drawn around flow text stays where it was drawn on the phone (Dec 10)
- **Request**: "please make sure that circle that closely was drawn around a word in flow text of
  xnotes comes out the same way in OneCoat. It happened to be now and then that the circle was
  half a line or a line below or above from where it should be." With the note "C2 Math" and
  screenshots of it on the phone and in OneCoat.
- **Found**: every typed line on that page sat ~15 units (≈ 5 pt) lower than on the phone. Four
  inline-code lines above it (`ax² + bx² + c = 0` and a fraction drawn in code) were each 3.7
  units taller: OneCoat draws the generic mono with Roboto Mono, whose lines are 12.5 % taller
  than the phone's Droid Sans Mono.
- **Change (awaiting the owner's test)**: the generic mono measures its lines with Droid Sans
  Mono's metrics (ascent 1901, descent 483 per 2048), as the phone does; its glyphs are still
  Roboto Mono (same advance width). `src/flowfonts.rs`; tests in `tests/flowlayout.rs`.
- **Requirement** (the owner): "flow text and strokes must be rendered with the same positional
  relation to each other as in xnotes meaning so that marking text with a highlighter and syncing
  wont lead to a weird displacement between highlighted text and highlight." Every line of flow
  text must sit exactly where xnotes lays it out (same line heights, breaks and positions), in
  both directions of sync; any layout difference to the phone is a bug.

## 122. Ink on a line of typed text moves with the line (Dec 10)
- **Request**: "What are the problems when making strokes that are touching flow text move along
  with flowtext when it gets moved by insertion of newlines or so?" Then, of the options offered:
  "i like the first option. Implement that!" (OneCoat moves the ink when an edit in OneCoat moves
  its line; the moved ink is saved, so the phone shows it there too; no format change.)
- **Change (awaiting the owner's test)**: when typing in OneCoat moves a line up or down on its
  page (Enter, deleting lines, pasting), strokes and shapes on that line move with it, in the same
  undo step. On a line means: not taller than 1.8 lines, its middle within the line, and most of
  its width over the line's words (half a line height of room each side), as a circle round a
  word, an underline or a highlight is. Ink beside the words (handwritten formulas), taller
  drawings, ink on empty lines and ink on a line that moves to another page stay. Paragraphs are
  matched between before and after by their text, so the edited one and those around it are told
  apart. `src/inkfollow.rs`; Settings, Typing: "Ink follows the typed text" (on).
- Then: "maybe make sure for this feature that only visible characters can drag strokes that
  they are covered by. but not invisible characters like spaces and tabs page breaks .." A line's
  words are its visible characters only: spaces, tabs, page breaks and other control characters
  and zero-width characters carry no ink (`visible` in `src/inkfollow.rs`).
- **Decided** (by me): edits on the phone do not move ink (xnotes is unchanged); a handwritten
  letter lying right on a single typed letter counts as marking it.
- **Extended by 162** (Dec 14): now part of the stroke-text overlap handler; whole drawings move,
  not single strokes, and drawings near text keep their distance. The setting was renamed.

## 123. Enter on a full page eats blank lines before text overflows (Dec 10)
- **Request**: "it doesnt make sense that when i edit flow text in page 3 that can mess up the flow
  text in page 11. [...] page 3 (having for illustrative purposes 6 lines only and 6 lines maximal.
  " heading1 heading2 " so now when i enter a newline after "heading1" heading 2 should come on
  line down naturally. However the newline below it will not transfer to page 4 because it is a
  whitespace character - it gets removed to make space. inserting another newline after heading1
  will now remove the line before heading 2 and add one after heading1 - effectively moving the
  cursor down only. [...] This "smart overflow stopping ( whitespace gets eaten first)" behaviour
  should be the default but togglable in the settings. when i press enter but the caret is already
  in the last line i should ofc be able to overflow that newline to the next page however having a
  page like " Text Text2 Text3 Text4 Text5 Text6 Text7 " pressing enter to insert a newline after
  Text4 should just overflow the text to the next page."
- **Change (awaiting the owner's test)**: when Enter would push the last line of the caret's page
  on to the next page, blank paragraphs below the caret on that page are removed, the lowest
  first, until the page's text fits again. With no blank line below the caret, or the caret on
  the last line, the text overflows as before. Blank means no visible character, not a list item,
  no table, no page break. Same undo step as the Enter. `src/overflowstop.rs`; Settings, Typing:
  "Enter on a full page uses blank lines first" (on).
- **Decided** (by me): only Enter makes room this way (typing a long word or pasting still
  overflows); the red glow, crop and cut-to-clipboard ideas were not built, since the owner liked
  this one most.

## 124. Enter, Shift+Enter, Ctrl+U and clicks into white space, as in other editors (Dec 11)
- **Request**: "word1 word2 / word3 [...] click 4 spaces after the "2" [...] enter the word "Haus"
  and press enter then enter Katze [...] Make it so that it results in "word1 word2    Haus /
  Katze / word3" when enter was pressed and [Katze far right, below the caret] when Shift enter
  was pressed. Think about the editor behavior in case there are some tabs before the text."
  With two tabs before the line: Enter gives the new line the same two tabs, Shift+Enter puts
  Katze below the caret. Ctrl+U after "Haus" [the owner's example showed the line unchanged];
  Ctrl+Backspace after "Haus" leaves "word1 word2 ". "Think about this and reimplement the logic
  so that editor feels like others and not weird." Then: "regardless of where tabs are i should
  be able to click anywhere to input text. In emergencies tabs need to be split into spaces:
  "Haus \tab \tab Katze" should result in "Haus   Esel   Katze" when i click two spaces after
  "Haus " and enter "Esel"."
- **Change (awaiting the owner's test)**:
  - Enter starts the new line with the line's own indent (the Tab levels) and leading spaces
    and tabs, as vim's autoindent; not in the column a click started writing in. (Before, Enter
    kept that column: INTENTIONS 41's "stay as indented as the clicked position" now holds for a
    click into an empty line, whose indent and spaces are the line's own.)
  - Shift+Enter starts the new line's text right below the caret (indent steps plus spaces).
  - Ctrl+U deletes back to the line's leading white space, as vim's insert-mode Ctrl+U; a
    second Ctrl+U deletes that too. Ctrl+Backspace deletes the word before the caret (as
    already).
  - A click inside a line's indent, left of its text, writes there: the indent past the click
    becomes spaces, so the text stays where it was until something is typed. A click next to tab
    characters writes there and those tabs become spaces (a tab is a space wide in xnotes, so
    nothing moves). Both happen only when something is typed.
- **Decided** (by me): the owner's Ctrl+U example showed the line unchanged; I took vim's Ctrl+U
  (keep the indent, delete the text before the caret) as meant.

## 125. The caret shows when it moves; typing feels fluid (Dec 11)
- **Request**: "I want the blinking cursor regardless of the blinking schedule to appear whenever
  it changed its position. Look how other texteditors do it f.e. vim." and "Text editing in
  content pane has sometimes long reaction times. Write some text and measure reaction times and
  improve them, so it feels fluid."
- **Change (awaiting the owner's test)**: the caret shows and starts blinking anew whenever its
  place on screen changes, also when Tab or Shift+Tab moves the line. Measured with
  `examples/typebench.rs` on a real 250 KB note (release build): a keystroke took 1.6 ms, of which
  one of the three layouts was redundant (now two); the save 0.8 s after typing stops took 62 ms,
  which froze the window once at each pause: its history copy is now written in the background
  (34 ms left, mostly writing the note's zip).

## 126. Zoom so the page fills the width: Ctrl+Shift+Plus and a button (Dec 12)
- **Request**: "want a shortcut ctrl shift + which zooms into a page in a way that the width is
  fully filling the place that is given to the note. like 100% zoom but not 100% of the note
  should fill the content pane but 100% of the notes width should fill the content pane. I also
  want a corresponding button next to the 100% zoom button."
- **Change (awaiting the owner's test)**: Ctrl+Shift+Plus, and a button (a page between two bars)
  right of "100 %" on the View tab, zoom so the page in view fills the notes pane's width (a
  small margin each side); what was at the top of the view stays at the top.
  `pagefit::fit_width`.

## 127. Links in an imported PDF are clickable (Dec 12)
- **Request**: "If a note is created by importing a pdf that contains urls, these URLs should be
  clickable, regardless of if they lead to internet or if they lead to another part in the pdf.
  If the former is the case then the browser needs to gain focus so we click and directly see
  the website. If the latter is the case, OneCoat should directly scroll to the Page that was
  linked."
- **Change (awaiting the owner's test)**: the PDF's link annotations are read when a note with a
  PDF is shown (on a thread). With the Hand tool a click on a link follows it (Ctrl+click with any
  tool); the pointer becomes a pointing hand over one. A web address (http, https, mailto only)
  opens in the default browser, which comes to the front; a link to a page of the PDF (explicit
  or named destination) scrolls that page's top to the window's top at the same zoom.
  `PdfDoc::page_links`, `platform::open_url`.
- **Decided** (by me): with a drawing tool a plain click still draws a dot, so links need Ctrl
  there; other address kinds (files, scripts) are never opened.

## 128. Open notes where I left off; Most Recent View / Edit bookmarks (Dec 12)

**Request** (owner): "The page where i left of is stored as a special bookmark in the note called Most Recent View. And another one called Most Recent Edit" — on by default; going from note A page 5 to note B and back lands on page 5. A second setting "show bookmarks" shows both as clickable page markers like copyshop page markers: red with an eye icon (view), blue with a pen icon (edit), at the top of the note over the page's right side.

**Change (awaiting the owner's test):**
- Setting "Open notes where I left off" (default on): leaving a note or quitting stores the current page as the bookmark "Most Recent View"; each stroke stores its page as "Most Recent Edit". One bookmark per label, no undo step, saved with the note (normal xnote bookmarks, no format change). Opening the note scrolls to the "Most Recent View" page.
- Merge: for these two labels, my copy wins, so they never double up.
  - Changed with 163: these two are now merged three-way like the note's other fields, with the symmetric tiebreak, so two OneCoats on one vault do not write them back and forth.
- Setting "Show bookmarks" (default off): red eye tab and blue pen tab with the page number; clicking one scrolls to that page.
- Owner: "it is essential that they are "docked" to the white page top (or right side) lets get both versions to compare or as a switchable setting." The tabs stick to the page in view; setting "Bookmarks on the page's right side" (default off = top). When the page's edge is out of view they wait at the pane's edge.
- Owner: "the page markers should also not have such a strong border." A thin edge in a darker shade of the marker's colour (replaced by the owner's sketch below).
- Fix: a note restored from the open-note cache now also opens at "Most Recent View".
- Owner's sketch (a screenshot of the note's grey header with one red marker drawn in, its lower end overlapping the page's top edge, with an eye and a page number on it) and proof-of-concept rounds (images Claude drew of the markers at rest, hovered, folded; decided by the owner: "yes build like this"):
  - Attached to the page: the marker's foot lies on the top of the page in view, flush with its right edge; it sticks up into the grey above. Square corners. Fainter colours; the foot on the page an even fainter version of the same colour; a thin edge in the marker's colour.
  - Order from the right: eye ("Most Recent View"), pen ("Most Recent Edit"), the owner's own markers, then + ("make three of those makers … one with a plus which opens a dialogue for creating a new marker"). "if there are too many to show they go into the list": a "+N" marker left of the own ones lists them.
  - The arrow round the eye and the pen runs clockwise.
  - Hover: "it should graphically bend a bit in a curvy way like a biegebalken"; the owner's curve: in y = 0…10, tangent (0,1) at y = 0 and parallel to (1,2) at y = 10, cubic in between → x(y) = 0.04y² − 0.001y³ (tip at 3, chosen by Claude), both sides follow it (sheared). "timely interpolate between the straight and bended version": eased over 0.18 s; snapping back takes a quarter of that (0.045 s, see 142). "hovering on a marker reveals its title".
  - "on the overlapping section of the plusmarker is a small "v" like arrow down. When clicked the markers still work but only their overlapping region is visible. when hovering that arrow already this is previewed". Folded, the arrow is ^; the folded state is an app setting ("Fold the bookmarks"), kept with the other settings.
  - Right-click on an own marker: "Remove bookmark" (Claude's addition).
  - The "right side" docking switch is gone: the owner chose the top.
  - Owner: "Make sure that the border between the overlapped and nonoverlapped region is aligned with upper border of the white page … write tests to ensure that". The markers stand exactly on the top edge of the page in view, or of the next page when that one's top is scrolled away; with no page top in the pane (middle of a tall page) they hide rather than float. `markers::anchor`/`parts`, tests/markers.rs.
  - Owner (the first fix was wrong: it moved them to the page in view or hid them, and screenshots of the app taken before it, where the markers sat lower than the page edge, were sent as if aligned): "Regardles of how i scroll the upper border of the first page of a note should align with the overlap no overlap border of a marker." The markers stand on the first page's white paper edge and scroll with it; `markers::first_paper_top` is the one formula the pages are drawn from and the markers read (the paper edge, not the content box inside its margins). Test: every scroll offset and zoom.
  - Owner, with a sketch (a page break: the bottom of one page, the grey gap, the top of the next; in the gap at the right a blue and, right of it, a red tab drawn in): "i partly changed my mind on the fact that markers are only shown on the first page. i want you to also show them between pages in a reduced version" and "the markers should have the same width as they have when appearing on top of the first page". Every gap between two pages has a row of reduced markers: same width and columns as the top row (eye on the right, pen, own markers; no + and no v), exactly as high as the gap (owner: "they dont fill the gap in y direction perfectly but this required as i want the illusion of that both papers cover the bookmark"; at first they were 55 % of it), with side edges only, and the paper above casts its 3 px shadow onto them; hover shows the title, a click goes to the page. `markers::between`, tested.
  - Owner's answers to Claude's questions (0.40.0): the own markers' colours stay automatic (in turn from a palette); reduced markers in every gap, not only near the page in view; the recent bookmarks on the phone are fine as they are; right-click on an own marker should also offer "Rename" (to do).
  - Owner, on a screenshot of the 0.40.0 debug build (a note with 18 own markers: the row reached so far left that the markers covered the note's title "Analysis" and its date above the first page): "fix that bug! but do it by letting the markers go no further as the mid of the page". The top row starts no further left than the middle of the first page; what does not fit goes into the "+N" list. `markers::room`, tested for any page and marker count.
  - Owner: "it would be nice when the page i want the bookmark to be on is autodetected from which page i am on in the moment that i am clicking the plus marker". The + on the first page already fills in the page in view; on Claude's proposal ("a small + in every gap row as well - yes! do that") every gap row starts with a small +, and it fills in the page below that gap, the page whose top edge it stands on, as the top + does for page 1.
  - Owner: "is the last edited bookmark also in there currently i cannot see it in v40". In 0.40.0 only a drawn stroke set "Most Recent Edit", so after typing, text boxes, pictures or erasing the pen marker was missing. Now every change sets it: the page the change touched (the page in view when it is among them), and for typing in the text flow the page in view. `Session::mark_edited`, tested.
  - Owner: "the arrow should be able to react to a click or tab in hand mode". A touchpad tap or a quick click often slides a few px, which egui counts as a drag (in the hand tool: scrolling the page), not a click. The fold arrow and every marker (top row and gaps) now own presses on them: let go on them after sliding at most 12 px counts as a tap. `markers::tapped`, tested; checked live in the hand tool (a 5 px slide-tap folds and unfolds).
  - Owner: "there should be a keypboard shortcut to make a new bookmark at the current page in navigation mode as well as in split view; set Ctrl + B A for "Bookmarks Add"". Ctrl+B, then A opens the new-marker dialog with the page in view, in every navigation pane (folders, notes, page) and with two notes side by side (for the active one); while typing in the text Ctrl+B stays bold. A fixed key, listed with Ctrl+W h / l in the settings (changeable since INTENTIONS 138).
  - Owner: "how to delete bookmarks in v40?" In 0.40.0: right-click one of your own markers on the top row, "Remove bookmark". Now the reduced markers between pages have the same right-click menu. "Most Recent View" and "Most Recent Edit" are kept by OneCoat and have no remove.
  - With two notes side by side both draw their markers; their widget ids now include the pane (the debug build had flagged them as the same widgets).

## 129. No pictures in example notes that could look like graphics errors (Dec 12)

**Request** (owner): on a screenshot of the test note "Algebra" (a generated picture of narrow
colour-gradient stripes inside its imported PDF), "wtf is this", then: "please use never use
pictures that can look like graphic errors in example notes."

**Accepted change:** example and test notes only hold calm pictures that cannot be mistaken for
a rendering fault: no noise, no colour stripes or gradient grids, no test patterns. The test
vault's PDF pictures were replaced by a sky, meadow and sun. The sample notes in the release
(`sample-notes/`) hold no pictures.

## 130. A pasted picture switches to the hand (Dec 12)

**Request** (owner): "make sure that when i paste an image from clipboard that onecoat changes
automatically to hand mode (v) so i can drag it to the right position."

**Change:** pasting a picture (Ctrl+V of a picture, or of a picture file's path) puts it on the
page, selects it and switches to the Hand tool (V), whatever tool was active, so dragging moves
it right away. Pasted text keeps the tool. `editor::tool_after_paste`, tested.

## 131. The speed pen's settings, as in xnotes, kept in settings.json (Dec 12)

**Request** (owner): "please also make the attributes of the speed pen adjustable inside onecoat. I
want to configure the correct speed thickness relation etc like i can in xnotes and it should if
possible be saved to my settings.json"

**Change:** the pen's menu (C) and Settings → Tools and drawing show xnotes' pen-menu sliders for
the Speed pen: Thinning (strength 0 to 0.92), Smoothing (blur 0 to 1 pen widths), Top speed
(log scale, a third to three times xnotes' 0.6 dp/ms, 50 = default), each 0 to 100 as on the
phone (xnotes' ToolConversions), plus the width (xnotes' 1 to 20 px) and Reset. A sample line,
written slowly at both ends and fast in the middle and drawn at twice the size, shows the
result while the sliders move. They are kept in OneCoat's settings.json as `speed_pen` with
xnotes' own names (`speed_strength`, `speed_smoothing`, `speed_top`, `base_width`), and every new
stroke carries them as xnotes writes them (smoothing and top speed only when not the default), so
the phone draws it the same. xnotes' pressure and sensitivity sliders are left out: a mouse or
touchpad gives no pressure. `draw::SpeedPen`, `stroke_with`, `preview_line`; tests in
tests/draw.rs and tests/settings.rs.

## 132. Every pen colour as a text colour and a highlight (Dec 12)

**Request** (owner): "also all colors i can choose for pen should be available as text and
highlight color too"

**Change:** the text's right-click menu (Text colour, Highlight) keeps its own colours first (notes
already use them), then, under the heading "Pen colours", every colour of the pen's palette, each
with its swatch. `draw::text_colors`, `draw::text_highlights`, tested. The highlighter tool's own
palette is unchanged.

## 133. With two notes side by side, the keys follow the mouse (Dec 12)

**Request** (owner): "in split view alone moving the mouse should let initiate a focus switch"

**Change:** with two notes side by side, moving the mouse onto the other note gives it the keys
(the purple frame moves), without a click. Not while a mouse button is held (a stroke or a drag
stays with the note it began on), not while a menu or dialog is open, and not over the gap
between the notes or over anything drawn on top. Ctrl+W h / l and a click still work.
`split::hover_switch`, tested; checked live in the debug build.


## 134. Both tap-draw delays adjustable, tap-draw off by default (Dec 12)

**Request** (owner): "make both tap-draw delays adjustable in settings and set it off per default.
I will just trust that my touchpad can forward normal drag and drop movements."

**Meaning:** the owner relies on the system's own tap-and-drag (a tap turned into a held click),
which OneCoat draws with like any click-drag. "Draw on the touchpad after a tap" (INTENTIONS 102)
stays as an option, off unless switched on (it already was off by default; a test now keeps it so).

**Change:** Settings → Tools → "Draw after a tap: wait for the move, rest that ends the stroke":
two sliders, 0.1 to 3 s in steps of 0.05 s. *Wait for the move* (default 0.5 s) is how long after
a tap a move still starts a stroke; *Rest ends the stroke* (default 0.3 s) is how long the pointer
may rest before the stroke ends. Kept in settings.json as `tap_arm_ms` and `tap_pause_ms`
(out-of-range values are kept in range). `TapDraw::with_times` / `set_times`, tested.

## 135. Ctrl+Shift+Plus works on a German keyboard (Dec 12)

**Report** (owner): "also i think ctrl shift + may not be implemented actually"

**Cause:** it was there (INTENTIONS 126), but on a German keyboard Shift turns the + key into *,
which egui has no key for, so egui names the key by its place on a US keyboard ("]"). OneCoat
only listened for + and =. **Fix:** `pagefit::fit_width_chord` also takes that key (a US
Ctrl+Shift+] arrives as "}" and stays free); tested. The test display here cannot switch to a
German layout, so it is checked by the unit test only.

## 136. Escape and Ctrl+P close the command line (Dec 12)

**Request** (owner): "':' opens the command line but it doesnt close when pressing escape yet.
please implement that escape closes the command line as well as ctrl P"

**Change:** while the command line (the palette, also when opened with `:`) is open, Escape and
the palette's own shortcut (Ctrl+P unless changed) close it. They are looked at before every other
key handler, so vim's Escape, Deselect or a text field cannot take them first.
`commands::closes_palette`, tested; checked live in the debug build (`:` then Escape, `:` then
Ctrl+P, Ctrl+P then Escape: each closes it).

## 137. Scroll speed up to 10× (Dec 12)

**Request** (owner): "also look at the maximum for scroll speed (in case this is still used under
the hood after the scroll and zoom adjustment to behave more like firefox pdf viewer) currently
maximum is 4x please make it 10"

**Answer:** it is still used: the Firefox-like view (INTENTIONS 112) multiplies each wheel notch,
each key step (arrows, h j k l) and the touchpad's movement by it. **Change:** Settings → Scroll
speed now goes from 0.25× to 10× (was 4×); a larger value in settings.json is kept at 10×.

## 138. Every shortcut can be changed (Dec 12)

**Request** (owner): "please after fixing that, also make all shortcuts of onecoat variable in
the settings"

**Change:**
- The 35 keys the settings listed as fixed are now shortcuts like the others, each changeable in
  the settings window and kept in settings.json: Open a vault (Ctrl+O), Open a note file
  (Ctrl+Shift+O), Quit (Ctrl+Q), Redo also (Ctrl+Shift+Z), Ctrl+W H / L, Ctrl+B A, the command
  line (:), Space / Shift+Space, Home / End, zoom in / out / 100 % / fill the width, Delete and
  Escape on the page, Shift+J / K beside another note, every key of the folder and notes lists
  (J K H L, F2, C I W, A, Ctrl+A, Delete, Tab, Shift+Tab, V, S, M S, Shift+J / K), and while
  typing Tab, Shift+Tab, Ctrl+U and Ctrl+K.
- A shortcut can be a **sequence** of up to three presses (Ctrl+W H, C I W, M S). In the settings
  the new keys are recorded press by press; a pause of 0.9 s (or a third press) ends them, Escape
  first keeps the old one. After a Ctrl start, Ctrl still held on the next keys counts as let go
  (Ctrl+W Ctrl+H), and a stray key ends it without doing anything, as vim does.
- A key given to an action takes it from another action **only in the same mode**: J can be
  "scroll down" on the page and "next row" in a list at once.
- Stays fixed (typed commands and the keyboard's own keys, listed as such): Alt alone (the
  menu), :q and :qa, vim's counts and its editing keys, PageDown / PageUp and the arrows (as
  Space / Shift+Space and in the lists as J / K); Ctrl+= and the German keyboard's Ctrl+Shift+Plus
  keep working while zoom in / fill the width have their default keys.
- Arrow keys show by name (Ctrl+W Left): the window's font has no arrow glyphs.
- `keyseq` (Sequencer, Recorder, take), `panes::live_actions`, `Settings::live`, `Action::meets`,
  `focuskeys::flow_key_in`; tested. Checked live in the debug build: Ctrl+W H, then J in the notes
  list; "One pane to the left" recorded as Ctrl+W Left, saved in settings.json, and then Ctrl+W
  Left moves to the notes list.

## 139. `:w`, `:q!`, `:wq` (Dec 12)

Owner: "when pressing :w it should give a small green message dont worry saving is done
automatically when the smart sync is turned on. However if it is turned of :w saves the note and
:q! discards changes"

- With smart sync on, `:w` only shows a small green notice (2.5 s, does not take clicks): saving
  is automatic. With smart sync off, `:w` saves the note now.
- `:q!` closes the pane and throws away the changes not saved (smart sync off; with it on there are
  none left to throw away). `:wq` / `:x` save, then close.
- `commands::write_effect`, `Command::{Write, ForceClose, WriteClose}`; tested in tests/split.rs
  and tests/commands.rs.

## 140. `:switch` and Ctrl+W S (Dec 12)

Owner: "switching windows in split mode should be doable by :switch windows in split mode or
pressing Ctrl+w s"

- Read as: the two notes side by side **trade places** (left ↔ right). The keys stay with the note
  they were in, which is now on the other side. (Moving the keys between the notes already has
  Ctrl+W H / L.)
- `:switch` (also `:swap`, "tauschen" in the palette) and the changeable shortcut Ctrl+W S
  (`Action::PaneSwitch`, Panes mode). Without two notes open a notice says it needs them.
- `Split::exchange`; tested in tests/split.rs.

## 141. Copy, cut, paste and drag across pages and notes; restyle and scale strokes (Dec 12, planned for 0.43)

Owner: "right now its not possible to copy cut paste or drag and drow strokes from one page to
another or from one note to another. this should be possible not only for strokes but also images
and text. for the next release though :)"

Owner: "it should also be possible to select strokes and change their style and to select strokes
and scale them in onecoat"

- Strokes, pictures and text: Ctrl+C / Ctrl+X / Ctrl+V and dragging from one page to another, and
  from one note to another (also between two notes side by side).
- Selected strokes: change their style (colour, width, pen kind) and scale them.
- Not in 0.42.0; this is the next release's work.
- Done (copy, paste, drag): Ctrl+C / Ctrl+X on a lasso or click selection keep its strokes,
  shapes, pictures (with their bytes) and text boxes; Ctrl+V puts them on top of the page under
  the pointer, in this note or the other one side by side, centred there but moved so none of it
  sticks out past the page's edges (not on a canvas), and selects them with the hand ready.
  Dragging a selection onto another page moves it there, into the other note side by side too;
  Ctrl held at the drop copies (as for dragged text). A picture whose name is taken by other bytes
  in the target note gets a new name; a group gets a new group id.
- The system clipboard gets the text boxes' text (or "OneCoat: N items"), or the picture itself
  for a single picture: other programs can paste it, and a paste of exactly that pastes the items.
- Found on the way: the note side by side without the keys never saved its edits (they live in
  its parked fields), and quitting saved only the note with the keys. Both fixed.
- `clip::{Clip, move_to_page_ops}`; tested in tests/clip.rs. Checked live: lasso, copy, paste
  on page 2; drag across the page gap; drag from one note into the other; copy in one note and
  paste in the other, both files written.
- Text in the note's flow (its rich text) already copies and pastes as text across notes; carrying
  its formatting along is not done yet.

## 142. A page marker snaps back four times faster than it bends (Dec 12)

Owner: "i want you to also have look again at the animation of the page markers. Please fix and
update my intentions: the ease in and ease out need to be different durations! As the snap back
of a page marker should be much faster i assume that ease out should be at least 4times shorter
time then easein duration"

- Bending under the pointer (ease in) takes 0.18 s; snapping back when the pointer leaves (ease
  out) takes 0.045 s, a quarter. Before, both took 0.18 s (egui's `animate_bool_with_time` uses
  one duration for both ways).
- A snap back that starts halfway goes from where the marker is, at the fast speed. Both ways are
  drawn with the same smooth curve (smoothstep).
- `markers::{bend_step, BEND_IN_S, BEND_OUT_S}`; tested in tests/markers.rs.

## 143. Shift+E: the eraser only while held (Dec 12)

Owner: "also i want one shortcut shift + e that toggles the eraser but only while the shortcut is
pressed and then returns to the tool that was active before."

- Holding Shift+E switches to the stroke eraser; letting go of E (or the window losing focus)
  brings back the tool from before. Key repeat while held changes nothing; a tool picked by
  hand meanwhile stays. E alone still picks the eraser for good.
- Changeable like every shortcut (`Action::EraserHold`, Page mode; a sequence ends on its last
  key's release).
- `editor::HeldTool`; tested in tests/editor.rs. Checked live: pen, hold Shift+E, wipe a stroke
  away, let go: the pen is back.

## 144. Skills for agents: release, bugfix, feature (Dec 13)

Owner: "make a new markdown for basic skills in this project": a **release** skill that a less
experienced agent can follow without mistakes once the code is changed; a **bugfix** skill that
questions the owner about how the bug happened (which mode, what was done, what was expected,
what happened instead, their own guess), asks for screenshots or logs, and reads and writes
`common_errors.md` (what kind of error, keywords, the fix, the files, the test that keeps it
fixed); and a **feature** skill that questions the owner about the idea, checks whether it
exists or existed, chooses a default shortcut that fits the shortcut system (`shortcut_tree.md`,
with prefix families like Ctrl+W for windows, as in vim), a place in the menus, and a button that
looks like OneNote's so Winlover and Rentner users find it. The exact wording is the agent's
choice. The skills should match the real workflow and save tokens. **Whenever the owner
criticises something an agent did because of a skill, the skill is updated, and the owner is told
which file changed and what changed.**
Where: `skills/release.md`, `skills/bugfix.md`, `skills/feature.md`, `skills/README.md`,
`common_errors.md`, `shortcut_tree.md`. The live-check harness moved from a scratch folder into
`tools/livecheck/env.sh` so that new sessions have it.

## 145. Due reminders wait until the user is idle for 5 s (Dec 13)
The user asked that a due shortcut reminder (Rentner profile) appear only after 5 seconds without any input, so the workflow is never interrupted. Input means a key, a click, a held button, pointer movement, scrolling or touch. A due reminder waiting this way is not marked as shown and not counted; the window wakes itself when the 5 s are up (`usage::idle_wait`, `REMINDER_IDLE`).

## 146. "Execute the feature skill" starts a new feature conversation (Dec 13)
The owner said that "execute the feature skill" means: ask which new feature they want, list the features they mentioned but postponed, then take their idea pasted unstructured, structure it, compare it against the skill and grill them on the open questions. It does not mean continuing the current feature. Changed in `skills/feature.md` steps 1–2.

## 147. Desks: split views kept in slots 0–9 (Dec 13)
**Request** (owner): "a desks feature … the ability to store a split view in a desk so split views configurations can be loaded later again", kept in `.onecoat/split-view-slots.json` as `{"slots": {"0": {"left": …, "right": …}, …, "9": …}}`. "Ctrl+w a" ("Control" "windows" "add") then a digit stores, and loading "from slot 5 if there is any, else say a small warning in the info line".
- **Loading is `Ctrl+W <digit>`** (owner's choice): `Ctrl+W L` already moves the keys to the right note (vim), so the owner's first idea `Ctrl+W L 5` could not be used. Both shortcuts can be changed; the digit always follows the presses set in the settings. They work for every profile, with vim keys off too, so `Ctrl+W` now always waits for a second press.
- **One note open**: saving still works, the right side stays empty, and the info line adds a tip that desks are meant for split views (owner).
- **View ribbon → Desks** (owner chose the recommended mouse place): lists the ten slots with their two note names (empty ones greyed), and "Keep the view in … ▸ 0–9".
- **Per vault, synced** (owner): paths are stored relative to the vault, so the file works on every computer; absolute paths written by hand are read too.
- **No scroll place in the file**: the owner pointed out that opening a note already goes to its "Most Recent View" page (INTENTIONS 128), so desks need nothing more. That is per page, and only while "Open notes where I left off" is on.
- Decided by me: saving to a full slot overwrites it; a desk whose note is gone opens the one still there and names the missing one; loading replaces the split view shown, saving edits first as any note switch does.

## 148. Feature skill: colon command and settings toggle (Dec 13)
- The owner asked that the feature skill also asks about, and thinks about, a colon command
  (`:name`) for each new feature, when one makes sense.
- If some profiles may not find a feature useful, it gets an on/off switch in the settings with
  a default per profile.
- Kept as it was (owner): every shortcut a feature adds can be changed in the settings.
- In `skills/feature.md` this is the new step 6. The later steps moved to 7 and 8.

## 149. Supported desktops and systems; .deb targets (Dec 13)
- **Desktops (owner)**: OneCoat actively supports **KDE Plasma and GNOME**, on Wayland and X11.
  Errors on other desktops (COSMIC, Xfce, Cinnamon, tiling compositors, …) are fixed when someone
  reports them.
- **Systems (owner)**: OneCoat actively supports **Debian-based systems and NixOS**. Errors on
  other systems are fixed when someone reports them.
- **.deb packages (owner)**: built for Debian 12 and Ubuntu / Pop!_OS 24.04. Ubuntu 22.04 is not
  needed. Build in Debian 12 (glibc 2.36), so one binary runs on all of them.
- **Known on GNOME (my finding, not built yet)**: GNOME draws no title bar for Wayland windows,
  so winit shows a plain fallback bar. Fix: the Adwaita title bar (winit's `sctk-adwaita`) or our
  own in the top bar.
- **TODO, browser to the front (owner, seen on KDE)**: opening a link opens the browser window,
  but the browser cannot take the focus from OneCoat. Probably needs a Wayland activation token
  (xdg-activation) passed to the browser (`XDG_ACTIVATION_TOKEN`); also check on GNOME.

## 150. flake.lock ships with the source (Dec 13)
- **Owner**: add a `flake.lock`, and update it in releases only when necessary.
- Why: without it, the owner's `nix run .` used the newest nixpkgs of that day, so their builds
  differed from mine. Pinned, both builds have the same recipe and store path. That is needed to
  share a build (a signed cache) and to check one with `nix build --rebuild` (discussed Dec 13;
  not decided yet).
- It pins the release skill's revisions (nixpkgs c555305, crane 5b11710) as git URLs. The derivation
  equals the earlier `--override-input` build (`m3np7yv2…-onecoat-viewer-0.43.0.drv`).
- The release skill (step 3) says when to update it; step 6 no longer needs overrides.
- **Owner (Dec 13)**: no reproducibility test for now, and no shared or signed builds. The owner keeps
  building the release from the zip. How the test would work (`nix build --rebuild`, diffoscope,
  comparing `nix hash path`) was discussed and can be picked up later.

## 151. Docker dropped, .deb, Makefile and build tutorial (Dec 13)
- **Owner**: drop Docker. Running OneCoat in a container never worked well: the X display was
  not passed through. My review also found the notes mounted read-only (wrong for an editor), no
  lasting settings and no file-chooser portal. `Dockerfile` and `docker-compose.yml` are gone; the
  folder browser no longer offers `/notes`. Docker is still used, only on the build machine, to
  build the .deb in a clean Debian 12 and to test it.
- **The .deb** (`tools/deb/build.sh`, cargo-deb metadata in `Cargo.toml`): built in Debian 12 so it
  runs on Debian 12+, Ubuntu 24.04+ and Pop!_OS 24.04+. It installs the same files as the Nix
  package (binary, fonts, icons, menu entry, notices). Because the window and GL libraries are
  loaded at run time, they are listed by hand in `depends`. The maintainer field is a placeholder,
  never a person's address. `tools/deb/test.sh` installs it in Debian 12, Debian 13 and Ubuntu
  24.04 and starts it on a virtual X server.
- **Owner: release order**: 1. send the zip (the owner builds from it), 2. build the Nix debug
  build to prove it builds, 3. send screenshots that show every feature and bugfix of the release
  working, 4. build and send the .deb. The Nix release build is the owner's (release skill
  steps 4–8).
- **Owner: a Makefile** for Debian-based systems, which also covers **Arch-based systems** (`make
  deps` picks apt or pacman; on Debian Rust comes from rustup because apt's is too old for eframe,
  on Arch from pacman). `make install` goes to `~/.local` without sudo; `PREFIX=/usr/local` for all
  users. Arch is not actively supported (149): it is built on demand and fixed on demand.
- **Owner: README tutorial** "build OneCoat yourself" for NixOS, Debian-based and Arch-based.

## 152. No commit with failing tests (Dec 14)
- **Owner**: committing something with failing tests is unacceptable; the release skill must make
  it impossible. Cause: in 0.44.0 the release commit ran `cargo test --test about | grep … && git
  commit`; the pipe gave grep's exit code, so a failing test (a `→` the window font lacks, in
  CHANGES) was committed and only amended afterwards.
- Now the release commit is made only by `tools/release/commit.sh X "<attribution>"`: it checks
  the version and the CHANGES heading, runs every test and clippy, and commits only if all pass;
  otherwise it prints "NOT COMMITTED". Checked: with a failing test it refused and HEAD stayed.
- Other commits during a release run `cargo test` first and check its exit code on its own.

## 153. A short README and the md folder (Dec 14)
- **Owner**: every Markdown file except the license moves into `md/`. The old README becomes
  `md/LONG-README.md`. `PENCIL_MODEL.md` and `PLATFORMS.md` become lowercase. LICENSE and
  THIRD-PARTY-NOTICES.txt stay in the root.
- **Owner**: the new root README is really small. It has these parts:
  - "What is OneCoat?": a desktop client for xnotes Android by shardulv, with a link to it.
  - "What does OneCoat focus on?":
    - being a good desktop client, with no phone app because xnotes exists;
    - smooth syncing through your own Nextcloud; other cloud folders should work too;
    - full compatibility with a subset of the xnote format when editing; every xnote file opens;
      no vendor lock-in.
  - It also says that OneCoat:
    - is written in Rust and is free (GPLv3);
    - looks like OneNote and has three profiles; Developer is vim-like through the shortcut
      tree, which is not perfectly organized yet;
    - runs on Linux only, with the supported platforms and desktops;
    - is already usable for university notes and usually snappy, but has missing features and
      bugs, such as stroke drag and drop missing before 0.43.
- **Owner**: the README shows a small looping GIF (`md/demo.gif`) of OneCoat in use.
  - Its notes are made-up but nice-looking .xnote files, not scribbles.
  - It shows, in order:
    1. roaming the folders;
    2. importing a PDF into a new note;
    3. split view;
    4. swapping the notes;
    5. strokes on the PDF;
    6. typing in the blank note;
    7. moving strokes;
    8. a closing banner, "See you in OneCoat".
  - A screenkey-like row at the bottom shows every shortcut used.
- The GIF lives in `md/`, not `assets/`. `assets/` is in the Nix fileset, so a GIF there
  would make Nix rebuild OneCoat.

## 154. BUILD.md and GitHub Actions (Dec 14)

**Request:** The owner asked how long builds take and how big they are, after the container's
disk filled up twice. They agreed to building on GitHub Actions now that g14p/onecoat exists, and
asked for a Build.md that explains:
- how to run the tests;
- how to debug and how to build;
- how long each build takes;
- which folders and files each build creates and what can be deleted;
- how to make builds faster.

**Accepted change:**
- `md/BUILD.md` (all Markdown lives in `md/`), with the times measured on a 4-core machine at
  0.44.0:
  - tests run in 31 s (41 s single-threaded);
  - a small change rebuilds in 29 s;
  - rebuilding OneCoat with the libraries kept takes 4 min 45 s;
  - the Nix debug build takes 131 s;
  - the Nix release build takes over 10 min.
  - Test builds take 3 GB without debug info and about 20 GB with it.
  - It has a table of every build folder and what deletes it.
- `.github/workflows/ci.yml`:
  - every push to main and every pull request runs both test runs (normal, then one thread in
    `/dev/shm`) and clippy, without debug info;
  - a `v*` tag also runs the Nix debug build, builds the .deb in Debian 12, checks it in
    Debian 12, Debian 13 and Ubuntu 24.04, and publishes a GitHub Release with the .deb and the
    version's CHANGES section;
  - the tag must match `Cargo.toml`.
- Screenshots of CHANGES bullets and live checks stay local: they need someone to look at them.

## 155. Develop directly in g14p/onecoat (Dec 14)
- The owner asked to develop directly in a clone of g14p/onecoat (`/home/user/onecoat`, branch
  `main`) instead of the subfolder `onecoat-viewer/` of the local xnotes-android clone. The
  `git subtree split` step is gone; pushing is a plain fast-forward `git push origin main`, still
  only when the owner says so.
- When the xnotes app is needed as a reference, clone it again, shallow or full, into the
  scratchpad. Nothing is ever committed or pushed there.
- The skills (`release.md`, `feature.md`, `bugfix.md`, `skills/README.md`) and
  `tools/release/commit.sh` were updated for the new layout. Release zips keep their layout
  (`onecoat-viewer-X/onecoat-viewer/`).

## 156. Git flow: develop and main (Dec 14)
The owner's words: "Use a develop branch for the bleeding edge where you always can push and a
main branch that holds only releases. Basically use git flow model of Vincent Driessen."
- `develop`: the bleeding edge. Agents may always push it (fast-forward only, never force).
- `main`: only releases. Each release is a `--no-ff` merge of `release/X` and carries the tag
  `vX`, which makes CI build the .deb and the GitHub Release.
- Features and fixes go on local `feature/<name>` or `bugfix/<name>` branches from `develop`
  and are merged back with `--no-ff` (a one-commit fix may go straight onto `develop`).
- Releases: `release/X` from `develop`, then CHANGES, version bump, `tools/release/commit.sh` and
  the checks, then a merge into `main` with the tag and a merge back into `develop`.
- Hotfixes: `hotfix/X` from `main`, merged into both the same way.
- Decided by the agent (the owner only allowed `develop`): `main`, tags and other branches are
  pushed only with the owner's OK, asked at the end of each release. Feature branches stay local.
- `main` already held commits after 0.44.0 when this started (docs, CI). They stay, since
  rewriting a pushed `main` would need a force push. From 0.45.0 on, `main` moves only by
  release merges. CI now also runs on pushes to `develop`.
- The skills (`release.md` steps 0, 9, 10 and *Hotfix*; `feature.md`; `bugfix.md`), `ci.yml`
  and `md/BUILD.md` follow this.

## 157. Push develop after every merge, only to g14p/onecoat (Dec 14)
The owner's words: "you can always push whenever you locally merged a feature or bugfix branch
into develop. but only push to this one repository g14p/onecoat never to another".
- After every local merge of a feature, bugfix or release branch into `develop`, push `develop`
  to g14p/onecoat right away, without asking (fast-forward only, never force).
- Never push to any other repository (not shardulvs/xnotes-android, not a fork, not a mirror).
- `main`, tags and other branches still need the owner's OK (156).
- Written into `skills/feature.md`, `skills/bugfix.md`, `skills/release.md`, `skills/README.md`,
  `md/BUILD.md` and `md/GLOSSARY.md`.

## 158. Every release is merged into main (Dec 14)
The owner's words: "please merge every release into the main branch".
- At the end of every release (`skills/release.md` step 9), `release/X` is merged into `main`
  with `--no-ff`, tagged `vX`, and `main` is pushed to g14p/onecoat without asking, together
  with `develop`. This replaces the "only with the owner's OK" for `main` from 156.
- The tag is pushed too. The cloud container's git proxy refuses tag pushes (HTTP 403), so the
  owner then runs the tag command; once the tag is on GitHub, CI builds the .deb and the
  GitHub Release.
- All releases up to 0.44.0 are already on `main` (the 0.44.0 release was published on GitHub
  on Dec 14 with the .deb from the release, tag `v0.44.0` on a76cbcd).

## 159. A short sync tutorial (Dec 14)

- The owner asked for a short, punchy tutorial on syncing two devices, in English, in the
  owner's own words: both devices use the same Nextcloud folder; on the phone, refresh the
  xnotes vault now and then in the Nextcloud Android app (sync with its subfolders); OneCoat's
  syncer takes care that no merge conflicts come out of it.
- It lives in `md/setup-syncing.md`, with a mermaid diagram of the devices, the cloud folder,
  the sync clients and the OneCoat viewer. It describes only what is implemented (`src/sync/`).
- `md/tutorials.md` lists the tutorials; both READMEs (`README.md` and `md/LONG-README.md`)
  link it.

## 160. Loading a desk fits both notes to the width (Dec 14)

- The owner, on loading a desk: "make that when i load a desk it always loads both notes with
  the 'fit width' option that i otherwise have to manually invoke using ctrl shift +".
- `Ctrl+W <digit>` (and View → Desks) now fits each note of the desk, once it is shown, exactly
  as Ctrl+Shift+Plus would: the page in view fills its pane's width. It happens after the jump
  back to the note's "Most Recent View" (128), so it is that page that fills the width. A desk
  with one note fits that one.
- Each side waits for its own note (`fit_desk`, kept per side in `Parked`); `desks::fit_due`
  decides when, tested in `tests/desks.rs`.

## 161. Planned next: several OneCoats and xnotes, on different versions, on one vault (Dec 14, planned)

- The owner asked what it would take for two OneCoats (on two PCs) and the xnotes app, all on
  different versions, to sync on one vault, and asked to note the answer down as the next planned
  feature. What already holds: each OneCoat keeps its own history outside the synced folder;
  merging and editing work on the raw JSON item by item (items have no ids, they are matched by
  value), so fields OneCoat doesn't know should survive; conflict copies are merged by whichever
  OneCoat sees them first. xnotes needs nothing new: it stays a writer that does not merge.
- Planned, in this order:
  1. **A simulation test** (start here): a synced folder in memory with a simulated clock,
     delayed delivery and conflict copies; two OneCoat sessions and an "xnotes" writer that
     overwrites whole files; random edits on all three. Every device must end with the same
     content and nothing may be lost. No real timing. Version skew simulated with switches or with
     fixtures written by older releases.
  2. **Two mergers agree**: today the merge is lopsided (my order is the backbone; in a conflict
     theirs goes right above mine). Make the result independent of which side is "mine" (order
     and conflict placement), and never write when the merged result equals the file
     (`Outcome::Unchanged`), so two PCs merging at once cannot flip back and forth.
  3. **Format versions**: notes carry `"version": 1`. A OneCoat that meets a newer version opens
     the note read-only and says so. Check that unknown `flow.xml` elements and unknown files
     inside a note survive a round trip through OneCoat.
  4. **Sidecar files**: `.onecoat/` files such as `note-display-order.json` are written whole by
     every OneCoat; merge them like notes, or keep one file per device and combine them on reading.
  5. **Clean diffs across versions**: a newer OneCoat never rewrites items it didn't touch (the
     operations already ensure it); pin it with a test.
  6. **A written compatibility promise** in `md/sync_concept.md`: which version gaps are supported
     (e.g. the current release and the one before) and what an older version does with a newer
     file.

## 162. Stroke-text overlap handler: drawings move whole and keep their distance (Dec 14)

- **Request**: "the feature where strokes are moved when underlying text is moved has to be
  refined: it happens often that drawings of mine are meddled with when i insert or remove
  newlines." Of the options offered (group strokes into drawings that move whole; move all ink
  below the edit; keep the old rule) the owner chose the drawing groups: "okay that sounds
  sensible. also make sure that drawings that had a good distance from text keep this distance
  from text whenever they are repositioned. It is allowed for that sake to move them right or
  left a little as well if that serves the purpose. Everything related to this topic will go under
  the stroke-text-overlap-handler feature and should be able to be toggled off. The top priorities
  for the stroke-text-overlap-handler are: Never destroy drawings. Well define what makes a
  drawing in the specs. In debug mode make it possible to highlight detected drawings in a note
  for better debugging. also highlight the region within the drawing is never allowed to touch
  text and make that region shrinkable or expandable in the settings. highlight in another color
  drawings or strokes that where detected to already overlap with text. The feature in the text
  where newlines are swallowed on pressing enter should not work when it destroys drawings or
  makes those overlap that did not before."
- **Change**: the spec is `md/stroke-text-overlap.md` (what a drawing is, how it moves, the Enter
  rule, the debug view). In short:
  - ink chained by nearness (15 px) is one drawing and moves whole or not at all;
  - it follows the lines it covers, empty lines included, when they all move alike and it stays on
    its page;
  - a drawing that was clear of the text stays clear (keep-out zone = box + clearance), going a
    little up, down or sideways (up to 5 mm) if needed;
  - Enter eats a blank line (INTENTIONS 123) only if no more drawings are harmed than without
    eating;
  - Settings, Typing: "Stroke-text overlap handler" (the old "Ink follows the typed text", same
    key) and "Space kept between drawings and text" (2 mm, −2 to 10 mm);
  - Settings, Debug (debug mode only): "Show detected drawings": blue drawings with their zone,
    orange those on text already, grey fixed ones.
- **Decided** (by me):
  - handwriting beside a line and ink on empty lines now follow the lines (as whole drawings),
    unlike INTENTIONS 122;
  - text marks on different lines don't join, so highlights on consecutive lines still follow their
    own lines;
  - drawings on PDF pages or touching a picture never move;
  - a drawing that would leave the page stays;
  - when no place keeps the distance, the drawing stays where the lines took it.

## 163. Several OneCoats and xnotes, on different versions, on one vault: built (Dec 14)

- **Request**: "please can you build that afterwards as a new feature?" (the plan in 161, its six
  points, "start with 5, then 1").
- **Order**: the simulation test first (`tests/syncsim.rs`): a synced folder in memory (a cloud
  and one local folder per device, each with a sync client that up- and downloads one file at a
  time and makes a conflict copy when both sides changed), a step clock instead of time, two
  OneCoat sessions and an xnotes writer that keeps the note in memory and writes it whole (so it
  can overwrite newer content), random edits from a seed. It checks that every device ends with
  the same note, no conflict copy is left and nothing added and not deleted is lost. Then the
  merge is made symmetric, then the other points.
- **Built** (feature/multi-version-sync), all six points:
  1. **Symmetric merge** (`merge3` orders the two sides by a canonical key, `merge3_sided` does
     the work, `Say` words the notices for the caller): two devices merging the same versions
     write the same bytes. A merge that ends with the file as it is writes nothing.
  2. **Format versions** (`FORMAT_VERSION`): a newer note opens read-only, unknown fields and
     files survive, a flow with unknown elements is locked (ink still editable), an upgrade
     elsewhere moves unsaved edits to a copy (`tests/compat.rs`).
  3. **Sidecars**: lineage per device; the display order is saved over what another device
     wrote (165); desks and `colors.json` are read, changed and written at once.
  4. **Clean diff** (`tests/cleandiff.rs`, 164).
  5. **Simulation** (`tests/syncsim.rs`, 150 seeds). It counts xnotes writing its stale copy
     whole over a newer file as xnotes' own erase: that is xnotes' behaviour, not a loss the
     merge can prevent.
  6. **Promise** written down in `md/sync_concept.md` §11; the lineage in §5.4.
- **Lineage** (`src/sync/lineage.rs`, `.onecoat/lineage/<device>`): each OneCoat notes, for
  each version it saves, what it grew from, in its own file. The device name is 16 random hex
  digits kept in the settings (host names repeat).
- **A conflict copy deletes nothing** (`Base::seen_by`): it may come from a version older than
  the ancestor found, so what it lacks it may never have had. "Better an erased stroke back than
  a drawn one lost." A version that turned up as a conflict copy (and the run of versions this
  device wrote before it) is no ancestor: it never was the file the others had.

## 164. A clean diff: notes keep the phone's key order (Dec 14)

- **Why**: point 4 of 163. A note written by OneCoat should differ from the phone's only where
  something changed, so the history of a vault in git (or a sync client's delta transfer) shows
  the change and nothing else.
- **Built**: serde_json's `preserve_order`. The manifest keeps the key order it was read in,
  through edits and merges: a merged note takes mine's field order, then new fields; items and
  pages keep their fields' order; a canvas keeps `items` where it was. Removing a key uses
  `shift_remove` (`remove` would move the last key into its place). A note opened and saved
  without a change is not written; the other files of the zip keep their bytes.
- **Asset renames are named after the content** (`Doc::content_asset_name`): when both sides
  used one asset name for two different pictures, the renamed one is called
  `assets/image-<hash>.<ext>`, so both devices pick the same name (a random name made the
  symmetric merge differ, found by the both-ways test in `tests/merge.rs`).

## 165. Sidecar files shared by several devices (Dec 14)

- **Why**: point 3 of 163. Files under `.onecoat/` travel with the vault, so two devices write
  them. Written whole from what was loaded at the start, one device's save dropped the other's
  changes, and both saving made a sync conflict copy.
- **Built**: `DisplayOrder::save_over(base, root)` reads the file again and merges per folder
  (notes' order, folder order, sort): a folder changed here since `base` goes as here, one left
  alone takes the file's. The app keeps `display_base`, the order as last loaded or saved.
  The desks file and xnotes' `.xnote/colors.json` were already read, changed in one place and
  written at once; the lineage is one file per device and never shared.
- **Not done**: a sync client's conflict copy of a sidecar is not merged in (it holds only
  orders and slots; the next save brings the newer one back).

## 166. gg shows the page markers whole (Dec 14)

- **Why**: owner's screenshot: in paging mode gg went to page 1 but cut off the marker row (+ and
  the Most Recent View eye) standing on its top edge. gg should scroll that much further up.
- **Built**: `pagefit::first_with_room(layout, viewport, top)` fits the first page whole into
  the window less `top` screen points and centres it below them. `page_edge` uses it with
  `markers::FREE` when the markers are shown (Settings → bookmarks on, not a canvas); otherwise
  gg fits as before. G and counts (5G) are unchanged.

## 167. The owner is called "his majesty" (Dec 14)

- **Why**: the owner read "they" for himself in the README and wants to be called **his majesty**
  instead. In READMEs, skills and other text about the owner, write "his majesty" where a
  pronoun for him would go (README line 31, the release skill's step 10 changed).

## 168. The owner publishes each release (Dec 14)

- **Why**: the cloud container's git proxy refuses tag pushes, so the agent cannot publish a
  GitHub Release. The release skill (step 10) now ends by giving his majesty the commands to clone
  the repo, tag `main`, push the tag (CI then publishes the release with the .deb) and check it
  with `gh`; `gh release create` is the fallback. The .deb build also needs `CA_BUNDLE` here.

## 169. The owner publishes from his own clone (Dec 14)

- **Why**: his majesty already has a clone of g14p/onecoat. The release skill's step 10 no longer
  tells him to clone it; it says to pull the newest state in his clone (`git fetch` brings the
  release commit the tag needs), then tag and push.

## 170. The pencil in use draws a real pencil line in the toolbar (Dec 14)

- **Why**: his majesty wants the short stroke under the lowered pencil (INTENTIONS 114) to look
  like a real pencil stroke, not a smooth grey wiggle.
- **How**: `penicon.rs` draws the squiggle with the pencil renderer itself (pencil.rs: graphite on
  the paper's tooth), in the lead's grade, at the screen's pixel density; the app keeps the picture
  until the lead or the scale changes. The lead is drawn broad (about 3 points) and the paper coarse
  enough that the grain still shows at icon size. Pen and highlighter keep their smooth strokes.

## 171. "Go into the onecoat git folder" instead of `cd onecoat` (Dec 14)

- **Why**: his majesty's clone may have another name or place. The release skill's step 10 no
  longer starts the commands with `cd onecoat`; it says "go into the onecoat git folder and there
  run the command:" and then gives them.

## 172. Agent rules in AGENTS.md; the owner's edits are a prompt (Dec 14)

- **Why**: the commit and push rules lived only in the skills and in an agent's memory of the
  conversation, so a commit made outside a skill read none of them. His majesty may also switch to
  another agent (Mistral, for example) one day.
- **How**: `AGENTS.md` at the repo root holds the rules every agent follows (git flow, tests before
  commits, pushing). `CLAUDE.md` only imports it (`@AGENTS.md`). The skills point to it.
- **The owner's edits**: when his majesty changed something on GitHub while an agent worked and the
  push is refused, the agent reads his changes as a prompt, not a must-have: it keeps them exactly
  if they make sense and may polish them if they are unpolished. It never just deletes them or
  force-pushes over them unless he says so; it merges `origin/develop`, resolves conflicts, adapts
  where needed, and tells him what it kept and what it changed.

## 173. A mark on text belongs to its line, even inside a sketch round it (Dec 14)

- **Seen**: his majesty typed text in the middle of a page, struck it through, circled a word and
  drew a big scribble round it. Enter before the text, then Backspace, moved the text away from
  its strikethrough and circle: the ink stayed, the text moved.
- **Why**: the strikethrough and the circle were "near" the scribble (boxes, not outlines), so all
  three were one drawing. Enter moved the lines inside it differently, so the drawing stayed whole
  (162) and the marks were left behind.
- **Decision**: ink drawn on text on purpose follows the text. A text mark (spec rule 4) joins only
  text marks on the same line, never other ink. This narrows 162's "a drawing is never torn
  apart": a sketch round text may now part from the marks drawn on the words inside it.
- **Open**: when Backspace brings text back into a sketch it left, keep-distance ("a clear drawing stays
  clear", 162) pushes the sketch up ahead of the text; after N Enters and N
  Backspaces it ends N lines higher. Asked his majesty whether text may re-enter a drawing it left.

## 174. Text parents ink; text may come back into a drawing (Dec 14)

- **Asked**: his majesty: text lines parent the ink drawn on them; text may leave a drawing it was
  in and come back; nothing is stored in the .xnote. This answers 173's open question.
- **Decision** (spec: `md/text-parents-ink.md`):
  - A text mark follows the first of its anchor characters that the edit kept, in x and y, so a
    strike goes along when its word wraps. Deleting all its characters (a pure deletion) removes
    the mark in the same undo step; typing over them keeps it.
  - Ink that had text on or in it during the session is a home: text may pass through it without
    pushing it. A pushed drawing springs back as far as the text allows.
  - Homes and pushes are kept in memory per note, forgotten when the ink is changed by other
    means, and never saved.
  - Outlines (polygons) were not built; the anchors made them unnecessary for the reported case.
  - Debug toggle "Show what ink belongs to" shows the links and the homes.

## 175. A release ends with only the pull and tag commands (Dec 14)
- His majesty: "then i think you do not further have to list me those commands." After he asked
  what `gh run watch` and `gh release view` do and learned they only watch CI and show the result.
- So a release ends with two commands for him: pull, then tag and push the tag. Then the agent
  tells him to look at the release on the GitHub Releases page (his majesty: "the releasing agent
  should just tell the user to look into the github releases page instead to view the release").
  An agent checks a run over REST only when he asks. The manual `gh release create` stays, for when CI failed to publish.
- Also: README edits of his that mention a doc get a link to it (AGENTS.md, "When the owner
  changed something too", step 4).

## 176. Saving runs in the background (Dec 15)
- His majesty, after smart sync off made the drawing lag go away: "it is the autosave we need to
  optimize for this. putting it to background sounds good".
- The UI thread only takes a snapshot of the note (shared, no copy); a save thread writes the JSON,
  zips it and writes a hidden staged file next to the note. Back on the UI thread the staged file
  is renamed over the note.
- A file changed on disk meanwhile is never overwritten: the staged file is thrown away and the
  next save merges first. Edits made while saving stay unsaved and are saved next.
- Exit, leaving a note, switching vaults and Ctrl+S wait for a running save to finish.
- An edit during the first part of a save (before the JSON is made) copies the note's manifest
  once; later edits don't.

## 177. Hover help only in debug mode (Dec 16)
- His majesty, with two screenshots (the long tooltip on a note in the notes list: "Doppelklick:
  umbenennen. Strg+Klick oder Umschalt+Klick wählt mehrere. Ziehen zum Sortieren; Tab macht eine
  Unterseite."; and the one on the pencil button: "Pencil: grey graphite on the paper's grain
  (Shift+P)"): "when i hover notes or buttons i see incredible amounts of help text. can you make
  that text only show when debug is checked in settings?"
- Decided: every hover text (buttons, notes, folders, settings, the rail) opens only in debug mode
  (Settings → Debug). Off, no tooltip opens anywhere; the F1 help still answers every question.
- Done in one place: the tooltip delay (`Settings::tooltip_delay`) is egui's 0.5 s in debug mode
  and practically endless otherwise, so new hover texts follow the rule without extra code.

## 178. A tribe of OneCoats on one shared folder; who wrote a note (Dec 16)
- His majesty: "I want to extend the idea to syncing between up to 10 (theoretically unlimited)
  onecoats that all can edit in the same vault inside a shared nextcloud folder and no changes are
  lost. maybe you can mock waht nextcloud would do to the shared folder in the tests and see how
  resilient the tribe of onecoats is against that."
- His majesty: each OneCoat gets a unique id and, made from it, an alliterative animal name
  ("Wandering Wombat"), unique enough but not guaranteed. Left of "Saved" in the top bar, a light
  blue circle with the name's initial; hovering says "Wandering Wombat edited this 5 minutes
  ago". Right-click → "Set alias" gives it a local name ("Tom": the circle shows T); the id stays
  what is used inside, so nothing collides. His screenshot showed a small light-blue filled
  circle (about #C9DCFB) with a white "W".
- **Tribe.** The 2-device sync (161, 163, 165) already kept one lineage file per device and
  merged symmetrically, so it holds for any number of devices; it was only tested with two. The
  simulation (`tests/syncsim.rs`) now plays tribes of 2, 4, 5 and 10 OneCoats plus xnotes on a
  mocked Nextcloud folder: conflict copies named by time only (two in one second give a copy of
  a copy), hidden temp files and `.db` files of the client, devices going offline for a while,
  downloads written in place and cut off half way. Every device ends with the same note, no copy
  is left, nothing drawn is lost. No sync bug turned up; the one failure found was in the test.
- **Who wrote it.** The id is the existing device name (16 random hex digits, INTENTIONS 165).
  Each lineage line gets the time it was written: ` @<ms since 1970>` after the hashes. Older
  OneCoats skip words they don't know, so nothing breaks. The writer of the shown version is the
  device whose lineage line for its hash is the latest. A new note (no parent) gets a line too.
- Decided: the circle shows only when a lineage line names the writer. A version xnotes wrote
  has none, so no circle: better none than a wrong name. The own OneCoat shows as "You (Name)".
- Decided: aliases live only in this computer's settings.json (`aliases`, by device id), never
  in the vault; blank ones are dropped. The circle re-reads the lineage every 5 s.
- Names: about 800 alliterative adjective + animal pairs (`src/tribe.rs`), picked by a hash of
  the id. Ten devices mostly get ten names; two may share one, the id still tells them apart.

## 179. Release commands: plain `git pull`, one tag per `git push origin vX` (Dec 16)
- His majesty: "why do i need git fetch origin when git pull is run afterwards", then "then
  adjust this". `git pull` fetches first, so the release report gives only `git pull --ff-only`.
- His majesty asked whether `git tag` plus `git push --tags` would do. `git push --tags` pushes every
  local tag, and each `v…` tag starts CI and a GitHub Release. His majesty: "i approve what you said
  before that git push origin vX is used because you said it only triggers the newest build which
  makes senese". So the tag command stays `git tag -a vX <hash> -m "OneCoat X" && git push origin vX`.
- See `skills/release.md`, the end of the release.

## 180. It is called a team or shared notes, not a tribe (Dec 16)
- His majesty: "release the tribes feature however in the glossary i want it to be known that is
  is called teams or shared notes not tribes".
- In the glossary, in CHANGES and in anything a user reads, the OneCoats sharing one vault are a
  **team**, and what they edit together are **shared notes**. Decided: the code keeps its names
  (`src/tribe.rs`, `tests/syncsim.rs`, "tribe" in comments and in sections 178 and the sync
  concept), as a rename would touch many files for no user-visible gain; the glossary says so.

## 181. Only the newest release gets a tag (Dec 16)
- His majesty: "no older tags we focus always on the newest release it is not a problem if an old
  release is missing (->intentions, releaseskill)".
- The release report names only the newest release. An older release without a tag or GitHub
  Release stays that way; no agent lists commands to tag it later. Recorded in
  `skills/release.md`, step 10.

## 182. CI tags and publishes the release itself (Dec 16)
- His majesty asked whether the container's git proxy, which refuses tag pushes, could be changed.
  It can't from our side, so the agent offered a GitHub Actions job that makes the tag; his
  majesty: "do it".
- `.github/workflows/ci.yml`: a push to `main` whose `Cargo.toml` version has no tag `vX` on
  GitHub is a release. After the tests, the Nix debug build and the .deb check pass,
  `softprops/action-gh-release` creates the tag `vX` at that commit together with the GitHub
  Release. His majesty runs no commands any more; the report only links the Releases page.
- Decided: a version that already has a tag is never released again (a later hotfix bumps the
  version anyway). A pushed tag still works as a fallback. Runs on `main` and on tags are never
  cancelled by a newer push, so a release run is not lost. A tag made with the workflow's own
  token starts no second run (GitHub's rule), so there is no double build. The first release that
  tags itself is the first one whose `main` contains this workflow (after 0.48.0); 0.48.0 is
  tagged by hand once.


## 183. Show the Nextcloud account that last changed a note, not the device (Dec 16)
- His majesty asked whether OneCoat can also tell which **xnotes** app made an edit (xnotes writes
  no lineage line, so today the writer avatar just disappears), and whether giving each xnotes app
  its own subfolder of the vault would do it without storing the vault twice. The agent found that
  Nextcloud keeps an author for every file version (WebDAV property `nc:version-author`, the
  account that uploaded it, shown in the web UI's Versions tab).
- His majesty: "it is less useful to tell apart the phone tablet and pc of the same user. Much more
  interesting is to see the nextcloud account of the user that last changed a file regardless on
  which device. nevertheless when i myself change sth on my tablet and sync it should of course
  show me in onecoat that my xnotes app has made this change".
- So the **person (Nextcloud account)** is what the last-editor display is about; which of a
  person's devices did it does not matter. One exception: when the last change is **his majesty's
  own** and came from his **xnotes app** (phone or tablet), OneCoat says so ("you, in xnotes"),
  so it is never mistaken for an edit made in this OneCoat.
- Consequence: a subfolder per xnotes app is not needed (and would store the vault twice on the
  server); one shared folder, with one Nextcloud account per person, is enough.
- Not built yet. Open: OneCoat would have to sign in to Nextcloud (server address and app
  password) to read `nc:version-author`; his majesty has not decided on that yet. Until then the
  per-device writer avatar (INTENTIONS 178) stays as it is.
- Dropped for now (Dec 17): see INTENTIONS 184 and md/DROPPED.md.

## 184. Anonymous animal names for OneCoats, an anonymous "X" for xnotes (Dec 17)
- His majesty: "We only give anonymous animal names to different onecoat instances for now and all
  xnotes instances appear as anonymous xnotes with the letter X".
- So the writer avatar names **devices**, not people: each OneCoat keeps its animal name
  (INTENTIONS 178; aliases stay possible). A version no OneCoat wrote (it has no lineage line)
  comes from an xnotes app; it gets an avatar too, with the letter **X**, hover "xnotes edited
  this". All xnotes apps (phone, tablet, his majesty's or anyone's) look the same; there is no
  way to tell them apart without the server.
- Dropped for now: showing the Nextcloud account (INTENTIONS 183) through a WebDAV helper with
  Landlock. His majesty: "to complicated for now and needs an app password". The whole worked-out
  design is kept in md/DROPPED.md.
- Built (0.49.0): `Session::writer` says OneCoat or xnotes, `tribe::Writer` gives the X and the
  hover text. The X has no menu (no alias: all xnotes are one). Only on a vault (with lineage).
- Decided: a note OneCoat makes without a save (+ Add note, an imported PDF) is noted down in the
  lineage right away (`Lineage::claim`), or it would show the X until its first edit. A note from
  before the lineage existed (OneCoat older than 0.47) shows the X until OneCoat saves it: it
  cannot be told from an xnotes edit.

## 185. Releases are immutable (Dec 18)
His majesty turned on GitHub's release immutability for g14p/onecoat ("i turned on release
immutability fyi so if it is important to know write it into the release skill"). A published
release keeps its tag `vX` and its .deb forever: nothing can be moved, replaced or deleted.
- Decided: a release that went wrong is fixed by the next patch version (a hotfix), never by
  redoing the same version. The CI release step (INTENTIONS 182) uploads the .deb to a draft and
  publishes afterwards, which immutability allows; it needs no change. Details are in
  `skills/release.md`, *Known traps*.
