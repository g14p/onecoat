# Glossary

The words used when talking about OneCoat, so requests mean the same thing to everyone. When a
word is used differently from what is written here, the conversation stops to say so, and this file
is updated.

| Term | Means | Not to be confused with |
|---|---|---|
| **OneCoat** | This desktop app (`onecoat-viewer`): views and edits the xnotes app's files. | **xnotes**: the Android app that writes the same files. |
| **folder** | **The folder opened in OneCoat** (File → Open folder), where all notes and subfolders are. OneNote: the *notebook*. Also called the **library** or **loaded folder**. | A *subfolder*. Saying "folder" for a subfolder is ambiguous; the owner says *subfolder*. |
| **subfolder** | A folder inside the opened folder, shown in the **subfolders list** (left). OneNote: a *section*. The UI says "subfolder" ("+ Add subfolder"). | The *folder* itself. |
| **section** | The OneNote word for a **subfolder**; the owner may use it the same way. | A *page* or a *note*. |
| **Quick notes** | The top row of the subfolders list: the notes lying **directly in the folder**, outside every subfolder (as OneNote's *Quick Notes*). Shown when there are such notes, or no subfolders. | |
| **subfolders list** | The left list: Quick notes and the subfolders. | |
| **notes list** / **notes tab** | The middle list: the notes of the subfolder chosen. The owner calls it the *notes tab*. | The *pages* of a note. |
| **content** / **content tab** | The right part of the window, showing the note: its **title**, date and pages. The owner calls it the *content tab*. | |
| **title** | A note's name: its file name without `.xnote`/`.xcanvas`. Shown in the notes list **and** above the content; renamed in either place (double-click). | A text box's text. |
| **picked notes** | The notes selected in the notes list (darker grey): one by a click, several with Ctrl/Shift. Copy, cut, paste and delete act on them. | The *selection* on a page (items). |
| **selection** | The items selected on a page (Hand click, Lasso), drawn in a dashed box. | *Picked notes*. |
| **note** | One file in a subfolder (or in the folder): an `.xnote` (with pages) or an `.xcanvas` (a canvas). Shown in the notes list. OneNote calls it a *page*. | A *page* of a note. |
| **pen** | Draw tool: an opaque xnotes `pen` stroke. | |
| **pencil** | Draw tool: a grey, 70 % opaque `pen` stroke 1–8 px wide (xnotes has no pencil tool). Every pen stroke that is greyish (saturation < 30 %, channels close), 50–90 % opaque and 1–8 px wide is **drawn as pencil**, with a grain. | |
| **highlighter** | Draw tool: an xnotes `highlighter` stroke, 35 % strong. | |
| **page** | One page **inside** an `.xnote` file (the A4 sheets stacked one under another). When "page" seems to mean a whole note (the OneNote sense), Claude asks or points it out. | A *note* (the whole file). |
| **canvas** | An `.xcanvas` note: one endless area with no pages, growing in every direction as you draw past its edges. Holds no typed text. Made from the right-click menu of **+ Add note**. | A *page*. |
| **paged note** | An `.xnote`: a note made of pages (blank, or one per page of an imported PDF). What **+ Add note** makes: one A4 landscape page. | |
| **PDF note** | A paged note made by importing a PDF: a page per PDF page, the PDF kept inside the note. | The PDF file itself. |
| **template** | An `.xtemplate`: a page background (ruling, planner layout, cover) carried inside a note. | The built-in rulings (lines, dots, grid). |
| **item** | One thing on a page or canvas: a stroke, text box, picture, shape, tape. | |
| **rail** | The narrow bar at the far left with the book icon (show/hide the lists) and the magnifier (find notes). | |
| **finder** | The magnifier's search: notes in the chosen subfolder (or the whole folder) by name, text, or PDF text. | **search** (Ctrl+F / `/`): inside the open note. |
| **Live / smart sync** | Saving each change at once and merging changes another device made to the same file. | **manual saving**: Ctrl+S only. |
| **conflict copy** | A copy a sync client (Nextcloud, Syncthing, …) made when two devices changed a note; OneCoat merges it. | |
| **input log** | The debug recording of touchpad, wheel and view events (Settings → Debug). | |
| **preloading** | Rendering the first pages of notes before they are clicked (4 pages of each note in the folder shown; 1 page of every note when a folder is opened). | **kept notes**: notes already opened, held as they were. |
| **kept notes** | The last 8 notes opened, held in memory so going back to one is instant. | |
| **request / accepted change** | The two parts of every entry in INTENTIONS.md: what the owner asked, and the change the owner accepted, with concrete values. A change not tried yet is marked "awaiting the owner's test". | |
