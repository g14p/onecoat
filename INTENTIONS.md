# OneCoat — the owner's intentions

Every design wish the owner has stated for OneCoat, gathered in one place so the app could be
rebuilt from this file alone. It lists what was asked and why, whether or not it is built yet.
Each entry ends with its status and, where useful, the date it was asked (2026).

Words are used as in [GLOSSARY.md](GLOSSARY.md). In particular, a **folder** is what OneNote calls
a section, a **note** is what OneNote calls a page, and a **page** is a page *inside* a note.

Status marks: ✅ built · 🟡 partly built · ⏳ not built yet · 💤 set aside for later.

---

## 1. What OneCoat is

1. **The name is OneCoat.** (Nov 16) ✅
2. **It serves xnotes files**, written by the xnotes Android app
   ([shardulvs/xnotes-android](https://github.com/shardulvs/xnotes-android)), on a Linux desktop,
   and organises them well. The xnotes file format has to be understood exactly and documented in
   the repository (`docs/xnote-format/`), so that it is never forgotten. (Nov 16) ✅
3. **The look of OneNote for Windows 10.** The UI follows that app: a rail, a list of folders, a
   list of notes, then the note itself. The screenshot the owner sent of real OneNote is the
   reference (the "+ Notiz hinzufügen" / "+ Ordner hinzufügen" buttons, the book icon, the
   magnifier). (Nov 16, Dec 4) 🟡
4. **Linux first, NixOS above all.** It runs with `nix run`, from a `nix-shell` after unzipping a
   download, and with Docker Compose. It must not need a browser. (Nov 27, Dec 3) ✅
5. **Written in Rust.** (Nov 17, Dec 3) ✅
6. **Only xnotes files are the goal** — not the files of any other app (e.g. Saber). (Dec 4) ✅
7. **The UI is only a light layer** that takes the user's input and writes it into the xnotes
   folder; the files are the truth. (Nov 16) ✅

### 1.1 The long-term vision (stated Nov 16–17, set aside on Dec 3)

These were the first plans. On Dec 3 the owner asked to strip OneCoat down to a viewer, keeping
the earlier work in git, and then to grow editing back. They remain the direction.

- 💤 Very good copy and paste of pictures, text and URLs, into and out of the app.
- 💤 Videos shown with a pre-rendered thumbnail.
- 💤 Every kind of note that can sit in a Nextcloud folder viewable and editable — through a
  separate converter the owner develops in another chat. Until then, assume everything is xnotes.
- 💤 Compatible with all open-source note formats and Samsung Notes (through a converter, fast).
- 💤 Very good support for styluses and graphics tablets, with a **dedicated test suite for
  debugging that hardware**.
- 🟡 **All logs in one folder that is easy to find**, so testers can share it. (The input log
  exists — Settings → Debug.)
- 💤 The UI replaceable by a **custom CSS script** (a themable UI).
- 💤 Syncing through a shared Nextcloud folder, a non-cloud git repository, and an always-running
  script (the "syncbot"; see §8).
- 💤 A **Rust core with a CLI**, so the owner and others can test it: functions like
  `add_stroke(..)`, working "like `sed`, only the file holds strokes and pictures instead of
  characters". The core takes commands from the UI and applies them to the note.
- A demo test setup was imagined as Notebook1, Notebook2 → Section1–3.

## 2. How the work is done

1. **Tests first.** Write the tests before the code; use tests wherever they help — "do more tests
   while I test it". (Nov 17, Dec 3, Dec 4) ✅ (standing)
2. **Never `git push`** unless the owner says so explicitly. Commit locally only. (Dec 4) ✅ (standing)
3. **After every answer, say how much disk space is left in the container.** (Dec 4) ✅ (standing)
4. **Keep this file** (INTENTIONS.md) updated with everything the owner says about design, built
   or not. (Dec 4) ✅ (standing)
5. **Keep a glossary** (GLOSSARY.md), updated whenever a prompt makes it necessary, so there are no
   misunderstandings; when the owner says "page" but seems to mean a whole note, point it out.
   (Dec 4) ✅ (standing)
6. **Hand over builds as a download** (a zip) for testing on NixOS. (Nov 17) ✅
7. **Don't add menus for things that don't exist yet.** (Dec 4) ✅
8. **Keep the sync logic separate and replaceable** (a module of its own), because the owner will
   later bring a modular zip to take ideas from. (Dec 4) ✅
9. When something looks wrong in the app, check it with screenshots at different moments rather
   than guessing. (Dec 3) ✅
10. The user-facing README explains the app, including how OneNote words map to OneCoat words.
    (Dec 4) ✅

## 3. Opening and watching folders

1. **File → Open folder (view mode)** picks a folder of xnotes files on the computer. (Dec 3) ✅
2. **Refresh automatically** when something new arrives — the folder is usually a cloud folder
   (Nextcloud) that other devices write into. (Dec 3) ✅
3. Where the desktop has no working file dialog (the owner's NixOS/KDE portal has no file chooser),
   a built-in file browser opens instead. (Dec 4, follows from "Import PDF opens no dialog") ✅

## 4. Showing notes

1. **Anti-aliasing**, so thin ink does not look dotted. (Dec 3) ✅
2. **Notes that contain a PDF show the PDF**, not only the strokes on it. (Dec 3) ✅
3. **The highlighter never overlaps itself**: one stroke that crosses itself keeps one even colour;
   only two *different* strokes add up where they cross. (Dec 3) ✅
4. **The note list (the "pages tab") is one inch wider** than it was. (Dec 3) ✅
5. **The date under a note's name** is its **creation date**, with date, hours and minutes only (no
   seconds or milliseconds), in the **system's time zone**. (Dec 4) ✅
6. **That date is written out** in German, e.g. *Dienstag, 8. November 2022*, or English,
   e.g. *Tuesday, 8th November 2022*; the **language is a setting**. (Dec 4) ✅
7. **The version number is shown in Settings.** (Dec 4) ✅

## 5. Moving around: scrolling and zooming

1. **Touchpad pinch zooms.** (Dec 3) ✅
2. **Scrolling is fast and smooth**, not slow or jagged. (Dec 3) ✅
3. **Zooming is smooth**, even when the touchpad's input is not: a **low-pass filter** on touchpad
   zoom and scroll, with **lots of tests** that guarantee smoothness. (Dec 4) ✅
4. The filter is **adjustable in debug mode**; **debug mode is switched on in Settings**. (Dec 4) ✅
5. The **scroll speed** is adjustable in Settings. (Dec 4) ✅
6. **hjkl scroll the note** (vim-style). (Dec 4) ✅
7. **F11** toggles full screen. (Dec 4, asked whether it works) ✅
8. **Zooming must not stutter or drift** — the owner sent videos and input logs (0.8.0, 0.9.0,
   0.9.1). Text must not hold up a zoom; the point under the fingers stays under the fingers; a
   pinch stops any coasting scroll. (Dec 4) ✅ in 0.10.0, awaiting the owner's test.

## 6. Editing (the editor branch, from Dec 4)

On Dec 4 the viewer became an editor on a new branch, with these features:

1. **Rename notes** (the owner said "pages", meaning notes) **and folders.** (Dec 4) ✅
2. **Lasso selection that behaves like xnotes.** (Dec 4) ✅
3. **Insert pictures and resize them**; **Ctrl+V pastes them** from the clipboard. (Dec 4) ✅
4. **Insert text.** (Dec 4) ✅
5. Take inspiration from the other branches of the repository. (Dec 4) ✅
6. **Insert an empty page** (Shift+I) and **delete a page** (Shift+D, with a button). (Dec 4) ✅
7. **Right-click a folder or a note** for a menu with **Delete**, **Rename**, and — for folders —
   **a colour**. (Dec 4) ✅ (delete goes to the desktop trash; colours are stored where xnotes keeps
   them, so the phone shows them too)

### 6.1 Shortcuts

Defaults (Dec 4), **all changeable in Settings** ✅:

| Action | Key |
|---|---|
| Hand | V |
| Lasso | S |
| Insert picture | I |
| Insert empty page | Shift+I |
| Delete page | Shift+D |
| Scroll | h j k l |
| Settings | Ctrl+, |

## 7. Adding notes and folders, finding notes (OneNote-style, Dec 4)

1. **"+ Notiz hinzufügen" / "+ Add note"** button. It **makes a new canvas by default** (an endless
   `.xcanvas`, not a note with pages). **Right-click** it to **create a note** (with pages) or
   **import a PDF**. (Dec 4; the owner reported twice that it still made a paged note and that
   Import PDF opened no dialog — fixed in 0.10.0) ✅
2. **"+ Ordner hinzufügen" / "+ Add folder"** button. (Dec 4) ✅
3. **A book icon** at the top left toggles the left sidebar. (Dec 4) ✅
4. **A magnifier (Lupe)** searches the opened folder for notes whose **name, content, or the text of
   a contained PDF** contains the typed string. It has to be **fast and efficient** — inspired by
   Joplin, ripgrep, pdfgrep. (Dec 4) ✅

## 8. Saving and syncing

1. Edits are saved into the xnotes files themselves. (Dec 4) ✅
2. **First sync logic**: when something comes in from outside while editing, **try to rebase** on
   it; when that cannot work, **let the user resolve the conflict in the app**. (Dec 4) ✅
3. **A sophisticated sync logic**, from a concept the owner built in another chat
   (`onecoat-syncbot.zip`): think critically about it and its edge cases, write the plan as
   `sync_concept.md`, then implement that plan. (Dec 4) ✅ (see `sync_concept.md`)
4. **It can be switched off**, falling back to **normal editing with manual saving** that overwrites
   what is on disk. The switch is in Settings and on **right-click of the "Live · updated <date>"
   label**. (Dec 4) ✅
5. The owner wanted to understand how git and syncing work together (explained Dec 4).

## 9. Packaging

1. A Nix flake; **use crane** for the Rust build (asked whether it is popular, then chose it).
   (Dec 4) ✅
2. Docker Compose. (Dec 3) ✅
3. An app icon. ✅

## 10. Speed (Dec 4)

The owner notices that a note can take a while to open after being clicked, especially PDFs with
many pages, on a powerful laptop. Wanted, and an explanation of why it is slow:

1. **Cache notes already opened**: opening A, then B, then A again shows A very fast. ✅ (0.11.0:
   the last 8 notes are kept as they were)
2. **Preload the first 4 pages of every note in the current folder** while in that folder. ✅
3. **Preload the first page of every note in every subfolder** when a folder is opened with
   File → Open. ✅ (rendered PDF pages kept within 1 GB; preloads only take free room, and never
   delay the pages on screen)
4. A powerful laptop should be used: rendering runs on several threads. ✅

Why it was slow (answered Dec 4): PDF pages are drawn in software at screen size, 40–110 ms per
simple page and more for scans, on a single thread, and nothing was kept when switching notes.

## 11. The OneNote mapping (for the README, Dec 4)

Compared with OneNote, OneCoat has **folders where OneNote has sections**, and **notes where
OneNote has pages**. The user-facing README says so. ✅
