# Common errors

Errors that were found and fixed, so the next one is found faster. Read this before you fix a bug.
`grep -n -i "<keyword>"` on this file is usually enough. Add one entry per fixed bug and put the
newest entry first. Keep each entry short.

Entry format:
```
## <short name> (<version fixed>)
- Seen as: what the user saw; mode (Navigation folders/notes/page, Typing text/box/vim, Overlay)
- Keywords: error text, log words, function names worth grepping
- Cause: the real reason, one or two lines
- Fix: what changed
- Files: src/…, tests/…
- Test: tests/<file>.rs::<test name>
- Lesson: (optional) what to check first next time
```

---

## Changes to the note without keys lost in split view (0.43.0)
- Seen as: two notes side by side; edits (paste, drag) into the note that does *not* have the
  keys were gone after closing OneCoat.
- Keywords: Parked, split, save_at, SAVE_DELAY, keys
- Cause: only the note with the keys was saved; the parked one had no save scheduled or flushed on exit.
- Fix: the parked note gets its own save timer and is flushed on exit.
- Files: src/app.rs, src/clip.rs
- Test: tests/clip.rs
- Lesson: every edit path must ask "which note does this change?". In split view, "the open note"
  is ambiguous.

## Test depends on the number of cores (0.22.1)
- Seen as: the ink order test passed locally and failed in the Nix build.
- Keywords: ink order, threads, rayon, nix build, test-threads
- Cause: the result depended on how work was split across threads.
- Fix: the test asserts the order the code guarantees, not the order one machine happened to produce.
- Files: src/inkwork.rs, tests/inkwork.rs
- Test: tests/inkwork.rs
- Lesson: before every release, run the tests with `TMPDIR=/dev/shm/oc-tmp … --test-threads=1`.

## Test depends on timing: same-instant creation (0.28.1)
- Seen as: the library test sometimes failed; two notes made in the same instant were not in name order.
- Keywords: library, created, same instant, order, flaky
- Cause: the test assumed timestamps differ.
- Fix: the test doesn't rely on clock resolution. Tests never depend on file timing (owner's rule).
- Files: tests/library.rs
- Test: tests/library.rs
- Lesson: never use sleeps or real clocks in tests. Pass times or durations in as arguments.

## Tab focused the File menu (0.2x)
- Seen as: pressing Tab while drawing or browsing moved keyboard focus into the File menu.
- Keywords: Tab, focus, menu_button, egui focus
- Cause: egui moves focus through widgets on Tab by default.
- Fix: Tab no longer focuses the menu; a tap of Alt does (as in Windows).
- Files: src/app.rs, src/focuskeys.rs
- Test: tests/focuskeys.rs
- Lesson: when a key "does nothing" or does something odd, check first whether egui widget focus
  took it before our key handling ran.

## Text box being typed covered the toolbar (0.14.1)
- Seen as: a text box near the top of the page drew over the ribbon while typing.
- Keywords: text box, clip, toolbar, layer
- Cause: the editing overlay was not clipped to the note area.
- Fix: clip it to the note area.
- Files: src/app.rs
- Lesson: anything drawn on the page must be clipped to the content rect (split view has two of them).
