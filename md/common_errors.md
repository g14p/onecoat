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

## Crash "changed layer_id during the frame" on right-clicking the writer avatar (0.48.0, before release)
- Seen as: the debug build closed on a right-click on the light-blue writer circle in the top bar.
- Keywords: DEBUG ASSERT, widget_rect.rs, changed layer_id, with("popup"), Tooltip, Foreground,
  show_tooltip_text, context_menu, writer_avatar
- Cause: the hover tooltip and the context menu of one response share the popup id
  `id.with("popup")`; showing both in one frame moves it from the Tooltip to the Foreground layer.
- Fix: no tooltip on the right-click frame nor while the menu is open
  (`!secondary_clicked() && !context_menu_opened()`).
- Files: src/app.rs (`writer_avatar`)
- Test: live check only (needs a window); found by the live check of the avatar.
- Lesson: a widget that has both a forced tooltip and a context menu needs this guard.

## A simulated xnotes "drew" a stroke into a note it could not open (syncsim, 0.48.0)
- Seen as: `a_tribe_survives_downloads_written_in_place_and_cut_off` failed: "seed 11: strokes lost: [8]".
- Keywords: syncsim, xnotes_acts, new_stroke, drawn, in_place, cut off, strokes lost
- Cause: the test counted a new stroke before checking that xnotes had opened the note; a
  half-downloaded file does not parse, so the stroke was never drawn. Not a sync bug.
- Fix: xnotes draws nothing when the note did not open.
- Files: tests/syncsim.rs
- Test: tests/syncsim.rs::a_tribe_survives_downloads_written_in_place_and_cut_off
- Lesson: when a stroke is never "Y" anywhere in a trace, suspect the test's bookkeeping first.

## Crash "index out of bounds: the len is 26 but the index is 37" on opening a note (0.46.1)
- Seen as: OneCoat closed right after clicking a PDF note while far down in a longer note;
  Navigation notes list. Panic at app.rs `render_ahead` (`&pages[i]`).
- Keywords: render_ahead, ahead_order, ahead_plan, current_page, page_at, layout, index out of bounds
- Cause: `self.layout` is made while drawing, so in the first frame after a note switch it still
  holds the old note's pages; `current_page` said 37 and render-ahead asked the new 26-page note
  for pages up to 36.
- Fix: `ahead_order` takes the last page when the one in view is past the end; `current_page` and
  `page_at` never name a page the open note lacks; `flow_pointer` uses `get`.
- Files: src/pdfwork.rs, src/app.rs
- Test: tests/pdfwork.rs::a_page_in_view_past_the_end_asks_only_for_pages_the_note_has
- Lesson: any index from `self.layout` may belong to the note shown last frame; use `get`.

## A fast H gets lines between its strokes (0.46.1)
- Seen as: drawing an H fast (3 to 4 a second) joined its strokes with lines not drawn; pen,
  pencil, highlighter (the eraser too); Navigation page. The owner guessed undersampling: not it.
- Keywords: press_moves, primary_down, PointerButton, stroke_steps, stroke_input, edit_input
- Cause: a pen-up between strokes lasts 30 to 50 ms; when a frame took longer, the release and the
  next press came in one frame, `primary_down` was true again, so the stroke never ended and the
  moves made with the button up (and the next stroke) were added to it.
- Fix: the pens and the eraser walk the frame's press, move and release events in order
  (`editor::stroke_steps`); moves with the button up draw nothing.
- Files: src/editor.rs, src/app.rs (stroke_input)
- Test: tests/editor.rs::strokes_in_one_frame::a_fast_h_in_one_frame_makes_three_strokes_and_no_line_between_them
- Lesson: per-frame pointer state (down, pressed) loses order; for strokes read `i.events`.

## Cursor freezes, then catches up, about 0.8 s after the last stroke (0.46.1)
- Seen as: "the cursor ... wouldnt move for a fraction of a second ... then delayed it would catch
  up at once", sometimes, right after drawing; Navigation page; gone with smart sync off.
- Keywords: SAVE_DELAY, save_now, Session::save, begin_save, finish_save, to_vec, record_base, flush
- Cause: the autosave ran on the UI thread: serialize + zip + fsync + history, up to 2.6 s on a big
  note (debug builds compile serde's generic `to_vec` unoptimized); `record_base` also joined the
  previous history thread.
- Fix: the UI thread only takes a snapshot (manifest is an `Arc<Value>`, O(1)); a save thread
  writes a staged file; the UI commits it only if the note and file are unchanged (else merged and
  saved next). JSON via `Display`/`FromStr`; history threads chain instead of joining.
- Files: src/sync/{mod,store,history,merge}.rs, src/doc.rs, src/app.rs, examples/savebench.rs
- Test: tests/sync.rs::an_edit_made_while_saving_is_still_unsaved_and_written_next (and 7 more),
  tests/doc.rs::a_snapshot_shares_the_manifest_and_an_edit_after_it_leaves_it_as_it_was
- Lesson: "sometimes lags" right after an edit: suspect the 800 ms autosave first; toggle smart sync.

## Ink and erasing start late at the beginning of a stroke (0.46.1)
- Seen as: "lag when i draw or erase when starting a stroke", sometimes (a slow or small start);
  pen, pencil, highlighter, eraser (E and Shift+E alike); Navigation page.
- Keywords: drag_started_by, is_decidedly_dragging, max_click_dist 6.0, max_click_duration 0.8,
  Sense::click_and_drag, begin_gesture, press_moves, starts_on_press
- Cause: the page canvas senses click-and-drag, so egui reports a drag only after 6 points of
  movement or 0.8 s still; the stroke began then and jumped to catch up.
- Fix: the pens and the eraser begin their gesture on the press and follow every move while the
  button is down; `click()` no longer draws the dot or erases for them (the gesture does).
- Files: src/editor.rs (starts_on_press), src/app.rs (edit_input, click)
- Test: tests/editor.rs::pens_and_eraser_start_on_the_press_not_after_six_points
- Lesson: anything that must react on the press must not wait for egui's drag_started.

## Strikethrough and circle left behind when Enter moves text out of a sketch (0.46.0)
- Seen as: text in the middle of a page, struck through, a word circled, a big scribble round it;
  Enter before the text, then Backspace: the ink stayed, the text moved; Typing text (flow).
- Keywords: inkfollow, drawings, text_mark, apart, JOIN, torn, plan step 2
- Cause: marks on text joined the scribble through box nearness, so all was one drawing; lines
  inside it moved differently, so the whole drawing stayed (INTENTIONS 162).
- Fix: a text mark joins only text marks on the same line (`apart` in `drawings`).
- Files: src/inkfollow.rs, md/stroke-text-overlap.md
- Test: tests/inkfollow.rs::marks_on_text_stay_on_it_while_it_leaves_a_drawing_round_it
- Lesson: boxes of big sketches contain everything inside; test with real layouts round trips.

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
