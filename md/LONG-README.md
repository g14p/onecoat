# OneCoat Viewer

The first piece of OneCoat: a native viewer for xnotes `.xnote` files, written
entirely in Rust. It is its own app, not a browser page, and it edits too: move, delete
and resize what is on a page, add pictures and text, rename, colour and delete notes and folders. Point it
at a folder (for example your Nextcloud or other cloud folder) and it shows every
note in it. When a file is added, changed or removed (the phone syncs a page, say),
the window **updates by itself** within about a second. You can watch strokes appear while
another app edits a note.

It writes a note only when you change it, and always as a whole file (a hidden temporary
file, then a rename), so a sync client never picks up half a note.

Short step-by-step guides are in the [tutorials](tutorials.md), for example
[syncing your phone and PC](setup-syncing.md).

## Run it on NixOS

```bash
cd onecoat-viewer
nix run . -- ~/Nextcloud/Notes          # a folder
nix run . -- ~/Nextcloud/Notes/Uni/Lecture\ 3.xnote   # or one note
```

The first run builds it and runs its tests, which takes a few minutes: every crate it uses is
compiled once. The flake builds with [crane](https://crane.dev), which keeps those crates as a
package of their own, so after a code change only OneCoat itself is compiled again (until
`Cargo.lock` changes). Flakes must
be enabled (`nix.settings.experimental-features = [ "nix-command" "flakes" ];`).
To install it, run `nix profile install .`. It then runs as `onecoat-viewer` and
appears in your app menu as **OneCoat Viewer**. Or add the flake's
`packages.<system>.default` to `environment.systemPackages`. `nix run .` only
compiles again when the source changes: a `cargo build` or an edited README doesn't
trigger a rebuild.

### A debug build

```bash
nix run .#debug -- ~/Nextcloud/Notes
```

The same program as a **debug build** (Cargo's `dev` profile), tests included. It compiles
faster than the optimized build (no optimizing, no link-time optimization), but runs slower,
pencil above all. The two are kept apart: `nix run .` stays the optimized one, and building
one doesn't rebuild the other. For trying out changes again and again, the quickest is Cargo
itself in the flake's shell, which only recompiles what changed:

```bash
nix develop
```

```bash
cargo run -- ~/Nextcloud/Notes
```

```bash
cargo test
```

`cargo run` and `cargo test` build in debug mode by default; their files go to `target/debug/`,
which grows to several GB (every test file is linked as its own program).
`cargo clean` empties it. [BUILD.md](BUILD.md) lists every build with its time and size,
what can be deleted, how to debug and how to make builds faster.

### Installing it for good on a NixOS that uses flakes

No `package.nix` is needed: `flake.nix` already builds the package and installs the launcher
entry (`share/applications/onecoat-viewer.desktop`, **OneCoat Viewer**) and the icon. Make
OneCoat an input of your system flake and add its package:

```nix
# /etc/nixos/flake.nix (or wherever your system flake is)
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # The folder holding OneCoat's flake.nix (the unzipped onecoat-viewer folder):
    onecoat.url = "path:/home/you/src/onecoat-viewer";
    onecoat.inputs.nixpkgs.follows = "nixpkgs"; # build it with your system's nixpkgs
  };

  outputs = { nixpkgs, onecoat, ... }: {
    nixosConfigurations.yourhost = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        ./configuration.nix
        ({ pkgs, ... }: {
          environment.systemPackages = [ onecoat.packages.${pkgs.stdenv.hostPlatform.system}.default ];
        })
      ];
    };
  };
}
```

Then `sudo nixos-rebuild switch`: OneCoat is in the launcher (log out and in once if the
launcher does not pick up new entries by itself) and on the command line as `onecoat-viewer`.
With Home Manager, put the same package into `home.packages` instead.

A `path:` input is copied into the Nix store and pinned in your `flake.lock`, so a newer
OneCoat (a new zip unpacked over the folder) is taken by `nix flake update onecoat` followed by
`sudo nixos-rebuild switch`. Without a system flake, `nix profile install .` in this folder
does the same for your user only.

It needs OpenGL. Any NixOS desktop has it (`hardware.graphics.enable`, which
display managers turn on). Both Wayland and X11 work.

On Wayland, KDE and GNOME look up a window's icon through the desktop entry named like the
app (`onecoat-viewer`). When none is installed (started with `nix run`), the viewer writes one,
with its icon, to `~/.local/share/applications` and `~/.local/share/icons`, so the books icon
shows instead of the generic Wayland one. An entry you wrote yourself, or one a package
installed, is left alone.

## Folders and notes (coming from OneNote)

OneCoat is laid out like OneNote, with one difference in naming:

| OneNote | OneCoat | On disk |
|---|---|---|
| Notebook | **OneCoat vault**: the folder you open (File → Open vault) | a folder, e.g. `~/Nextcloud/Notes` |
| Section | **folder** (left list, the *folders list*) | a folder inside the vault |
| Page | **note** (middle list, the *notes list*) | an `.xnote` or `.xcanvas` file |
| Quick Notes | **Quick notes** (top of the left list) | the notes lying directly in the vault, outside every folder |

A note is either a **canvas** (`.xcanvas`): one endless area that grows in every direction,
like a OneNote page, or a **note with pages** (`.xnote`): sheets stacked one under another, as
a PDF's pages are. **+ Add note** makes a note with one upright A4 page, for typing and
drawing, opened zoomed in to the page's width; its right-click menu makes a landscape A4 note or a canvas, or imports a PDF. The terms are listed in [GLOSSARY.md](GLOSSARY.md).

Notes are listed as they were made, oldest first. Two settings (Settings → Notes list, both on
for the Winlover) make the list your own, as in OneNote: **Sort notes by dragging**, and
**Subnotes** (Tab indents the picked notes under the note above, Shift+Tab takes them back out,
the triangle before a note folds its subnotes away; picking a note picks its subnotes; a note
dragged in among subnotes becomes one, dragged below them it stays a note of its own: the drop
line shows the level it lands at). Both
are kept in `.onecoat/note-display-order.json` at the top of the vault, which syncs with it and
holds nothing of the notes: the `.xnote` format is not touched. Notes renamed or deleted are
followed (a deleted note's place is kept 30 days, for Ctrl+Z).

## What it shows

* **Ink:** pen, pencil, calligraphy and taper strokes, shaped like the xnotes app shapes them,
  with smooth edges at any zoom. A highlighter stroke is one even layer: where a stroke crosses
  itself it doesn't get darker, but two highlighter strokes on top of each other do.
* **Pencil:** a pen stroke that is greyish (HSL saturation under 30 % and its red, green and
  blue close together), 50–90 % opaque and 1–8 px wide is drawn as pencil: graphite with a
  dense core and soft, ragged edges, streaks that follow the stroke, flecks of clean paper, the
  paper's own bumps, ends that fade where the lead is set down and lifted, glints of clean paper, crossings
  that get darker even within one stroke, and a soft groove where the paper is pressed down
  (lit from the top left). The grain is
  copied from the owner's own photo of pencil on recycled paper. Pressing harder draws darker and a little wider
  (a mouse draws at half pressure). Its stored 70 % opacity stands for full graphite. The grain
  evens out into a tone when you zoom out. A page of pencil handwriting is built on several
  cores in about 50 ms at 100 % and half a second at 400 %; past 400 % the strokes are
  magnified rather than rebuilt, since their finest grain is half a content px. After an edit,
  only the strokes it changed are built again, so a stroke just put down has its grain at once.
  Where pencil crosses itself or two pencil strokes overlap, it darkens 30 % less than plain
  layering would (the owner found it too dark); overlapping strokes are composited into one image
  (`src/layering.rs`).
  With Settings → **Use GPU for strokes** on, the graphics card draws the pencil's pixels
  (`src/gpupencil.rs`, the same image within 2/255; `examples/gpucheck.rs` compares them).
* **PDFs:** notes made on a PDF show its pages under the ink. The pages are rendered by
  [hayro](https://github.com/LaurenzV/hayro), in pure Rust. The viewer follows the page's turn,
  the space inserted into it and its margins, and re-renders sharply when you zoom.
* **Rich text (the flow):** the text typed on the phone (`flow.xml` in the note), laid out
  over the pages as the phone lays it out (`src/flowlayout.rs`, measured with the phone's own
  font files from `fonts/`): headings, bold, italic, underline, strikethrough, colours,
  highlight, sizes, the phone's 19 fonts, inline code and code lines, bullet, numbered and
  checkbox lists with indents, quotes and callouts, rules, page breaks and tables. A cover page
  takes none of it. Text with no colour is near-black on light paper. Search (Ctrl+F) finds
  its words. Type into it with the Text tool (see Editing).
* **Shapes, text boxes, images, tape** and the page ruling (lines, grid, dots).
* **Canvases** (`.xcanvas`): shown as one sheet reaching past everything drawn on it, with room
  around it, on the canvas's grid, dots or lines. It grows as things are put past its edges, and
  opens with its drawing in view. A canvas holds no text boxes (the xnotes app has none on a
  canvas and would drop them), and has no pages to add or delete.
* **Page templates and covers**: the xtemplate templates a note carries (Cornell notes, planners,
  hexagons, the photo covers, ...) draw under the page, with the parameters and colours the note
  set for them. Text in a template uses egui's own fonts, so bold and italic draw regular.

Large notes stay smooth: ink and PDF pages are prepared in the background, the pages
nearest the screen first, on several threads at once.

**Notes open fast**, PDFs included:

* The **last 8 notes** you opened are kept as they were: going back to one (A → B → A) shows it
  at once, with its undo history. Changes made to it elsewhere meanwhile are merged in as you
  return.
* The **first 4 pages of every note in the folder you are in** are rendered ahead, while nothing
  on screen waits, so clicking a note shows its PDF right away.
* When you **open a vault** (File → Open vault), the **first page of every note** in it and in
  all its folders is rendered ahead too, after the folder shown.
* **Paging through a long PDF** (J, Page Down, scrolling): while you read a page, the pages
  around it are rendered ahead, nearest first: first the 100 nearest **low-res** (a quarter as
  wide, they come quickly), then sharp: the next 10, then the 3 before, then the rest of the
  PDF outward from where you are, as long as they fit in half of the 1 GB below (a 200-page PDF
  at a normal zoom fits whole). Pages on screen always go first; a page with nothing yet shows
  its low-res render in a moment, then the sharp one. Paging fast, pages scrolled past are not
  rendered for the screen any more. After a zoom they are rendered again at the new size, once
  the zoom has settled.
* Rendered PDF pages are kept within 1 GB; the pages seen longest ago make room. First pages of
  other notes rendered ahead only take room that is free, so they never push out pages you have
  looked at.

Why a big PDF can still take a moment: OneCoat draws PDF pages itself, in software (hayro, pure
Rust), at the size they appear on screen. Debug builds compile the libraries optimized too
(`[profile.dev.package."*"]` in Cargo.toml), else a page took 40 times longer there: 40–110 ms for a simple page, more for scans and
complicated drawings, and a page is drawn again, sharper, after zooming. Notes with very many
strokes take a moment to read the first time (on the order of a second for 14 MB of ink).

## Moving around

Scrolling and zooming behave as in Firefox on Linux (its own numbers, measured side by side):
* **Mouse wheel:** a notch scrolls 6 lines (114 px) in a glide of up to 200 ms; notches in quick
  succession glide shorter (twice the time between them) and add up exactly, and a new notch
  keeps the speed of the glide it joins.
* **Touchpad:** two-finger scrolling follows your fingers at once and keeps gliding after they lift
  (Firefox's fling friction).
* **Drag:** with the left or middle button, and a flick keeps it moving.
* **Zoom:** Ctrl+wheel (one notch, one step), Ctrl + / Ctrl − and the buttons go through Firefox's
  zoom levels (20 % … 100 %, 110 %, 120 % … 300 %, 400 %, 500 %), at once, keeping the top of
  the view; Ctrl 0 goes back to 100 %; Ctrl+Shift+Plus (or the button right of "100 %") makes the page in view fill the pane's width.
* **Links in a PDF:** with the Hand tool, click a link of an imported PDF (Ctrl+click with any tool): a web address opens in your browser, a link inside the PDF scrolls to its page.
* **The speed pen's settings:** the pen (P) is xnotes' speed pen, thinner the faster you write. Its menu (C, or the colour button next to the pens) and Settings → Tools and drawing have xnotes' own sliders: Thinning, Smoothing and Top speed (0 to 100, as on the phone) and the width, with a sample line written slowly at its ends and fast in the middle. They are kept in your settings.json (`speed_pen`, with xnotes' names `speed_strength`, `speed_smoothing`, `speed_top`, `base_width`) and written into each stroke as xnotes writes them.
* **Text colours:** the text's right-click menu offers every pen colour as a text colour and as a highlight, under "Pen colours", after the text's own colours.
* **Where you left off:** a note opens on the page you last looked at (Settings → Notes → "Open notes where I left off", on by default). It is kept as the bookmark "Most Recent View"; the page of your last change is "Most Recent Edit". With "Show bookmarks" the bookmarks show as stick-on page markers on the top of the page: the eye (last viewed) on the right, the pen (last edited), your own ones, and + to make a new one (right-click one of yours, on top or between pages, to remove it). They reach no further left than the middle of the page; the rest wait in the "+N" list. Hover one to see its name; a click or a tap goes to its page. The small v on the + marker folds them down to their feet. Smaller copies sit in the grey gap between every two pages, each row with a small + for a marker on the page below it. **Ctrl+B A** ("Bookmarks Add") makes a marker for the page in view, also with two notes side by side. A pasted picture switches to the Hand tool, so you can drag it into place.
* **Touchpad:** zooming with the touchpad (pinch, Ctrl with two fingers)
  is off; switch it on under Settings → Moving around → "Zoom with the touchpad". winit doesn't report
  pinches on Linux, so the viewer listens for them itself: on Wayland through the compositor's
  pointer-gestures protocol, and on X11 through XInput 2.4.
* **Keys:** the arrows scroll 3 lines (57 px), Page Up/Down and Space a window less two lines,
  Home/End to the ends, each in a 150 ms glide; h and l sideways.
* **Page by page (J / K):** the first press fits the page in view into the window, whole and
  centred (zooming in or out). Each further press goes to the next page (J) or the previous
  one (K), fitted the same way. After any other scrolling or zooming, the next press fits again first.
* **Smooth zooming:** while a zoom moves, text is drawn from a few cached sizes scaled to fit, and
  PDF pages, templates and ink keep their last rendering, scaled; they are made sharp again once
  the zoom rests. (Text laid out at a new size every frame made egui rasterize and upload its whole
  font atlas each frame, which dropped a pinch to 20–30 fps.)
* **F11:** full screen.

## New here: the customize mode

The **Neu hier** tab (New here) sets OneCoat up for whoever uses it. **Einrichten…** makes a
practice note and asks how at home you are with computers. Depending on the answer you get one
of three profiles:

- **Rentner**: a tutorial that learns your own shortcuts for headings, bold and lists from the
  keys you press, and reminds you of them later.
- **Winlover**: OneNote's shortcuts.
- **Developer**: vim keys while typing and on the page (see below).

Every step has a back button. A tutorial you stop goes on later from the same tab. The tab also
prints all shortcuts as a PDF and exports or imports settings.json. What each profile gets, and
how to add one, is in [profile.md](profile.md).

## Vim keys

**Settings → Text → Vim keys while typing** (on for the Developer profile): in the text and in
text boxes, Escape goes to normal mode, where the caret is a block on its letter. Then
`h j k l`, `w b e`, `0 ^ $`, `gg G`, `f t` move; `d c y > <` work with them (`dw`, `ciw`,
`5jdd`, `yy`); `x p P J r`, `u` and Ctrl+R as in vim; `v` and `V` select; `i a o` and the like
write on; Escape again stops typing.

**Vim keys on the page** (when not typing): h l scroll sideways, J K go page by page, gg to the first page and G to the last, / searches. A count goes first,
as in vim: 4j and 22k move that many pages, 5G (or 5gg) shows page 5, 3l scrolls three times as far.
**Ctrl+W h** and **Ctrl+W l** move to the pane on the left or right: the folder list, the notes
list, the page. In the folder and notes lists `j k` browse, `h` takes a level out (a subnote
becomes a note, a subfolder goes to the vault's top), `l` one in (a note becomes a subnote;
folders never go into folders), and `ciw` renames (F2 also without vim keys).

**Two notes side by side.** In the notes pane `v` (or right-click a note → Split vertical left)
opens a note on the left beside the one shown; `v` on the note just reached with `j`/`k` puts
the note shown before it on the right. The folder and notes panes hide; Ctrl+W h / l move the
keys between the two notes (purple frame), and a click on the other one does too, and so does
simply moving the mouse onto it (not while a button is held).
`s` on a note marks it for the split (first right, then left, again unmarks; the row shows a
small split icon), also in another folder; `v` then opens the two. Shift+J / Shift+K page the
other note while the keys stay. `ms` picks a note; Shift+J / K pick on below / above.

**Command line.** `:` (with vim keys) or Ctrl+P (always) opens the palette, which is also the
command line: `:q` closes the pane the keys are in (one of two notes side by side, the note, or
the folder and notes panes together), `:qa` closes OneCoat. Without vim keys, type "close" or
"quit". `:w` saves (with smart sync on it only says, in green, that saving is automatic), `:q!`
closes and throws away what is not saved (smart sync off), `:wq` / `:x` save and close.
`:switch` or Ctrl+W S lets the two notes side by side trade places.

**Modes.** The keys go to one mode at a time: an overlay (a shortcut being set, the colour menu),
typing (a field, a text box, the text), or navigation in a pane; on the page that is paging mode,
where the tool keys (v, p, Shift+P …) work too. The settings window lists the shortcuts by mode
(`src/modes.rs`).

The two are switched on and off apart. Both are on by default and for the Developer profile,
both off for the Rentner and the Winlover. Details in [profile.md](profile.md).

## Editing

The top bar is laid out as OneNote's: a row of tabs (**File**, **Draw**, **Insert**, **View**)
and under it the **ribbon** of the tab chosen, its commands as icon buttons (the xnotes app's line
icons). **Undo** and **Redo** lead every ribbon. **Draw**: Type (text box), Lasso, Hand, Eraser;
Pen, Pencil, Highlighter (each with its colour under the icon) and the colour and width of the one
in use; Delete when something is selected. **Insert**: Picture, New page, Delete page. **View**:
zoom out, the zoom (click: 100 %), zoom in, full screen, show or hide the lists. **File**: open a
vault or a note, recent vaults, Settings, Quit. Hovering a button names it and its shortcut. Only
what works is in the bar; text is formatted with a right-click while typing (see Text).

| | |
|---|---|
| **Hand** (V) | Drag to scroll; a click selects the item under it; Shift+click or Ctrl+click adds a picture, stroke or box to the selection, or takes it out |
| **Speed fountain pen** (P) | xnotes' **Speed** pen: the line is thinner where you write fast and full where you write slowly, as on the phone (each point keeps its time and its width, so the phone draws it the same). Speed strokes from the phone are drawn as there too. Draws in a OneNote pen colour (16, Windows' named colours) or one already used in the note ("In this note"); widths 1, 2, 3, 5, 8, 12 px. The button beside the tool, or **C**, opens and closes colours and widths. Inside that menu a letter picks a colour (**R** red, **G** green, **Y** yellow, **O** orange, **B** black, **W** white) and a digit the width, which closes it: **C R 3** = red at width 3, **C 5** = width 5; the tooltips show the letters |
| **Draw after a tap** (setting) | On a touchpad: tap, then move soon after (0.5 s; adjustable), and the pen draws with no click held; resting the finger, a tap or a click ends the stroke (after 0.3 s of rest; adjustable). Off by default (Settings → Tools); needs tap-to-click on in the system |
| **Pencil** (Shift+P) | A grey, 70 % opaque pen stroke 1–8 px wide (soft 6B, HB, hard 2H or very hard 4H lead), drawn as graphite (see below). xnotes has no pencil: on the phone it is a translucent grey pen line. Every such pen stroke from the phone is drawn as pencil too (see below) |
| **Highlighter** (Shift+H) | Yellow, lime, turquoise, pink, orange, blue or red at 35 % strength; widths 8, 16, 24, 36 px. In its colour menu a digit counts in tens and comes first: **C 1 R** = width 10 in red, **C 2 G** = width 20 in green; the menu closes once it has both |
| **Eraser** (E; hold **Shift+E** to erase only while it is held, then the tool before comes back) | The stroke eraser, as on the phone: wipe over ink and every stroke, shape or tape the circle touches goes whole. Pictures, text boxes and locked items stay. One wipe is one Undo step |
| **Lasso** (S) | Draw a loop: everything it touches or goes round is selected, like in xnotes (locked items stay out, grouped items come along) |
| **Text** (T) | Click into the page to type into the note's **flow** (its rich text, as on the phone): the caret goes where you click, also into empty space: past a line's end, into an empty line or below the text, and what you type starts there (OneCoat adds the empty lines, indent and spaces it takes, like writing anywhere in a text box; Enter starts the next line with the line's own indent and leading spaces, Shift+Enter right below the caret; a click into a line's indent or between tabs writes there too). Arrows, Ctrl+arrows, Home/End, Shift to select (or drag, double-click a word, triple-click a line); drag the selected text to move it (Ctrl: copy), also into empty space, Tab / Shift+Tab indent, Enter, Backspace, Ctrl+B/I, Ctrl+Shift+U (underline; with nothing selected they format the part of the line around the caret, up to a tab or a wide space — Settings, Text, to turn that off), Ctrl+1/2/3 (heading 1, 2, 3; again: body text), Ctrl+. and Ctrl+/ (bullet or numbered list; again: plain lines), Ctrl+U (delete back to the line's leading white space; again: to its start), Ctrl+K (delete to its end), Ctrl+Backspace or Alt+Backspace (a word back), Ctrl+C/X/V, Ctrl+A; Escape ends. **Right-click** for bold, italic, underline, strikethrough, code, colour, highlight, size, font, headings, lists, checkboxes, alignment and quotes. Undo takes back a word at a time. A click into an existing text box changes that box. On a canvas (no flow) there is nothing to type into |
| **Picture…** (I) | Inserts PNG, JPEG or WebP; so does dropping a picture file. Pictures are stored as PNG, as xnotes does |
| **New page** (Shift+I) | An empty page after the one in view, the same size and paper |
| **Delete page** (Shift+D) | Deletes the page in view; Undo brings it back. A note keeps at least one page |
| **Export as PDF** (Ctrl+E; File menu; right-click a note) | Writes the note to `Downloads/<name>.pdf`, as xnotes does: ink as vector paths, typed text as real text you can select, copy and search. Pencil is a plain grey line there (take a screenshot to keep the grain). An imported PDF page and a template are 300 dpi pictures; the PDF page's text stays selectable |
| **+ Add note** (Ctrl+N; **A** or **%** in the notes list) | A new note of the kind chosen in Settings → Notes → *New notes are* (default: one empty **A4 upright** page, opened zoomed in so it fills the width; also A4 landscape or canvas) in the folder chosen, its name ready to be typed; pages added to it are of its size too. A new canvas is white without a pattern and opens at 125 %. The notes list is 2.8 in wide; drag its right edge or use Settings → Notes → *Width of the notes list*, and it keeps that width. Right-click it for an **A4 landscape** or **A4 upright** note, a **canvas** (no typed text) or to **import a PDF** (a page per PDF page, as xnotes imports one); dropping a PDF onto the window imports it too. Where the desktop has no file dialog, a built-in one opens |
| **+ Add folder** (Ctrl+Shift+N) | A new folder in the vault (never inside another folder), its name ready to be typed. Subfolders made by other apps show indented, their colour mark tilted 30° and in the colour of the folder above |
| Drag the selection | Moves it |
| Drag a picture's corner | Resizes it, keeping its shape (hold Shift to stretch). The pointer shows resize arrows over a selected picture's corner, a move cross over the selection |
| Drag a picture's edge handle | Stretches it one way: the middle of the top or bottom edge changes only the height, the middle of the left or right edge only the width |
| Right-click a picture (or a selection) | Copy (Ctrl+C), Cut (Ctrl+X), Delete. A copied picture also goes to the system clipboard as a picture, so other programs can paste it |
| Ctrl+C / Ctrl+X a selection, then Ctrl+V | Strokes, shapes, pictures and text boxes paste onto the page under the pointer (else the middle of the view), on any page of any note, also the other note side by side; centred where you point and kept on the page, selected so you can drag them into place. A pasted group stays a group of its own |
| Drag a selection onto another page | It moves there (Ctrl held when you let go: a copy); with two notes side by side, drag it into the other note. Each note undoes its own part |
| Delete / Backspace | Deletes the selection |
| Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z | Undo, redo (changes in the note, and deleting notes or folders) |
| Ctrl+V | Pastes a picture (or a copied picture file) under the pointer, or text as a new text box |
| Double-click a note or folder, or right-click → Rename…, or F2 | Renames it. A folder keeps its colour |
| Double-click the title above the note | Renames the note right there (Enter keeps it, Escape leaves it) |
| Click a note in the notes list | Picks it (darker grey) and shows it. **Ctrl+click** adds or removes notes, **Shift+click** picks the run from the last click; **↑ ↓** move, **Shift+↑ ↓** or **Ctrl+↑ ↓** pick more; Ctrl+A picks all |
| Ctrl+C / Ctrl+X, then click a folder and Ctrl+V (or right-click → Paste) | Copies / moves the picked notes into that folder; a name already there gets " 2". The keys are the notes list's after a click in the lists, the note's after a click in the note. The clipboard holds the notes as `file://` lines, so notes copied in a file manager paste too |
| Right-click a folder → Colour | Gives the folder one of ten colours (its bar in the list), or none. Kept in the parent folder's `.xnote/colors.json`, as the xnotes app keeps it, so the phone shows it too |
| Right-click a note or folder → Delete, or Delete with notes picked | Moves it to the desktop's trash (`~/.local/share/Trash`) at once, without asking: **Ctrl+Z puts it back** (with its colour), Ctrl+Y deletes it again. A folder goes with every note in it. Ctrl+Z undoes whichever came last, the delete or the last change in the note; after a click in the lists it undoes the delete |

## Search

Ctrl+F or `/` opens the search bar. It finds the text in the note's text boxes and in the PDF
under it, ignoring case and line breaks. Enter and Shift+Enter go to the next and previous match,
and Escape closes the bar. Scanned PDF pages have no text to find.

The rail at the far left has the **books** (Ctrl+Shift+B), which show or hide the folder and note
lists, and the **magnifier** (Ctrl+Shift+F), which finds notes in the folder chosen and below: by
name, by the text in them, or by the text of their PDF. Every word typed must be found somewhere in
the note, in any case; name matches come first. Clicking a result opens the note with its matches
marked. Each note is read once into an index kept in `~/.cache/onecoat/search-index.json` and read
again only when the file changes, so searching is instant after the first time a folder is read
(the PDF text, the slow part, is extracted once per version of a file).

The buttons and the search speak German when Settings → Language is Deutsch.

## Settings

Ctrl+, opens the settings, sorted by topic (saving and undo, moving around, tools and drawing,
pages and pictures, typing and formatting, notes and folders, search, language and help,
debug): under each topic its settings, then its keyboard shortcuts (click one, press the new
keys; a key another action in the same mode had moves over to it). **Every shortcut can be
changed**, also Ctrl+O, Ctrl+Q, the zoom keys, Space, Home/End, Delete, Escape, the lists' keys,
Tab and Ctrl+U/K; a shortcut can be up to three presses one after the other (Ctrl+W H, C I W),
recorded until you pause. Only typed commands stay as they are: Alt alone, `:q` and `:qa`,
vim's counts and editing keys, and PageDown/PageUp and the arrows. The search field at the top finds any of
them, in English or German, by name, topic or default keys. **Ctrl+P** (File → Search
settings…) finds them from anywhere: type, pick with the arrows, Enter switches a setting on or
off, or opens the settings window at it (a shortcut waits for its new keys right away). They
are kept in `~/.config/onecoat/settings.json`. Right-clicking **Live · updated …** at the top
right turns smart sync on or off too.

What comes of exporting or importing settings and of printing the shortcuts is said in a box
at the bottom of the window. Export settings and Print shortcuts write into your Downloads
folder; Print shortcuts opens the sheet in your default web browser (Firefox opens the print
dialog by itself; in Chrome press Ctrl+P). Every file dialog starts in your home folder.
OneCoat runs on Linux; [platforms.md](platforms.md) lists what macOS and Windows would need.

**Usage metrics** (on by default; Settings → Usage metrics turns them off; the Rentner
profile's shortcut reminders need them) count how often each OneCoat feature is used and on which day last: bold, full screen,
new note and so on, never keys, mouse positions or text. They stay in
`~/.config/onecoat/metrics.json` on this computer. In debug mode, "Show as a chart…" under the
setting shows them as bars (most used first, same counts on one bar, never-used ones in orange
if wanted), exports them to Downloads or resets them.

## Keys and focus

Tab belongs to OneCoat, not to the window's buttons: while typing in the flow it indents, and
it never moves the keyboard focus to a menu (only inside a text field, such as the settings or a
rename, does Tab go to the next field). Tapping **Alt** alone focuses the File menu; Enter or
Space opens it, the arrows move through it.

## Sharing a vault

The purple **Share** button at the top right opens "Share this vault". OneCoat shares nothing
itself: a vault is a folder, so it is shared like any folder in Nextcloud. The window lists the
steps (with the vault's folder name), shows two of Nextcloud's screenshots, and links to
Nextcloud's sharing guide and to a video tutorial on YouTube. The links live in `src/share.rs`:
set `VIDEO` to the video's address once it is up (until then the window says "coming soon").
The screenshots are from the Nextcloud User Manual, CC BY 3.0; see `assets/nextcloud/CREDITS.md`.

## Help

**F1** (File → Help: ask a question…) opens a small field in the middle of the window: "Type
your question:". Ask in your own words, in English or German ("How to insert a PDF", "Seite
löschen", "fulscreen" with a typo); the answers below say what is not possible and which
shortcut does it, or that none does. Pick one (click or Enter) and OneCoat shows the way: a
drawn pointer moves to each button and clicks it, a second a click (two for the Rentner profile), a drawn mouse beside it
lighting the left or right button it presses; the last button is lit yellow for two seconds (four for the
Rentner) and not pressed, and what was opened closes again. Your mouse is not moved; Escape stops it.
File → Help pages has the short pages on getting around, the tools, writing and saving.

No language model is involved: `src/howto.rs` holds the answers. Every setting and every
shortcut is an answer of its own, made from the settings list (`src/settingslist.rs`), so a
new setting is answered at once and a changed shortcut shows its new keys. Things done through
buttons and menus are written there by hand.

**Adding a how-to:** add a line to `WRITTEN` in `src/howto.rs`: its id, the title in English
and German, more words people may use, what is not possible (English, German), the shortcut
action if one does it, and the clicks, e.g. `"R notes.add > L add.import_pdf"` (`L` left,
`R` right click; the last one is only shown). A new button name goes into `TARGETS` and is
marked where the button is drawn: `helpui::mark("name", ui.button(…))`. Then add the question
someone would ask to `tests/howto.rs`. The tests check that every name is known and marked.

## Editing rules of the flow

What makes the flow feel like writing anywhere (click into empty space, Enter keeping the column,
formatting the part of a line, the line keys, dragging text) follows rules kept together in
`src/flowrules.rs`, each a value that can be changed, with a table there of every rule, its
default and its INTENTIONS entry. The ones worth turning off are settings (Settings → Text).

Folders are sorted by dragging them up or down the folder list (never into another folder);
the order is kept in `.onecoat/note-display-order.json`. A subfolder (made by another client)
moves to the vault's top level with right-click → "Move to the vault's top level". New folders
take OneNote's section colours in turn.

## Saving and syncing

**Smart sync** (the default) saves about a second after the last change, and when you switch notes
or close the window. When the file changes on disk (the phone synced the same note), the two
versions are merged item by item, the way `sync_concept.md` describes:

* Changes to different items, pages, pictures or words of a text box all combine.
* An item both sides changed differently is kept **twice**, theirs (blue) just above yours
  (orange). A panel on the right lets you keep yours, theirs or both, while you go on editing.
* **Undo the merge** (the bar above the page) puts your version back and saves theirs next to
  it as "Name (other device).xnote".
* Conflict copies sync clients leave next to a note ("… (conflicted copy …)", Syncthing's
  `.sync-conflict-…`) are merged in and put away in the history.
* A note renamed on another device is found again by its content; one deleted there can be
  saved again from the bar above the page.
* **One note in two places**: moved (or renamed) on one device and edited on another before
  that one heard of the move, a note comes back twice. OneCoat merges the two into one and keeps
  it where the last move put it (an edit does not count, a move does); when both devices moved
  it to different places, the later move wins. The other file goes into the history. When it is
  not clear whether the two are one note or a copy made on purpose, a window asks ("Keep both"
  is remembered). A copy made with OneCoat gets its own "created" time, so it is never mistaken
  for one. Only with smart sync.

Every version the window reads or writes is kept for a while in
`~/.local/share/onecoat/history/` (everything from the last 15 minutes, then fewer the older they
get, up to 30 days and 200 MB). That history is what lets the merge tell "deleted there" from
"added here", even when a sync client brings back an old version.

**Manual saving** (smart sync off) writes only on Ctrl+S, over whatever the file holds; the version
it replaces goes into the history first. If the file changes while you have unsaved edits, a bar
offers **Save (overwrite theirs)** or **Reload (discard mine)**, and nothing is merged. Leaving a
note or closing the window with unsaved edits asks first.

To set up syncing between phone and PC, see the tutorial [setup-syncing.md](setup-syncing.md).
The sync logic lives on its own in `src/sync/` (see its README).

## Opening folders

**File → Open vault…** (Ctrl+O) opens your desktop's own folder dialog,
and **File → Open note…** (Ctrl+Shift+O) opens a single `.xnote`. You can
also drop a folder or a note onto the window.
Pick any folder with `.xnote` files in it (or in folders inside it) as the vault, and the window
switches to it and watches it from then on. View mode is read-only.

* **File → Browse folders…** is a built-in browser. It offers Home, your cloud
  folders (Nextcloud, Dropbox, …) and `/`, and shows how many notes each folder holds.
  It works everywhere, and it is what *Open vault* uses when no desktop dialog is
  available (no xdg-desktop-portal).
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

## Install it on Debian, Ubuntu and Pop!_OS

Supported: Debian 12 and newer, Ubuntu 24.04 and newer, Pop!_OS 24.04 and newer, on KDE Plasma
or GNOME. Each release comes with a `.deb`:

```bash
sudo apt install ./onecoat-viewer_X-1_amd64.deb
```

It installs `onecoat-viewer` with its fonts, icons and a menu entry. Remove it with
`sudo apt remove onecoat-viewer`.

## Tutorial: build OneCoat yourself

Every way starts in the unpacked release zip (or a checkout), in the `onecoat-viewer` folder.

**NixOS** (any Linux with Nix and flakes):

```bash
nix run .                 # build and start it
nix profile install .     # or keep it installed
```

On NixOS you can also add it to your configuration, see *Run it on NixOS* at the top.

**Debian, Ubuntu, Pop!_OS** (and other Debian-based systems):

```bash
make deps                 # apt packages and Rust via rustup (asks for sudo)
. ~/.cargo/env            # only once, right after rustup was installed
make                      # build (a few minutes)
make install              # install into ~/.local
onecoat-viewer
```

**Arch, Manjaro, EndeavourOS** (and other Arch-based systems; not tested on every release,
errors are fixed on demand):

```bash
make deps                 # pacman packages, including Arch's own rust
make
make install
onecoat-viewer
```

`make install` puts the program in `~/.local/bin`, the fonts and icons in
`~/.local/share/onecoat-viewer` and a menu entry in `~/.local/share/applications`. If your shell
doesn't find `onecoat-viewer`, log out and in again, or add `~/.local/bin` to `PATH`. For all
users: `make && sudo make install PREFIX=/usr/local`. `make uninstall` (with the same `PREFIX`) removes
it again, and `make test` runs the tests.

**Build the .deb** (needs Docker; builds in Debian 12, so it runs on all the systems above):
`tools/deb/build.sh` writes `dist/onecoat-viewer_VERSION-1_amd64.deb`, and
`tools/deb/test.sh dist/….deb` installs and starts it in Debian 12, Debian 13 and Ubuntu 24.04.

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
* Text boxes, shapes (the shape types that xnotes stores only as `points` draw as their outline), images, tape, page rulings (lines, dots, grid) with page colours, and the xtemplate page templates and covers a note carries (painted on a thread of their own, see `src/template.rs`).
* **Not yet:**
  * PDF backgrounds (annotated PDFs show the ink only)
  * typed text from `flow.xml`
  * audio
  * neon and dashed ink styles (shown as plain ink)
  * the speed pen's width rule and the calligraphy nib's head rules (both draw, slightly simplified)
  * anti-aliased ink edges, so very thin ink such as a taper's last stretch can look dotted

## Fonts

`fonts/` holds the phone's 19 font families (Roboto, Inter, Lato, Lora, Fira Code, …), one
folder each with its licence. The flow text (a note's rich text) is measured and drawn with
them, so lines break where they break on the phone. OneCoat looks for them in
`$ONECOAT_FONTS`, then `fonts/` next to the program, `../share/onecoat-viewer/fonts/` from it
(the Nix package and the .deb), `~/.local/share/onecoat-viewer/fonts/`, and this folder's `fonts/`. The tests
measure with them too, so a build from the zip (`nix run .`) has everything it needs.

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
| `src/clip.rs` | copy, cut, paste and drag of items across pages and notes |
| `src/editor.rs` | what gestures turn into: moving, deleting, inserting pictures, pasting |
| `src/files.rs` | renaming notes and folders |
| `src/app.rs` | the egui window |

The format is described in `../docs/xnote-format/`. The earlier, larger OneCoat
project (editor, Electron UI, specs) is kept in git under the tag `onecoat-0.2.0`
and the `onecoat` branch.

## License

GPL-3.0-or-later. See `LICENSE`.

The settings window's **About** tab shows the version, what is new in it (from `CHANGES.md`,
which each release adds to) and these licences, with the full texts.

OneCoat contains works by others under their own licenses, all of which may be combined into a
GPL-3.0 program. Their notices and license texts are in `THIRD-PARTY-NOTICES.txt`, which ships
with the source, the zip and the Nix package (`share/doc/onecoat-viewer/`):

* Much of the code is ported from the xnotes app
  ([shardulvs/xnotes-android](https://github.com/shardulvs/xnotes-android)), MIT License,
  Copyright (c) 2026 Shardul Vikram Singh. Each ported file says so in its header. The sample
  notes come from the same repository.
* The toolbar icons' outlines come from Lucide (ISC) and Feather (MIT).
* The fonts egui puts in the program: Ubuntu-Light (Ubuntu Font Licence 1.0), Noto Emoji
  (SIL OFL 1.1), Hack and emoji-icon-font (MIT).
* The 239 Rust crates linked into it: MIT, Apache-2.0, BSD, ISC, Zlib, BSL-1.0, CC0 and
  Unicode-3.0 licenses.
* The pencil grain is cut from the owner's own photo (`tools/pencil_grain.py`).

After changing dependencies, run `python3 tools/third_party_notices.py` to regenerate the
notices. `LICENSE_AUDIT.md` has the full audit and a diagram.
