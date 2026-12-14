# Shortcut tree

How OneCoat's default shortcuts are organised now, and where new ones should go. Read this
before you choose a default key for a feature (`skills/feature.md`). Update it whenever a default
changes. The source of truth is `Action::default_binding` and `Action::scope` in
`src/settings.rs`. The keyboard modes are in `src/modes.rs`.

## Rules the code already enforces
- Every shortcut can be changed in the settings (INTENTIONS: "make all shortcuts of onecoat variable").
- A shortcut is one to three presses: `P`, `Shift+E`, `Ctrl+W H`, `C I W` (`src/keyseq.rs`).
- After a Ctrl/Alt start (`Ctrl+W`, `Ctrl+B`), a key that completes nothing is swallowed, as in vim.
- Each action has a **scope**, which decides the modes in which it fires (`modes::reaches`):

| Scope | Fires in |
|---|---|
| Everywhere | every mode except Overlay |
| Panes | Navigation (any pane) and vim normal |
| Page | Navigation with the page focused (paging mode) |
| Lists | Navigation in the folder or notes list |
| Typing | in note text, a text box, or vim normal |

- Two actions may share a key only if their scopes never meet (`Action::meets`). That is why `J`
  is "scroll down" on the page and "next row" in a list.

## Current defaults by family

**Plain letters = tools on the page (OneNote-like, one key, Scope Page)**
`P` pen · `Shift+P` pencil · `Shift+H` highlighter · `E` eraser · `Shift+E` eraser while held ·
`S` lasso · `V` hand · `T` text · `C` pen colours · `I` insert picture · `Shift+I` insert page ·
`Shift+D` delete page

**Vim movement (Page / Lists, can be switched off with the vim paging toggle)**
Page: `H J K L` scroll · `G G` first page · `Shift+G` last · `/` search · `Shift+J / Shift+K` other
page in split view.
Lists: `J K` rows · `H L` out/in · `A` new · `C I W` rename · `S` mark for split · `V` open split ·
`M S` mark for selection · `Shift+J / Shift+K` extend the selection · `Tab / Shift+Tab` subnotes

**Ctrl+letter = app and document commands (Windows/OneNote habits)**
`Ctrl+O` open vault · `Ctrl+Shift+O` open note · `Ctrl+S` save · `Ctrl+Q` quit · `Ctrl+N` new
note · `Ctrl+Shift+N` new folder · `Ctrl+F` search · `Ctrl+Shift+F` find notes · `Ctrl+E` export
PDF · `Ctrl+P` palette · `Ctrl+,` settings · `Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z` undo/redo ·
`Ctrl+Shift+B` sidebar · `Ctrl++ / Ctrl+- / Ctrl+0 / Ctrl+Shift++` zoom
Typing: `Ctrl+B / I / Shift+U` bold, italic, underline · `Ctrl+1/2/3` headings · `Ctrl+.` bullets ·
`Ctrl+/` numbers · `Ctrl+U / Ctrl+K` delete to line start/end

**Ctrl+prefix trees (vim-like "leader" families)**
- `Ctrl+W …` = **window / panes**: `H` left, `L` right, `S` swap the two notes.
- `Ctrl+B …` = **bookmarks (page markers)**: `A` add.
- `:` = the command line (`:q`, `:w`, `:switch`, …), `src/commands.rs`.

**Other keys**: `F1` help · `F2` rename · `F11` full screen · `Space / Shift+Space` screen down/up ·
`Home / End` · `Delete` · `Escape` select nothing.

## Problems seen
1. `Ctrl+B` is both the bookmark prefix (Panes) and bold (Typing). The scopes don't meet, so it
   works, but a user who learns one is surprised by the other.
2. Lots of different things hang on plain `Ctrl+letter` with no pattern, and the free
   `Ctrl+letter` keys are running out.
3. The tool letters follow OneNote's *meaning*, but `S` for lasso and `V` for hand are
   Photoshop-like, not OneNote.
4. The prefix trees have only one to three leaves each, so they're hard to discover.

## Direction for new defaults (proposal; the owner decides)
- **A page tool or a one-shot page action** → one plain letter, or Shift+letter, in Scope Page.
  Pick a free letter that names it in English.
- **App, file or window commands that a Winlover expects** → the Windows/OneNote `Ctrl+…` key, if
  OneNote has one.
- **Everything else goes into a tree, `prefix` + mnemonic letter**, with one prefix per area:
  - `Ctrl+W` window and panes (split view, focus, swap, close: `Ctrl+W Q`);
  - `Ctrl+B` bookmarks and page markers (add `A`, delete `D`, next `N`, previous `P`, rename `R`);
  - candidates for new trees: `Ctrl+G` "go to" (pages, notes, markers), `Ctrl+T` text formatting
    (frees `Ctrl+B` for bold only?). Ask the owner before you add a prefix.
- The palette (`Ctrl+P`) and `:` should one day list every action, so a deep key is never the
  only way to reach it. Today they list only the commands in `src/commands.rs`.
- The help (F1, `src/howto.rs`, through the settings list) and the shortcut PDF ("Print
  shortcuts") are generated from `Action::ALL`. So every new action needs a label in English and
  German, and nothing else, to appear there.

## Changelog of this file
- 0.43.0: first version (Shift+E added).
