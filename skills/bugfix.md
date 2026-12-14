---
name: bugfix
description: Fix a bug in OneCoat (onecoat-viewer, the Rust/egui .xnote editor). Use when the owner reports something broken, odd or different from what they expected. Pins the bug down with the owner first, then fixes it test-first and records it in md/common_errors.md.
---

# Fix a OneCoat bug

Work in this order and skip nothing:
**pin down → look up → reproduce in a test → fix → check live → record → commit.**
Most of the time lost on past bugs went to fixing the wrong thing. So spend your questions at
the start, not at the end.

## 0. Hard rules (the owner's)
- Branches follow git flow (Vincent Driessen; INTENTIONS 156) in `/home/user/onecoat`
  (g14p/onecoat): `develop` is the bleeding edge, `main` holds only releases. Work on a local
  `bugfix/<short-name>` branch made from `develop` (a one-commit fix may go straight onto
  `develop`). Never commit on `main` directly.
- Push only to g14p/onecoat (`origin` of `/home/user/onecoat`), never to any other repository.
  Whenever you have merged a feature or bugfix branch into `develop` locally (after the full
  check passed), push `develop` without asking: `git push origin develop`, fast-forward only,
  never force. `main` is pushed only at the end of a release (`skills/release.md`); never push a tag or any
  other branch without the owner's OK in this conversation.
- If the push is refused because `origin` moved (the owner edited on GitHub), follow
  "When the owner changed something too" in `AGENTS.md`: merge his changes, never drop them.
- Test first: write a failing test, then make it pass. **Tests never depend on timing.** No
  sleeps, no real clocks, nothing that varies with file mtimes or core count. Pass times and
  durations in as plain values.
- Only `.xnote` files matter (not Saber files). Do not extend the xnote format. A "page" is a
  page of an .xnote.
- `rm` only literal paths or `"${VAR:?}"`.
- If the owner gives a design decision while you fix, record it in `md/INTENTIONS.md` as a new
  numbered section with the date. If you reference a screenshot there, say in a sentence what it
  showed. Add new terms to `md/GLOSSARY.md`.
- OS-specific code goes only in `src/platform.rs` and is listed in `md/platforms.md`. Linux only.
- The note "C2 Math" is the owner's private data. Delete any copy of it from test vaults when
  you're done.
- End every answer with the free disk space: `df -h /home | tail -1`.

## 1. Pin the bug down (ask, but only what you don't already know)
Read the report first. Then ask **one** AskUserQuestion round, with up to 4 questions,
multiple-choice where possible, covering only the gaps. Don't ask about edge cases; decide
those yourself and say what you decided.

| Need | Question / options |
|---|---|
| Mode (decides which key code runs) | Navigation: folder list / notes list / page · Typing: note text (flow) / text box / a field (rename, search) / vim normal · Overlay: a menu, dialog, palette, colour menu, or a shortcut being set |
| Tool | Pen, pencil, highlighter, eraser (E, or held Shift+E), lasso, hand, text |
| Steps | "What did you do, click by click or key by key?" |
| Expected vs. actual | "What did you expect?" / "What happened instead?" (both, in their words) |
| Owner's guess | "Do you have an idea why?" (often right about *what* triggers it) |
| Setup that changes code paths | split view (two notes) or one note · note kind: landscape / upright / canvas (.xcanvas) / PDF-backed · profile: Winlover / Rentner / Developer / none · input: mouse / touchpad / pen / touch · Wayland or X11 |
| Version | the About tab in the settings (Ctrl+,) |
| Always / sometimes | always, after a certain action, or random? |

Ask for evidence if it would settle the question faster than more words would:
- a **screenshot**, with the spot marked;
- the **input log**: Settings → Debug → Input log, then copy it. It records every
  wheel/touchpad/pinch/pointer event with times, and is the first thing to ask for scroll, zoom,
  touchpad or pen bugs;
- terminal output when OneCoat was started from a terminal (panics print there);
- the settings file `~/.config/onecoat/settings.json`, for key or profile bugs;
- the note itself, only if the owner is happy to share it. Never keep a copy of "C2 Math".

## 2. Look it up before you read code
1. `grep -n -i "<keyword>" md/common_errors.md`. Use words from the error text, the feature, or the key.
2. `grep -n -i "<feature>" md/INTENTIONS.md`. The "bug" may be an earlier deliberate decision. If
   so, say which section, and ask the owner whether the decision changes.
3. `md/GLOSSARY.md` for the owner's words (folder, note, page, pane, Parked, page marker, …).

## 3. Where things live (saves a lot of grepping)
| Area | Files |
|---|---|
| App state, frame loop, top bar/ribbon (`fn top_bar`, `enum Ribbon`), most UI wiring | `src/app.rs` (~8000 lines, so grep, don't read it whole) |
| Settings window, split UI, customize/profiles/reminders, help UI | `src/app/*.rs` |
| Keyboard modes and who gets a key | `src/modes.rs` (`Mode`, `Scope`, `reaches`) |
| Shortcuts: actions, defaults, labels, scopes | `src/settings.rs` (`Action`, `default_binding`, `scope`, `dispatched`) |
| Key sequences (Ctrl+W H, C I W) | `src/keyseq.rs` |
| Vim keys, paging, lists, panes | `src/vimkeys.rs`, `src/panes.rs`, `src/split.rs`, `src/splitmarks.rs` |
| Editing model, undo (every Op has an exact inverse) | `src/ops.rs`, `src/editor.rs`, `src/select.rs` |
| Copy, paste, drag across pages and notes | `src/clip.rs` |
| Strokes, pencil, rendering | `src/ink.rs`, `src/inkwork.rs`, `src/pencil.rs`, `src/gpupencil.rs`, `src/draw.rs` |
| Note text (flow) | `src/flow*.rs` (rules in `flowrules.rs`) |
| xnote read/write | `src/note.rs`, `src/doc.rs` |
| Folders, notes list, library | `src/library.rs`, `src/browse.rs`, `src/files.rs`, `src/noteorder.rs` |
| Saving | `save_at` / `SAVE_DELAY` (800 ms) in `src/app.rs`. In split view the other note is `Parked` and saves on its own |
| Settings list, help catalogue | `src/settingslist.rs`, `src/howto.rs`, `src/help.rs` |
| Usage metrics, reminders, profiles | `src/metrics.rs`, `src/usage.rs`, `src/profile.rs` |
| OS-specific code | `src/platform.rs` only |

Tests live in `tests/<module>.rs`, one file per module, and use only the public API from
`src/lib.rs`. Fixtures are in `tests/fixtures/` (`basic.xnote` is a small note with text, a line,
a box and a picture). Logic that needs a window can't be tested. So pull the decision out into a
pure function in a module (as `keyseq`, `modes`, `focuskeys` and `usage` do), test that, and keep
`app.rs` as thin glue.

## 4. Reproduce, fix, verify
```bash
cd /home/user/onecoat
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test --test <file> <name>            # the new test must fail first, for the right reason
```
Fix the code, then run the full check (all three must pass):
```bash
cargo test --no-fail-fast 2>&1 | grep -E "FAILED|panicked|^test result: F"
mkdir -p /dev/shm/oc-tmp && TMPDIR=/dev/shm/oc-tmp cargo test --no-fail-fast -- --test-threads=1 2>&1 | grep -E "FAILED|panicked"
cargo clippy --all-targets 2>&1 | grep -E "^(warning|error)" | sort | uniq -c
```
A first build takes about 4 minutes. Run long builds in the background rather than waiting on them.

**Live check** (for UI bugs, after the tests pass). Screenshot the real app in a virtual X server:
```bash
cargo build                                 # target/debug/onecoat-viewer
export LC=<scratchpad>/lc; mkdir -p $LC/vault; cp tests/fixtures/basic.xnote $LC/vault/
. tools/livecheck/env.sh                    # first run resolves the Nix packages (cached in $LC/paths)
start $LC/vault                             # 1360×860 window at 0,0
$X mousemove 700 300 click 1; $X key ctrl+z; $X type "hi"; path 650 400 800 450   # drive it
shot after                                  # → $LC/after.png, then look at it with Read
stop
```
Settings for the run are in `$LC/home/.config/onecoat/settings.json`. Write one there before
`start` to set a profile or keys. Look at every screenshot before you claim a fix works.

## 5. Record it in `md/common_errors.md` (always, newest first)
Use the entry format at the top of that file. Write what the user saw, the mode, keywords
(error text, function names), the cause, the fix, the files, the test (`tests/x.rs::name`), and a
lesson if there is one. Keep it to about 8 lines.

## 6. Commit and report
- `git add -A && git commit -m "<what the user now sees working>"`, with the attribution lines
  from the system reminder, only after the full check passed.
- On a `bugfix/<name>` branch: `git merge develop` into it, full check again, then
  `git switch develop && git merge --no-ff bugfix/<name>`, `git branch -d bugfix/<name>`.
  Then `git push origin develop`. A bug in a released version that can't wait for the next
  release is a hotfix: see `skills/release.md`, *Hotfix*.
- The md/CHANGES.md bullet (English + `de:`) is written at release time. If it's useful, mention the
  bullet text in your report.
- Report briefly: the cause in one sentence, what changed, the test name, whether it was checked
  live (with a screenshot if it's visual), and the free disk space.

## Lessons that kept costing time
- **Which note?** In split view there are two notes. The one without the keys is `Parked`. Every
  edit, save and undo must target the right one.
- **Which mode?** A key that "does nothing" is usually taken by another mode or `Scope` (see
  `modes::reaches`), or egui widget focus ate it (Tab, arrows, Space on a focused button).
- **Two shortcuts on one key** are allowed only if their scopes never meet (`Action::meets`).
  Check `tests/settings.rs` when you change a default.
- **The owner's words** map to code names through md/GLOSSARY.md: note = an .xnote file, page = a
  page inside it, folder = OneNote's section.
- **Undo:** every change must go through an `Op` with an exact inverse, or Ctrl+Z breaks quietly.
- **Saving** is delayed by 800 ms (`SAVE_DELAY`), and exit must flush it. A test should call the
  save path directly instead of waiting.
- **Debug builds are slow** at pencil and big PDFs. Don't report "slow" before you've tried a
  release build (`cargo build --release`).
- **egui 0.38** API: check the vendored source in `~/.cargo/registry/src/*/egui-0.38*/` rather
  than guessing from memory.
- Pictures in example notes must never look like graphics errors (INTENTIONS 129).
