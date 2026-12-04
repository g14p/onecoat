# `src/sync`: keeping an open note and its file in step

This module is the editor's only way to load and save a note, and it stands apart on purpose: a
later sync design (git history, a sync daemon, a server) replaces what is in here, and nothing
outside this folder has to change.

## What the editor uses

The window (`src/app.rs`) talks to one type, `Session`, and to nothing else in here except the
types its methods return:

| Call | When the editor calls it |
|---|---|
| `Session::open(Box<dyn Store>)` | A note is opened for editing |
| `doc()`, `version()`, `touched()` | Drawing: `version` changes whenever `doc` does; `touched` lists the pages the last edit, undo or redo changed |
| `edit(Vec<Op>)` | The user changed something (`Op`: `src/ops.rs`) |
| `undo()`, `redo()` | Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z |
| `dirty()` | Whether to show "unsaved" and to save soon |
| `save() -> Outcome` | About 1 s after the last edit, and before the note is closed or renamed |
| `check() -> Outcome` | The folder watcher saw the file change |
| `conflicts() -> &[Conflict]`, `resolve(&[Choice])`, `keep_both(&mut dyn Store)` | The conflict panel |
| `moved(Box<dyn Store>)` | The note's file was renamed |

`Outcome` tells the window what happened: `Unchanged`, `Saved`, `Reloaded` (the file changed and
nothing was unsaved), `Rebased` (the file changed and the unsaved edits were replayed on it),
`Conflicts(n)`, `Busy` (the file isn't a whole note right now, for example still arriving: try
again), `Error`.

## What is in here

* `mod.rs`: `Session`, which decides when to read, merge and write, and holds the unsaved edits,
  undo and the open conflict.
* `rebase.rs`: the `Merger` in use. It replays unsaved edits on the changed file. Where both sides
  changed the same item, that's a `Conflict` for the user to settle.
* `store.rs`: where the bytes live. `FileStore` writes through a hidden temp file plus a rename,
  so a sync client never uploads half a note. `MemoryStore` is for tests.

## Swapping it

* **Different merge rule:** implement `Merger` and pass it to `Session::with_merger`.
* **Different storage** (git, a server): implement `Store`.
* **A different design altogether:** replace this folder. Keep `Session`'s methods and the `Outcome`,
  `Conflict` and `Choice` types, and the editor keeps working. `tests/sync.rs` describes today's
  behaviour; keep the tests that still apply.

Items in xnotes files have no ids, so edits name their items by value (`src/ops.rs`). An edit
whose item is no longer there misses rather than changing a different item. This is what makes
replaying safe.
