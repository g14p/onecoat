# Glossary

The words used when talking about OneCoat, so requests mean the same thing to everyone. When a
word is used differently from what is written here, the conversation stops to say so, and this file
is updated.

| Term | Means | Not to be confused with |
|---|---|---|
| **OneCoat** | This desktop app (`onecoat-viewer`): views and edits the xnotes app's files. | **xnotes**: the Android app that writes the same files. |
| **OneCoat vault** / **vault** | **The folder opened in OneCoat** (File → Open vault): the Nextcloud-synced folder that all the xnotes files live in. OneNote: the *notebook*. Formerly called library / loaded folder. | A *folder* in the vault. |
| **folder** | A folder **directly in the vault**, shown in the **folders list** (left) with an upright colour mark. OneNote: a *section*. The UI says "folder" ("+ Add folder"), and a new folder always goes directly into the vault. | The *vault* itself; a *subfolder*. |
| **subfolder** | A folder **inside a folder** of the vault (Dec 7: the owner's word for it). OneCoat never makes one; other clients may. Shown indented, with its colour mark tilted 30° and in the colour of the folder above it (it cannot have a colour of its own). Until Dec 7 "subfolder" was another word for *folder*. | A *folder* (directly in the vault). |
| **section** | Another word for a **folder** (OneNote's name for it). | A *page* or a *note*. |
| **colour mark** | The coloured bar before a folder's name in the folders list: upright for a folder, tilted 30° and indented for a subfolder. | |
| **Quick notes** | The top row of the folders list: the notes lying **directly in the vault**, outside every folder (as OneNote's *Quick Notes*). Shown when there are such notes, or no folders. | |
| **folders list** | The left list: Quick notes and the folders. | |
| **notes list** / **notes tab** | The middle list: the notes of the folder chosen. The owner calls it the *notes tab*. | The *pages* of a note. |
| **content** / **content tab** | The right part of the window, showing the note: its **title**, date and pages. The owner calls it the *content tab*. | |
| **title** | A note's name: its file name without `.xnote`/`.xcanvas`. Shown in the notes list **and** above the content; renamed in either place (double-click). | A text box's text. |
| **picked notes** | The notes selected in the notes list (darker grey): one by a click, several with Ctrl/Shift. Copy, cut, paste and delete act on them. | The *selection* on a page (items). |
| **selection** | The items selected on a page (Hand click, Lasso), drawn in a dashed box. | *Picked notes*. |
| **note** | One file in a folder (or directly in the vault): an `.xnote` (with pages) or an `.xcanvas` (a canvas). Shown in the notes list. OneNote calls it a *page*. | A *page* of a note. |
| **pen tools** / **drawing tools** | The pen, the pencil and the highlighter: the three big upright icons in the Draw ribbon, shaded in 3D with black outlines. The one in use sits lower and has just drawn a little stroke in its colour (INTENTIONS 114, 117). | The *other tools*: hand, lasso, text, eraser. |
| **pen** / **speed fountain pen** | Draw tool (P): an xnotes `pen` stroke, thinner where written fast (xnotes' Speed pen). Its icon: a white pen with a band and tip in its colour. | The *pen tools* as a group. |
| **pencil** | Draw tool: a grey, 70 % opaque `pen` stroke 1–8 px wide (xnotes has no pencil tool). Every pen stroke that is greyish (saturation < 30 %, channels close), 50–90 % opaque and 1–8 px wide is **drawn as pencil**: graphite, its grain copied from the owner's own photo of pencil on paper, darker the harder it is pressed. | |
| **wet stroke** | The stroke still being drawn: the pen or pencil is down and the stroke is not yet put into the note. A wet pencil stroke is built as graphite on its own thread while you draw; if a stroke is very long it is built a bit coarser (at most 3 million pixels) until it is put down. ("Wet" as in wet ink.) | A **put-down** stroke: finished, saved in the note, built at full detail. |
| **tooth** | The paper's surface roughness: tiny hills and valleys (on ordinary paper about 0.1–0.3 mm apart, a few thousandths of a mm high). A pencil's lead scrapes off on the hilltops, so graphite lands on them first. "Toothy" paper is rough; smooth paper takes little graphite. In OneCoat: the paper's **height field**. | |
| **fibres** | Paper is a felt of plant (cellulose) fibres, each about 0.02–0.04 mm wide and 1–3 mm long, pressed flat. Some stick up a little as ridges. They catch graphite even just beyond a line's edge, which makes a pencil edge look hairy. | |
| **height field** | A map that gives, for every point of the paper, how high its surface is there (a landscape in miniature). OneCoat's is in `src/tooth.rs`: the tooth plus the fibres. | |
| **self-affine (fractal) roughness** | A surface that looks alike at every magnification: zoom in and you find smaller hills on the hills, each size a fixed share lower (here 2^−0.7 ≈ 0.62 per halving). Measured paper surfaces are like this. | |
| **load** | How hard the lead presses on the paper (the pen's pressure, as a share of full). | |
| **reach** | How deep into the paper's landscape the lead touches at a given load. Light: only hilltops. Hard: valleys too. | |
| **face (of a bump)** | One side of a hill in the tooth. The side facing the lead's motion is struck first and takes most graphite, so a pass in a new direction finds bare faces. | |
| **deposit** | Graphite that has worn off the lead and stays on the paper, counted as a thickness. Seen through, its darkness is 1 − e^(−thickness): layers add up, but each adds less. | |
| **Archard's law** | The basic law of wear: material worn off grows in proportion to the load and the distance rubbed. A 2026 study found pencil graphite follows it. | |
| **smear (third body)** | Crumbs of graphite dragged between lead and paper that get pushed into the valleys, more the harder you press. Part of why a hard-pressed line is even. | |
| **sheen** | The silvery shine of graphite that was pressed flat (burnished); it looks a little lighter. | **glints**: the look model's bright flecks. |
| **specular highlight** | A tiny mirror-like glint: graphite pressed flat on a paper peak reflects the light. In OneCoat it appears only under hard pressure, on peak sides facing the top left. | **sheen** (same thing in the code). |
| **valley shadow** | Fake shading of the paper's valleys under a pencil line, as if light fell low from the top left: slopes facing away and deep valleys are darker. | **dent**: the whole line pressed into the paper. |
| **blend** | Mixing the deposit model and the look model: each pixel is w × deposit + (1 − w) × look. | |
| **tilt / hand / lean** | A pencil is held tilted towards the hand, so its lead wears a flat on one side. Away from the hand that flat leaves a **crisp edge**; on the hand's side the rounded flank leaves a **frayed (ausgefranst) edge**. `hand` says where the hand is seen from the tip (225° = up-left, a left-hander's hold from the top left); `lean` how strongly it shows. | |
| **width with pressure** | A pencil line widens the harder it is pressed: lightly only the lead's tip touches, pressed hard its cone sinks into the paper. In OneCoat 0.45 → 1.2 of the stroke's half width (`thin`, `thick`, `width_power`). | |
| **look model / deposit model** | Two ways OneCoat draws pencil. Look model: tuned layers of noise and photo grain that look right. Deposit model: the physics, with paper as a height field, a lead that wears onto it by load and direction, and passes that add up (see PENCIL_MODEL.md). | |
| **highlighter** | Draw tool: an xnotes `highlighter` stroke, 35 % strong. | |
| **eraser** / **stroke eraser** | Tool: removes whole strokes, shapes and tape its circle touches, as on the phone. Not a pen tool. | Deleting a selection. |
| **hand** | Tool: drags the page to move around; the default tool. | The *lasso*, which selects. |
| **lasso** | Tool: draws a loop and selects the strokes and pictures inside it. | The *hand*. |
| **text tool** | Tool: a click puts the caret there to type. | A *text box*. |
| **stroke eraser** | Tool: removes whole every stroke, shape or tape its circle touches (the phone's "stroke" erase mode); pictures and text boxes stay. | eraser |
| **top bar** | The two rows above everything: the **tab row** (File, Draw, Insert, View, sync status) and the **ribbon** under it. | toolbar |
| **ribbon** | The row of icon buttons of the tab chosen (OneNote's word). Undo and Redo lead it. | |
| **page** | One page **inside** an `.xnote` file (the A4 sheets stacked one under another). When "page" seems to mean a whole note (the OneNote sense), Claude asks or points it out. | A *note* (the whole file). |
| **canvas** | An `.xcanvas` note: one endless area with no pages, growing in every direction as you draw past its edges. Holds no typed text. Made from the right-click menu of **+ Add note**. | A *page*. |
| **paged note** | An `.xnote`: a note made of pages (blank, or one per page of an imported PDF). What **+ Add note** makes: one A4 upright page. | |
| **PDF note** | A paged note made by importing a PDF: a page per PDF page, the PDF kept inside the note. | The PDF file itself. |
| **template** | An `.xtemplate`: a custom page background (planner layout, cover) carried inside a note. xnotes' other kind of background besides the *pattern*. | The built-in *patterns* (lines, dots, grid). |
| **pattern** | xnotes' name for a **ruled background** of a page or canvas: `none`, `lines`, `dots` or `grid` (xnotes' UI: "Pattern", with "Pattern colour"; in the file `"pattern"`, `"pattern_color"`, `"spacing"`). The colour under it is the **paper colour** (`page_color` in an .xnote, `paper_color` on a canvas). A new canvas in OneCoat has the pattern `none` on white paper (Dec 9). | A *template* (a custom background); a tape's pattern. |
| **default note kind** | What a new note is: A4 upright (default since 0.38), A4 landscape or Canvas, chosen in Settings → Notes. Made by "+ Add note", Ctrl+N, and A or % in the notes list. | |
| **notes width** | The width of the notes list, a setting (2.8 inches by default), changed by its slider or by dragging the list's right edge; nothing else changes it. | |
| **colour menu** | The menu of a drawing tool's colour button (beside the tool): colours and widths. Opened and closed by the button or **C**; inside it a letter picks a colour and a digit the width (C R 3 = red, width 3). The highlighter's counts in tens, size first: C 1 R = width 10, red. | The pen tool's button itself. |
| **Speed fountain pen** | OneCoat's pen (P): writes xnotes' Speed pen strokes (tool `speed`), thinner where the hand moves fast; each sample keeps its time (ms) and its width. Its **thinning**, **smoothing** and **top speed** (xnotes' sliders, 0 to 100; defaults strength 0.8, smoothing 0.25, top speed 0.6 dp/ms) and width are set in its menu (C) or the settings, and kept in settings.json under `speed_pen`. | xnotes' plain Pen (`pen`), Calligraphy (width from the direction of travel, not speed). |
| **Very hard (4H)** | The pencil's lightest lead, 9a9a9a, after Soft (6B), Medium (HB) and Hard (2H). | — |
| **Draw after a tap** | The setting under which a tap on the touchpad, then a move, draws without a click held; the stroke ends when the pointer rests. | The system's tap-and-drag (a held click made from a tap). |
| **About tab** | The settings window's second tab: the version, what is new in it (from `CHANGES.md`) and the licences. | — |
| **PDF export** | Ctrl+E / File → Export as PDF…: the note as a PDF in Downloads, as xnotes makes one: ink as vector paths, typed text as selectable text; pencil without its grain. | Importing a PDF (a PDF made into a note). |
| **item** | One thing on a page or canvas: a stroke, text box, picture, shape, tape. | |
| **Share button** | The purple button at the far right of the top bar. It opens the Share window, which explains how to share the vault's folder through Nextcloud (OneCoat shares nothing itself). | OneNote's Share, which sends invitations |
| **handle** | One of the eight small white squares on a picture selected alone: the four corners resize it (keeping its shape unless Shift is held), the middles of the four edges stretch it one way (only wider or only taller). | |
| **rail** | The narrow bar at the far left with the book icon (show/hide the lists) and the magnifier (find notes). | |
| **finder** | The magnifier's search: notes in the chosen folder (or the whole vault) by name, text, or PDF text. | **search** (Ctrl+F / `/`): inside the open note. |
| **Live / smart sync** | Saving each change at once and merging changes another device made to the same file. | **manual saving**: Ctrl+S only. |
| **conflict copy** | A copy a sync client (Nextcloud, Syncthing, …) made when two devices changed a note; OneCoat merges it. | |
| **input log** | The debug recording of touchpad, wheel and view events (Settings → Debug). | |
| **debug build** | The program compiled quickly without optimizing (Cargo's `dev` profile): `cargo run`, `cargo test`, `nix run .#debug`. Runs slower. | **release build**: optimized, what `nix run .` builds. |
| **pages ahead** | The pages of the open note's PDF rendered while you rest on one: the 100 nearest low-res first, then sharp: the next 10, then 3 back, then the rest outward, as far as half the PDF memory holds. |
| **low-res render** | A quick render of a PDF page a quarter as wide, shown until the sharp one is there. | **preloading** (other notes' first pages) |
| **preloading** | Rendering the first pages of notes before they are clicked (4 pages of each note in the folder shown; 1 page of every note when a vault is opened). | **kept notes**: notes already opened, held as they were. |
| **kept notes** | The last 8 notes opened, held in memory so going back to one is instant. | |
| **request / accepted change** | The two parts of every entry in INTENTIONS.md: what the owner asked, and the change the owner accepted, with concrete values. A change not tried yet is marked "awaiting the owner's test". | |
| **GPU / graphics card** | The chip that draws the window. "Use GPU for strokes" (Settings) has it draw pencil strokes too; off by default. | The **processor** (CPU), which draws them otherwise. |
| **shader** | A small program the graphics card runs once per pixel. OneCoat's pencil shader repeats the processor's pencil steps. | |
| **plan** (of a pencil stroke) | What is worked out once per stroke before its pixels are drawn: its centre line's segments, its image's size and place, the look's numbers. The processor or the card then draws the pixels from it. | |
| **fallback** | When the card cannot draw a stroke, OneCoat draws it on the processor instead, for the rest of the session, without crashing. | |
| **crossing darkening** | How much darker a pencil line gets where it crosses itself (two passes of the lead). Since Dec 5: 30 % less than in 0.18.0 (`cross` in pencil.rs). | Two different strokes overlapping (their images laid over each other). |
| **compositing** | Laying the images of several strokes over each other into one picture. For overlapping pencil strokes OneCoat does it on the processor, whoever drew the strokes, so overlaps darken 30 % less and the page looks the same with "Use GPU for strokes" on or off. | |
| **cluster** | Pencil strokes of one run whose images overlap, directly or through others: drawn as one composited image. | |
| **run** (of pencil strokes) | Pencil strokes of a page drawn directly one after another, with nothing else between them: they are composited together. | |
| **fonts folder** | `fonts/`: the phone's 19 font families as files, one folder each with its licence. The flow text is measured and drawn with them. Shipped in the zip, installed by Nix and Docker. | egui's built-in font, used for the menus and text boxes. |
| **flow** | A note's rich text (`flow.xml` in the note): paragraphs with bold, italic, colours, sizes, fonts, headings, lists, tables and more, running across the pages past a cover as on the phone. | **text box**: a separate box of plain text placed on a page. |
| **caret** | The blinking mark in the flow where typed text goes; a **selection** is the text between the caret and where Shift-click or a drag began (shaded). | the mouse pointer. |
| **writing anywhere** | A click with the Text tool into empty space of the flow puts the caret there; typing fills the gap with empty lines, paragraph indent (48 px steps) and spaces; Enter then keeps the line's indent and spaces, Shift+Enter starts below the caret. | A text box, placed freely on a page. |
| **part of a line** | Text of one line of the flow between tabs or wide spaces (two or more spaces, as writing anywhere leaves between things written side by side). A formatting shortcut with nothing selected takes the part around the caret. | A **selection**, which is always formatted as it is. |
| **editing rules** | The rules of typing into the flow (writing anywhere, Enter keeping the column, parts of a line, line keys, dragging text), kept together in `src/flowrules.rs`, each changeable; some are settings. | |
| **help** | The window F1 opens: short pages on using OneCoat (`src/help.rs`). | The README, for whoever builds or runs it. |
| **sample** (of a stroke) | One pointer position the stroke was drawn through. Every one is kept; between samples far apart the stroke is curved. | A **point** of the saved stroke, which also holds the curve's points between samples. |
| **fitted page** | A page shown whole and centred in the window, as J / K show it (zoomed to fit, 12 points of room). | Ctrl+0, which only sets the zoom back to 100 %. |
| **customize mode** | "Neu hier" tab → Einrichten…: OneCoat makes a practice note, asks who you are, sets the shortcuts for that profile and walks through its steps (with Zurück on every step). Decided in `profile.md`. | The settings window (Ctrl+,), where each shortcut is set by hand. |
| **profile** | Who uses OneCoat, as the customize mode found out: Rentner, Winlover or Developer (more can be added, see `profile.md`). Stored as `profile` in settings.json. | |
| **Rentner** | The profile for someone who avoids computers ("Ich vermeide Computer"). Mascot: a farmer. Learns shortcuts from the keys they press in a tutorial, gets them printed and is reminded of them. The name is only used in the docs. | |
| **Winlover** | The profile for someone at home in Windows software. Mascot: a knight with a shield in the Windows colours. Gets OneNote's shortcuts. | |
| **Developer** | The profile for someone who programs and likes Linux. Mascot: a knight with a green and blue "N" on his shield, riding a penguin. Gets vim keys while typing and on the page. | |
| **vim keys** (while typing) | Setting "Vim keys while typing": in the flow and in text boxes, Escape goes to **normal mode** (block caret) where vim's commands work (`5jdd`, `ciw` …); `src/vimkeys.rs`. No Neovim runs. | **Vim keys on the page**: h l, J K page by page and / when not typing (setting "Vim keys on the page"). |
| **mascot** | The picture a profile is shown with in the customize mode (`src/mascot.rs`). | |
| **practice note** | "OneCoat Übung": the note the customize mode makes. Four pages, the third empty, headings, lists and a bold word still to be formatted, two pictures. | |
| **learnt shortcut** | A shortcut the Rentner tutorial took from the combination pressed: Ctrl or Alt with a key, or a function key, not one needed for writing or one everyone expects (copy, undo …). | A default shortcut. |
| **shortcut log** | `usage.json` beside settings.json: when each shortcut was learnt and last recalled. How often and when it was used comes from the **usage metrics**. A learnt shortcut not used for a while is recalled (after 1 day, then 2, 4 … up to 32 days the more it is used). | |
| **usage metrics** | Setting "Usage metrics" (off by default, on for the Rentner): how often each **event** was used and on which day last, in `metrics.json` beside settings.json; shown as a bar chart in debug mode, exportable to Downloads. | The **input log**, which records the touchpad's raw events while started. |
| **event** (usage metrics) | One thing OneCoat does for you, by its shortcut or a button or menu: bold, full screen, new note … Its id ("bold", "new_note") is what metrics.json counts. | A key press or a mouse movement, never counted. |
| **shortcut sheet** | The PDF "Shortcuts ausdrucken" writes and opens to print. | |
| **display order** | The order of the notes list once notes were dragged (Settings → "Sort notes by dragging"), kept in `.onecoat/note-display-order.json` at the vault's top. Without it: the order notes were made in. | The notes themselves, which never hold it. |
| **sort button** | The icon right of "Add note": alphabetical, date created, or custom order (the display order), per folder, kept under "sort" in the display-order file. Dragging a note switches to custom order. | The settings switch "Sort notes by dragging", which allows dragging at all. |
| **icon folder** | `onecoat-viewer/icons/`: every icon as an SVG file artists can change; missing ones are written on start, none are overwritten. | Fonts (`fonts/`), app icon (`assets/`). |
| **subnote** | A note indented under the note above it in the notes list (Tab, Shift+Tab, right-click → Make subnote); its **parent** is the first note above with a lower level. Up to two levels. Only a matter of the list: the files stay side by side. | A subfolder. |
| **`.onecoat` folder** | The hidden folder at the vault's top where OneCoat keeps what is about showing the vault (now only the display order), never anything of the notes. | settings.json, which is per computer, not per vault. |
| **how-to** | An answer of the help (F1): a title, what is not possible, its shortcut or none, and the clicks that show the way (`src/howto.rs`). Written by hand for buttons and menus; made from the settings list for every setting and shortcut. | A help page (File → Help pages), which is text to read. |
| **walk** (of the help) | The help showing a how-to's way: a drawn pointer and mouse click through the buttons in OneCoat's window, the last one lit yellow, then what it opened closes. | The real mouse, which is never moved. |
| **mark** (of a button) | The name a button is drawn under (`helpui::mark`), so a how-to can name it. | |
| **palette** | Ctrl+P: a search field over every setting and shortcut, and the **command line**: Enter switches a setting, opens it in the settings window, or runs the command (`src/app/settingsui.rs`). | The search in notes (Ctrl+F) and in the vault (the magnifier). |
| **notice** | The box at the bottom of the window that says what came of something asked for (a file exported, the shortcuts printed), shown whatever the debug setting, for 15 s. | The status line, which only debug mode shows. |
| **topic** (of a setting) | The group a setting or shortcut is listed under in the settings window (`src/settingslist.rs`). | |
| **twin** | One note that came back in two places: moved on one device, edited on another before that one heard of the move. Told by the same manifest `created` and this machine's history; merged into one where the last move put it (`src/sync/twins.rs`). | A **copy** made on purpose, which OneCoat gives its own `created` time; a conflict copy a sync client leaves next to a note. |
| **folder order** | The order of the folder list once a folder was dragged, kept beside the display order in `.onecoat/note-display-order.json` (`"folder_order"`). Without it: as the vault lists them. | Folders inside folders, which dragging never makes. |
| **pane** | One of the columns side by side in the window, fixed in place: the **folder pane** (the list of folders), the **notes pane** (the list of notes in the folder) and the **content pane** (the note itself, its pages). Ctrl+W h / l move the keyboard between them (with vim keys on the page). | A **window**; a tab of the ribbon (Draw, Insert …). |
| **folder pane** | The pane with the list of folders, at the left (once called the folder tab or folder list). | A folder in the vault. |
| **notes pane** | The pane with the list of the folder's notes, beside the folder pane (once called the notes tab or notes list). | A note's pages. |
| **content pane** | The pane that shows the note: its heading and its pages, where one draws and writes (once called the content tab or "the page" as a pane). It can hold two notes side by side. | A **page** of a note. |
| **navigation panes** | The folder pane and the notes pane together, a unit: shown or hidden together (the book icon in the rail, Ctrl+Shift+B, `:q` in either), hidden while two notes are side by side. | The **navigation mode** of the keys. |
| **window** (or **subwindow**) | Something floating over the panes that can be moved: the settings window, the help, the share window, the browser … It is not a pane. | A **pane**, which stays in place. |
| **ink follows text** | Strokes and shapes on a line of typed text (a circle round a word, an underline, a highlight) move with the line when typing in OneCoat moves it (INTENTIONS 122). | Ink beside the words, drawings, ink moved by edits on the phone. |
| **side by side** (split) | Two notes in the content pane at once (INTENTIONS 111): `v` in the notes pane, or right-click a note → Split vertical left. The note opened goes left; the one with the keys has a purple frame. Ctrl+W h / l move the keys between them, `:q` closes the one with the keys. | Two windows of OneCoat. |
| **split mark** | The small two-halved box at a note row's right end (INTENTIONS 118): `s` in the notes pane marks the note for the split view, first right, then left; the white half is its side. `v` opens the marked notes side by side. | A selection mark (`ms`). |
| **selection mark** | `ms` in the notes pane picks or unpicks the note under the cursor; Shift+J / K pick on downwards / upwards. | The split mark. |
| **page the other note** | Shift+J / Shift+K in the page while two notes are side by side: the other note turns its page, the keys stay. | Ctrl+W h / l (moves the keys). |
| **command line** | The palette when a command is typed into it: `:` opens it with the colon typed (with vim keys), Ctrl+P always. `:q` closes the pane the keys are in, `:qa` closes OneCoat; without vim keys the commands are found by name ("close", "quit"). | The search in notes (Ctrl+F). |
| **mode** (of the keyboard) | What the keys go to at a moment, one at a time (`src/modes.rs`): an **overlay** (a shortcut being set, the colour menu); **typing** (a field such as a rename or a search box, a text box, the note's text, or vim's normal mode in them); or **navigation** in one of the panes, nothing being typed. Navigation in the content pane is **paging mode**; in the folder or notes pane the list keys work. Each shortcut works in some modes (its scope: everywhere, panes, paging, lists, typing); the settings window lists the shortcuts by these modes. | A tool (pen, hand …), which is what the mouse does on the page. |
| **paging mode** | Navigation in the content pane: j k gg G and counts (4j, 5G) page the note, v p Shift+P … pick the tools, : opens the command line. | The navigation panes, where j k browse and v opens a note beside. |
| **glide** | The short animated scroll after a wheel notch (up to 200 ms) or a key (150 ms), on Firefox's curve; a new notch mid-glide keeps its speed (INTENTIONS 112). | *fling*: the coasting after touchpad fingers lift. |
| **zoom step** | One of Firefox's zoom levels (20 %…100 %, 110 %, 120 % … 500 %): Ctrl+wheel, Ctrl± and the zoom buttons move one step, at once. | *touchpad zoom*: pinch or Ctrl with two fingers, smooth, off unless switched on in the settings. |
| **navigation mode** | The keys are in one of the panes and nothing is typed: Ctrl+W h / l move between the panes (or the two notes side by side). | The **navigation panes**, which are two of the panes. |

## Tools used while building and testing OneCoat

| Term | Means | Not to be confused with |
|---|---|---|
| **xdotool** | A command-line program that types keys, clicks, moves the mouse and finds, moves or resizes windows on an X display. The live checks drive OneCoat (and Firefox, for comparison) with it, as a person would. | OneCoat's own keys; a test in `tests/`. |
| **Xvfb** | A virtual X display with no screen (display `:98` here): OneCoat and Firefox run in it during live checks. | A real monitor; Wayland. |
| **xwd** | Takes a screenshot of the X display; it is turned into a PNG to look at ("shot" in the harness). | OneCoat's own screenshot setting. |
| **live check** | OneCoat started on the test vault in Xvfb, driven with xdotool, and checked by screenshots. | The automated tests. |
| **cargo** | Rust's build tool: `cargo build`, `cargo test` (the automated tests), `cargo clippy` (the lint checks, kept clean). | The Nix build. |
| **the full suite** | Every test target, run twice before a release: as normal, and one at a time with `TMPDIR=/dev/shm/oc-tmp --test-threads=1`. | One test file run alone. |
| **Nix build** | The reproducible build of a release from its zip: `nix build .#debug` (debug) and `nix build .` (release), each running the tests again. | A cargo build in the working folder. |
| **release zip** | `dist/onecoat-viewer-X.zip`: the source of a release with its README "New in X", sent before the Nix builds start. | A pushed commit (nothing is pushed unless asked). |
| **Firefox harness** | Firefox 161 run in Xvfb on a test page that records its scroll position every frame into the window title, read with xdotool: the measure OneCoat's scrolling is compared with. | OneCoat's input log. |
| **input log** | Settings → Debug: every pointer, wheel, button and touch event OneCoat gets and what it made of it. | The Firefox harness. |
| **scratchpad** | The temporary folder of the work session where test homes, screenshots, release folders and logs live; not part of the project. | The vault; `dist/`. |
| **smart overflow stopping** | Enter on a full page removes blank lines below the caret on that page (lowest first) instead of pushing text on to the next page (INTENTIONS 123). | Typing other than Enter, pasting. |
| **autoindent** | Enter starts the new line with the line's own indent and leading spaces/tabs; Shift+Enter starts it below the caret (INTENTIONS 124). | The column a click started writing in (only Shift+Enter keeps a column). |
| **paragraph indent** | What the **Tab key** does in OneCoat and on the phone: the whole paragraph moves right by one step of 48 px (Shift+Tab: back one step), all its wrapped lines too. Stored as the paragraph's indent level in flow.xml, not as characters in its text, so it is the OneCoat counterpart of an editor's tab key. | A tab character. |
| **tab character** | A `\t` inside a paragraph's text (pasted in, or from other clients). xnotes draws it one space wide and OneCoat does the same, so it is no tab stop; a click next to one and typing turns it into a space (INTENTIONS 124). OneCoat never types one: the Tab key makes a paragraph indent. | Paragraph indent. |
| **Most Recent View / Most Recent Edit** | Two ordinary note bookmarks OneCoat keeps up to date: the page you last looked at when leaving the note, and the page of your last stroke (INTENTIONS 128). | User bookmarks. |
| **clip** | The items copied or cut (Ctrl+C / X): strokes, shapes, pictures with their bytes, text boxes; Ctrl+V pastes them on any page of any note (INTENTIONS 141). | The notes copied in the notes list. |
| **page marker** | A bookmark drawn as a stick-on marker standing on the top edge of the note's first page (its foot on the page, scrolling with it) (setting "Show bookmarks"): from the right the eye (Most Recent View), the pen (Most Recent Edit), the owner's own ones, a "+N" for those that do not fit, and + to make one; the row reaches no further left than the middle of the page. Bends on hover (0.18 s) and snaps back four times faster (INTENTIONS 142); a click goes to its page; the v on the + marker's foot folds them to their feet. Reduced copies (same width, as high as the gap) sit in every gap between pages, led by a small + that makes a marker for the page below (INTENTIONS 128). | Page numbers. |
| **foot** (of a page marker) | The part of a page marker that lies on the page, fainter than the rest; folded markers show only it. | |
| **shortcut sequence** | A shortcut of two or three presses one after the other, as Ctrl+W H or C I W; written with spaces between the presses. Any shortcut can be one. | A combination held together (Ctrl+Shift+O), which is one press. |
