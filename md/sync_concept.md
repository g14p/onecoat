# OneCoat sync concept (editor side)

Status: **spec, implemented in `src/sync/`**. Version 1, for OneCoat 0.7.

This document states how the OneCoat editor keeps an open `.xnote` file in step with
changes that other devices make to the same file through a synced folder (Nextcloud, Syncthing
and similar). It builds on the *onecoat syncbot* concept (the multi-format bot, handed over as
`onecoat-syncbot.zip`), checks that concept against the editor's situation, and lists the edge
cases this design handles and the ones it leaves open.

---

## 1. The situation

* The notes live in a folder that a sync client mirrors between devices. The phone runs xnotes
  and edits the same files. OneCoat runs on the laptop.
* The editor saves on its own, about a second after the last edit.
* The sync client gives no help beyond whole files. It may overwrite a file that is newer than
  the version the phone edited. It may write *conflict copies* next to a file (Nextcloud:
  `Name (conflicted copy 2026-12-04 093012).xnote`). It may write a file in place, not
  atomically. It may touch a file without changing it.
* `.xnote` items have **no ids**, and neither do pages (`docs/xnote-format/03-items.md`). The
  only ids are the `id`s that connectors glue to, and `group` numbers. Both are small integers
  that each device picks on its own.

## 2. What the syncbot concept gets right, and what changes here

| Syncbot idea | Verdict for the editor |
|---|---|
| Git keeps history; merging is done per object, not per line of text | **Kept.** A note's history is kept as manifests (§5), with no git needed: the editor only needs ancestors. |
| Three-way merge per object with the user's rules (a deletion stands only if nobody changed the item; a changed item survives a deletion; when in doubt, keep both) | **Kept**, exactly (§6). |
| Find the right ancestor: try the recent versions, take the one the incoming file differs from least | **Kept, with a bias.** Ties and near-ties go to the *older* version. When the ancestor guessed is too new, an item the phone never saw looks deleted by the phone and gets lost. When it is too old, an item the phone did see looks added by the phone, and then it is recognised as the same item and kept once. Deletions count double in the distance (§5.3). |
| Diff in the app's own format (projections) | **Not needed.** The editor and xnotes both read and write `.xnote`, so nothing is lost in translation. Numbers are still compared with a small tolerance (§4.1), because another writer may round them differently. |
| Match objects by geometry within 0.3 % of the page width | **Changed.** In one format, exact equality (up to rounding) is the primary match. Geometry decides only between the items left over (§4.2). |
| Moves are delete + add (known limit) | **Fixed.** Moving is the editor's most common edit. A move is recognised: same item, every point shifted by the same offset. Moving on one side and recolouring on the other gives a moved, recoloured item, not two copies. |
| Pages matched by position (known limit) | **Fixed.** The editor inserts pages (Shift+I), so pages are aligned by content (§4.3). A page inserted in the middle changes nothing after it. |
| Text compared as whole blocks (known limit) | **Fixed.** Text box contents are merged word by word (§6.4). Only edits that overlap keep both versions. |
| Nextcloud conflict copies are merged and removed | **Kept**, for the open note, with more naming patterns (§7). The copy goes into the history, not straight to deletion. |
| A file missing from one place is restored; one missing everywhere is deleted | **Adapted** to one file: §8.3. |
| Poll, with a settle time | The editor already watches the folder (events, plus a check every second). A file that does not parse as a whole note is "busy" and is tried again later. This replaces the settle time without adding delay. |
| Write atomically; before overwriting, check that the file is still what was read | **Kept** (§8.1). |

## 3. Two modes

**Smart sync** (default). Everything below.

**Manual saving** (Settings → Sync, or right-click the *Live* label). This is a fallback for
when merging is not wanted:

* Nothing is saved on its own. **Ctrl+S** writes the note as shown over whatever the file holds.
* If the file changes and there is nothing unsaved here, the note reloads, as in the viewer.
* If the file changes and there are unsaved edits here, nothing is merged. A bar says so and
  offers **Save (overwrite theirs)** and **Reload (discard mine)**.
* Switching to another note, or closing the window, with unsaved edits asks *Save / Discard /
  Cancel*.
* Before a manual save overwrites a version this editor has not seen, that version goes into
  the history (§5), so it can still be recovered.

Switching modes keeps unsaved edits. Going back to smart sync saves them through the normal
merge.

## 4. Recognising the same thing on two sides

### 4.1 Equal items

Two items are **equal** when their JSON is equal after numbers are compared with a tolerance
of 0.01 content px (absolute), or 1e-6 (relative) for numbers above 10,000. Keys are compared
as sets, so the order they are written in does not matter. A `canonical key` (numbers rounded
to 1/100, keys sorted) lets equal items be found by hashing, in linear time.

### 4.2 Pairing an item with its changed self

After equal items are paired (as multisets, so two identical strokes are two items), the items
left over on a page in the ancestor (`A`) and in a side (`S`) are paired by this rule:

1. Same `kind`, and
2. one of:
   * **moved**: every coordinate is shifted by the same offset (within the tolerance), and
     everything else is equal, or
   * **same place**: bounding boxes overlap with IoU ≥ 0.6 (a recolour, a new width, a resize,
     changed text, a changed shape), or
   * **same asset**: images pointing at the same asset (a resized or moved picture).
3. Among candidates, the best score wins: moved, then same asset, then highest IoU. Each item
   pairs at most once (greedy, best first).

Everything in `A` left unpaired is **deleted** by that side. Everything in `S` left unpaired is
**added**.

A paired item's change is a **patch**: the set of fields that differ.

* Geometry is one field, `geometry` (samples, points, rect, pos, start, end, cuts, connector
  points). A move or a resize changes it.
* Other fields are top-level keys, except `config` (ink settings), which is split into its
  own keys: `config.rgba`, `config.base_width`, and so on.

### 4.3 Aligning pages

Pages are aligned (ancestor with each side) by a dynamic program, like `diff` on lines, where
two pages match when they are *similar*:

* similarity = Jaccard index of their items' canonical keys, and
* a page with no items is similar (0.5) to another empty page of the same size, which keeps
  blank pages in order.

Pages match only at similarity ≥ 0.3, and the alignment keeps their order. Unmatched ancestor
pages are **deleted** by that side; unmatched side pages are **added** (with their place
remembered: after the page before them).

## 5. History (finding the ancestor)

### 5.1 What is kept

Every version of a note that the editor **read** from the file or **wrote** to it. Only the
manifest is kept, deflated: items refer to assets by name, and the merge takes asset bytes
from the sides it merges, never from an ancestor. Versions are stored outside the synced
folder, in `$XDG_DATA_HOME/onecoat/history/<hash of the note's path>/`, so they never travel to
the phone. They are named `<unix ms>-<content hash>.json.z`. A renamed note takes its history
along.

### 5.2 What is kept how long

* Every version from the last 15 minutes.
* After that, the last version of each 10-minute slot for 2 days.
* After that, one per day for 30 days.
* At most 400 versions and 200 MB per note. The oldest are pruned first.

The reason: the phone may have last synced hours ago. A version near the one it saw must still
be there. A version per save alone would only reach back a few minutes while someone writes.

### 5.3 Choosing the ancestor for an incoming file `T`

Candidates are the history, newest first. Candidates identical to one already tried are
skipped. For each candidate `C`, `distance(C, T) = 2·deleted + modified + added`, from §4.
The ancestor is the candidate with the smallest distance. Among candidates within
`max(1, 5 %)` of the smallest, the **oldest** wins (the bias explained in §2). The search
stops early at a distance of 0. Normally that is the version last written, since the phone
edited what the editor saved.

When the history is empty, for example for a note opened for the first time with unsaved
edits, the ancestor is the version the editor loaded.

### 5.4 Lineage: where a version came from

The history alone cannot tell two cases apart. An old version coming back (another device saw
little) must keep what was added here since. A version that went on and removed something must
remove it here too. Between two OneCoats on one vault this guess made them write their own
versions back and forth.

So every OneCoat writes, for each version of a note it saves, one line: the new file's hash,
then the hashes of the file versions it grew from (read, merged in, or taken from copies). The
lines go into the device's **own** file, `.onecoat/lineage/<device>`, in the vault. One file per
device: two devices never write the same file, so the sync client never makes a conflict copy
of it. The device name is 16 random hex digits, picked once and kept in the settings (a host
name repeats too easily: two laptops called `laptop`).

For an incoming file whose hash is in some device's lineage, the ancestor is the newest version
it grew from that this device also knows. Without a line (a version written by xnotes, or the
line not synced yet), the search of §5.3 is used.

A line ends with the time it was written, ` @<ms since 1970>` (INTENTIONS 178); older OneCoats
skip the word. A new note gets a line with no parents. So the device that last wrote a version
is known: the one with the latest line for its hash. The top bar shows it as the writer avatar.
Nothing else depends on the time; clocks may differ.

* **Stranded versions.** A version that comes back as a conflict copy lost to another device's
  version. It never was the file the others had, so it is no ancestor of theirs: what it has
  and theirs lacks would look removed. It is left out of the §5.3 search, and with it the
  versions this device wrote in a row before it (its **local run**, read from the own lineage).
  A version that did come in as the file is never stranded, even when the same bytes also turn
  up as a copy (two devices merged alike).
* **A conflict copy deletes nothing.** It may come from a version older than any ancestor found.
  What it lacks it may never have had. So it is merged against only what it still has of the
  ancestor: it adds and changes, it does not remove. Better an erased stroke back than a drawn
  one lost.

## 6. The merge

`merge(ancestor A, theirs T, mine M) → result R, conflicts, notices`

`M` is the note as shown in the editor: everything saved plus everything unsaved. `T` is the
file now (or a conflict copy).

### 6.1 Items: the rules

For each ancestor item, given what each side did with it:

| mine | theirs | result | reported |
|---|---|---|---|
| unchanged | unchanged | it | |
| unchanged | changed | theirs | |
| changed | unchanged | mine | |
| changed | changed, other fields | both patches | |
| changed | changed, same field, same value | it | |
| changed | changed, same field, different values | **both kept**, theirs drawn just above mine | **conflict** |
| deleted | unchanged | deleted | |
| unchanged | deleted | deleted | |
| deleted | deleted | deleted | |
| deleted | changed | theirs (the change survives) | notice |
| changed | deleted | mine | notice |

Text fields try §6.4 before they count as a conflict.

**Added items:** everything added on either side is added. An item added on both sides
equally (§4.1) is added once, matched as multisets: two equal additions on one side and one
on the other give two.

### 6.2 Order (z-order)

Mine's order is the backbone. An item only theirs has goes in right after the nearest item
before it in theirs that is also in the result, or at the bottom if there is none. When both
sides kept both versions of an item, theirs goes right above mine.

### 6.3 Pages, and the note itself

* A page added on one side is added, after the page it follows on that side.
* A page deleted on one side is deleted, unless the other side changed something on it. Then
  it stays, with that side's changes, and a notice.
* Pages kept on both sides are merged item by item (§6.1), and their own fields (size, style,
  rooms, PDF page) field by field, three-way. A field both sides changed differently takes
  one fixed side, with a notice (below).
* Top-level fields (`style`, `margins`, `new_page_size`, `created`, …) are merged three-way
  per field the same way. `bookmarks` are mapped to the merged pages and merged three-way by
  name, so a bookmark removed on one side stays removed. `writer` comes from the fixed side.
* **The merge is symmetric.** Merging A into B gives the same note as merging B into A. Two
  devices that merge the same two versions write the same bytes, and the sync settles instead
  of going back and forth. Where a choice must be made (a field changed differently, pages
  inserted at the same place, an asset name used for two pictures, ids picked on both sides),
  the side whose content sorts first by a canonical key wins, not "mine". The notices still
  say which side is "here" and which is "there".
* A merge whose result is exactly the file as it is writes nothing.

### 6.4 Text inside a text box

When both sides changed the `text` of the same box, the text is merged word by word, three-way
(diff3 on words and the spaces between them). Non-overlapping edits are combined. Overlapping
ones that differ fall back to keeping both boxes (a conflict).

### 6.5 Assets and other entries

* Asset entries are joined by name. If both sides have the same name with different bytes
  (with random names this is unlikely, but possible), theirs is renamed to a fresh name and
  its items are pointed at it.
* Other entries (`assets/source.pdf`, `flow.xml`, `markups.xfdf`, templates) are merged
  three-way by bytes. When both changed differently, mine wins, with a notice.
* `to_bytes` leaves out images and audio that no item uses, as before.

### 6.6 Ids that devices pick on their own

* **Glue `id`s** (connectors): if the result has two items with the same `id` on a page, the
  one from theirs gets the next free number, and theirs' connectors on that page that named
  the old number are pointed at the new one.
* **`group` numbers**: a group number that both sides started using for different new groups
  (not in the ancestor) is renumbered on theirs' items.

### 6.7 Safety net

The result must read back as a note (`Note::from_parts`). If it does not, nothing is merged.
Theirs is shown, and mine is written to a copy, `Name (my version).xnote`, so nothing is lost.

## 7. Conflict copies

Names recognised as conflict copies of `Name.xnote` (in the same folder):

* Nextcloud desktop: `Name (conflicted copy <anything>).xnote`
* Nextcloud Android and others: `Name (conflict <anything>).xnote`,
  `Name_conflict-<digits>-<digits>.xnote`
* Syncthing: `Name.sync-conflict-<anything>.xnote`
* Dropbox: `Name (<anyone>'s conflicted copy <anything>).xnote`

When the open note has conflict copies (checked when it opens and whenever the folder
changes), each copy is merged in as another "theirs" (§5.3 finds its ancestor). The result is
saved. Each copy is then **moved into the history** (`<unix ms>-conflict-copy.xnote`) and so
taken out of the synced folder. The window says which copy was merged. A copy that does not
read as a note is left alone.

## 8. When things happen

### 8.1 Saving (smart mode)

1. About 0.8 s after the last edit, and when switching notes or closing.
2. Read the file. If its content hash is what was last read or written, skip to 4.
3. Otherwise, merge (§6) with the file as theirs, and show the result.
4. Write to a hidden temp file in the same folder, on a save thread so drawing never waits
   (INTENTIONS 176); the rename happens back on the UI thread. Just before renaming it over the note,
   read the note's stamp (time and size). If the note changed since step 2, go back to 2, at
   most three times, then report busy and try again in a second.
5. Record the version written in the history.

### 8.2 When the file changes (smart mode)

The folder watcher reports a change, the session checks the file:

* Same content as last read or written (only touched, or our own save coming back): nothing
  happens.
* Does not parse (still arriving): **busy**, tried again every second. The old version stays
  on screen.
* Parses, and nothing is unsaved here: the note is merged anyway, since the ancestor search
  may find that the incoming file is stale (§5.3). It is then saved only if the merge result
  differs from the incoming file. Usually it does not, and this is a plain reload.
* Parses, and there are unsaved edits: merged, then saved (§8.1).

Checks wait while a gesture (lasso, move, resize) or typing in a text box is in progress, so
the item the user holds does not move under the pointer. They run as soon as it ends.

### 8.3 Deleted or renamed elsewhere

* **Renamed:** when the open note disappears, the folder is searched for a note with the same
  content hash as the version last read or written. If one is found, the editor follows it.
  The history moves along.
* **Deleted**, with nothing unsaved: the note closes, with a message.
* **Deleted**, with unsaved edits: they stay on screen, and a bar offers **Save again** and
  **Discard**. A deletion is never undone silently.

### 8.4 Conflicts in the window

Conflicts do not block editing. Both versions are on the page. The conflict panel lists them,
outlines theirs in blue and mine in orange, and offers per conflict:

* **Keep both** (the default): the panel entry is dismissed.
* **Keep mine** / **Keep theirs**: the other version is removed. This is an ordinary edit, so
  it can be undone.

Plus, for the whole merge: **Undo the merge: keep my version, put theirs in a copy**. This
writes theirs as `Name (other device).xnote` and mine to the note.

If the window closes with conflicts still listed, both versions stay in the file, which is
safe. The list itself is not kept.

### 8.5 Undo across a merge

The undo history is kept. Its steps name items by value (`ops.rs`), so they still apply to
items the merge left alone. A step whose item the other device changed or removed does not
apply any more. It is dropped, with the message *"That step was changed on another device"*.
Page numbers in the undo history are mapped through the page alignment, so a page inserted
elsewhere does not send an undo to the wrong page.

## 9. Edge cases

| # | Case | Handled by |
|---|---|---|
| 1 | Another app re-saves the note without changes, with different key order or float formatting | §4.1 tolerance: no change |
| 2 | The file is touched (mtime only) or our own save comes back | hash compare, §8.2 |
| 3 | The file is half written when read | busy + retry, §8.2 |
| 4 | The phone edited an older version and the sync client overwrote a newer one | ancestor search with the older-bias, §5.3 |
| 5 | The phone's ancestor is older than the history reaches | closest older version, so at worst its deletions of items the history no longer holds are lost (the items stay) |
| 6 | Both sides draw the same stroke (or paste the same picture) | added once, §6.1 |
| 7 | The user duplicated an item on purpose (equal items) | multiset counting, §4.2 and §6.1 |
| 8 | Move here, recolour there | both patches, §4.2 and §6.1 |
| 9 | Move here, different move there | both kept, conflict |
| 10 | Delete here, recolour there | the recoloured one survives, with a notice |
| 11 | Both edit the same text box, different words | word merge, §6.4 |
| 12 | Both edit the same words | both boxes, conflict |
| 13 | Page inserted in the middle on one side, edits on later pages on the other | page alignment, §4.3 |
| 14 | Page deleted there, drawn on here | page kept, notice, §6.3 |
| 15 | Both insert a page at the same place | both pages, theirs after mine |
| 16 | Same asset name, different pictures | theirs renamed, §6.5 |
| 17 | Connector glue ids or group numbers collide | renumbered, §6.6 |
| 18 | Conflict copy appears | merged and moved to history, §7 |
| 19 | Several conflict copies | merged one after another, oldest first |
| 20 | The file is deleted while open | §8.3 |
| 21 | The file is renamed elsewhere | followed by content hash, §8.3 |
| 22 | The file changes while the user drags or types | check deferred until the gesture ends, §8.2 |
| 23 | The file changes between our read and our rename | compare stamps before rename, retry, §8.1 |
| 24 | Disk full or read-only | write fails, the temp file is removed, edits stay unsaved, a message is shown, retried on the next edit or check |
| 25 | The merge produces something that does not read back | safety net, §6.7 |
| 26 | Undo after a merge | §8.5 |
| 27 | Two OneCoat windows (two laptops) on one note | each merges the other's saves like a phone's |
| 28 | Clock skew between devices | never used: only content hashes and stamps of this machine |
| 29 | Smart sync switched off with unsaved edits | kept, saved manually, §3 |
| 30 | Notes with PDFs (big assets) | the history keeps manifests only, §5.1 |
| 31 | A very long note (thousands of items) | merge is linear apart from leftover pairing (only unmatched items) and the page DP (pages², small) |

## 10. Known limits

* Pairing a changed item with itself is a guess (§4.2). A stroke both moved *and* reshaped
  (only partly erased, for example) is a deletion and an addition.
* Erasing part of a stroke splits it in xnotes. A split on one side and a recolour on the
  other keeps both: the recoloured whole stroke and the pieces.
* The history lives on this machine. A second laptop has its own.
* Changes in `flow.xml` (typed text flowing across pages) are compared as a whole file.
* Conflict copies of notes that are not open are listed in the library as notes until they
  are opened.

## 11. Several versions on one vault

The vault may be used by OneCoats of different versions and by xnotes, which can be newer than
OneCoat. What each promises the others:

* **A newer format is read-only.** A note whose manifest names a format version above the one
  OneCoat knows (`FORMAT_VERSION`) is shown but never written. The status line says why.
* **Unknown things survive a round trip.** Fields OneCoat does not know (in the manifest, a
  page or an item) and files in the zip it does not know are written back unchanged.
* **A foreign flow is locked.** When the note's text (`flow.xml`) holds elements OneCoat does
  not know, writing it back would lose them. The text is shown but not changed; the ink can
  still be edited.
* **An upgrade elsewhere moves unsaved edits to a copy.** When a newer xnotes writes the note
  in a newer format while OneCoat has unsaved edits, theirs is shown and the edits go to a copy
  next to the note.
* **A clean diff.** The manifest keeps the key order the phone wrote, through edits and merges
  (field order of the note, of pages and of items; a canvas keeps `items` where it was). A note
  opened and saved without a change, or merged to what the file already is, is not written. The
  other files of the zip keep their bytes. An asset renamed by a merge is named after its
  content, so both devices pick the same name.
* **Sidecars merge.** Files under `.onecoat/` are shared by the devices too:
  * `lineage/<device>`: one per device, never shared (§5.4);
  * `note-display-order.json`: saved over what another device wrote since it was loaded, per
    folder: a folder changed here goes as here, one left alone takes the file's;
  * `split-view-slots.json`: read, changed in one slot and written at once;
  * `.xnote/colors.json` (xnotes' own file): read, changed in one name and written at once,
    other fields kept.

`tests/syncsim.rs` checks the whole: a synced folder in memory (a cloud, one local folder per
device, sync clients that move one file at a time and make conflict copies), a **tribe** of 2 to
10 OneCoats and an xnotes that keeps the note in memory and writes it whole, random edits from
many seeds. With the Nextcloud quirks on, conflict copies are named by time only (two in one
second make a copy of a copy), the client leaves hidden temp and `.db` files, devices go offline
for a while, and downloads may be written in place and cut off half way. Every device ends with
the same note, no conflict copy is left, and nothing added is lost. `one_game` (ignored) replays
one game: `SEED`, `STEPS`, `TRIBE`, `NEXTCLOUD=1`, `INPLACE=1`, `WATCH=<stroke id>`.
`tests/compat.rs` and `tests/cleandiff.rs` check the promises above.

## 12. Where it lives

| File | What |
|---|---|
| `src/sync/mod.rs` | `Session`: modes, check, save, conflicts, undo across merges |
| `src/sync/merge.rs` | §4 and §6: matching, page alignment, the three-way merge |
| `src/sync/text.rs` | §6.4: three-way word merge |
| `src/sync/history.rs` | §5: versions, retention, the ancestor search |
| `src/sync/copies.rs` | §7: conflict copy names |
| `src/sync/store.rs` | atomic writes, stamps |
| `src/sync/lineage.rs` | §5.4: the lineage files |
| `tests/merge.rs`, `tests/sync.rs`, `tests/history.rs` | the rules above as tests |
| `tests/syncsim.rs`, `tests/compat.rs`, `tests/cleandiff.rs` | §11 as tests |

## 13. Notes from implementing it

* **A version enters the history only once the note is based on it.** The file read by a check
  is recorded *after* it is merged: recorded before, it would be the closest ancestor of itself,
  and everything it changed would look unchanged (and be lost). For the same reason manual saving
  does not record a version it only reported ("changed on disk") and did not take: turning smart
  sync on later merges it against the real ancestor.
* Turning smart sync back on forgets the stamp of the version manual saving reported, so the next
  check reads and merges it.
* Whole files put away in the history (versions a manual save overwrote, merged conflict copies)
  are deleted after 30 days.
* Any entry under `assets/` counts as a picture or recording for §6.5 (two different files under
  one name are both kept), not only the `assets/image-N` names the app itself picks.
