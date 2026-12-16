# `src/sync`: keeping an open note and its file in step

This module is the editor's only way to load and save a note, and it stands apart on purpose:
a different sync design replaces what is in here without touching the editor. The design is
written down in `../../md/sync_concept.md`; `tests/sync.rs` and `tests/merge.rs` pin it down.

## What the editor uses

The window (`src/app.rs`) talks to one type, `Session`:

| Call | When the editor calls it |
|---|---|
| `Session::open_with(store, History::for_note(path), mode)` | A note is opened (`Session::open`: memory history, smart mode) |
| `doc()`, `version()`, `touched()` | Drawing: `version` changes whenever `doc` does; `touched` lists the pages the last edit, undo or redo changed |
| `edit(Vec<Op>)`, `undo()`, `redo()` | The user changed something (`Op`: `src/ops.rs`, page inserts included) |
| `dirty()`, `mode()`, `set_mode(Mode)` | "Unsaved", and smart sync on or off |
| `save() -> Outcome` | Smart: about 1 s after the last edit (catches up with the file first). Manual: only checks |
| `force_save() -> Outcome` | Manual saving's Ctrl+S, "Save (overwrite theirs)", saving a deleted note again |
| `check() -> Outcome` | The folder watcher saw a change (deferred while a stroke or text box is in progress) |
| `reload()` | "Reload (discard mine)" |
| `conflicts()`, `settle(i, Choice)` | The conflict panel: keep mine, theirs or both of an item changed on both sides |
| `can_undo_merge()`, `undo_merge()` | "Undo the merge": mine back, theirs to "Name (other device).xnote" |
| `merge_copies()` | Conflict copies next to the note are merged in and put away |
| `find_moved(paths)`, `moved(store)`, `gone()`, `changed_on_disk()` | Renamed or deleted elsewhere; manual saving's "changed on disk" |
| `take_notices()` | What a merge did that the user should hear about |

`Outcome`: `Unchanged`, `Saved`, `Reloaded` (the file changed, nothing here needed merging),
`Merged(n)` (merged; `n` items are in conflict, kept twice), `ChangedOnDisk` (manual saving, the
file changed under unsaved edits), `Gone`, `Busy` (the file isn't a whole note yet: try again),
`Error`.

## What is in here

* `mod.rs`: `Session`: when to read, merge and write; unsaved edits, undo (remapped when a merge
  moves pages), conflicts.
* `merge.rs`: the three-way merge: items matched by content (a moved stroke is still the same
  stroke), pages aligned, fields merged one by one, conflicts kept twice, a safety net that never
  writes a note that does not read back.
* `text.rs`: word-level three-way merge of a text box's text.
* `history.rs`: earlier versions of a note, outside the synced folder; the merge picks its
  ancestor from them.
* `twins.rs`: one note in two places (moved on one device, edited on another before it heard
  of the move): which place to keep, the merge, what to ask the user. Told apart by the
  manifest's `created` time and this machine's history, which notes the places a note had.
* `copies.rs`: recognising sync clients' conflict copies.
* `lineage.rs`: which version grew from which, one file per device under `.onecoat/lineage/`,
  each line with the time it was written; `last_writer` names the device that wrote a version
  (the writer avatar, `src/tribe.rs` names it).
* `store.rs`: where the bytes live. `FileStore` writes through a hidden temp file plus a rename,
  so a sync client never uploads half a note. `MemoryStore` is for tests.

Items in xnotes files have no ids, so edits name their items by value (`src/ops.rs`). An edit
whose item is no longer there misses rather than changing a different item.
