# Glossary

The words used when talking about OneCoat, so requests mean the same thing to everyone. When a
word is used differently from what is written here, the conversation stops to say so, and this file
is updated.

| Term | Means | Not to be confused with |
|---|---|---|
| **OneCoat** | This desktop app (`onecoat-viewer`): views and edits the xnotes app's files. | **xnotes**: the Android app that writes the same files. |
| **library** / **loaded folder** | The folder opened with File → Open folder: everything OneCoat shows is in it. | |
| **folder** (in the UI) | A folder inside the loaded folder, shown in the left list. OneNote calls it a *section*. | |
| **section** | The user's word for a **subfolder inside the loaded folder**, the way OneNote calls its sections. Same thing as a folder in the left list. | A *page* or a *note*. |
| **note** | One file in a folder: an `.xnote` (with pages) or an `.xcanvas` (a canvas). Shown in the middle list. OneNote calls it a *page*. | A *page* of a note. |
| **page** | One page **inside** an `.xnote` file (the A4 sheets stacked one under another). When "page" seems to mean a whole note (the OneNote sense), Claude asks or points it out. | A *note* (the whole file). |
| **canvas** | An `.xcanvas` note: one endless area with no pages, growing in every direction as you draw past its edges. Holds no typed text. Made from the right-click menu of **+ Add note**. | A *page*. |
| **paged note** | An `.xnote`: a note made of pages (blank, or one per page of an imported PDF). What **+ Add note** makes: one A4 landscape page. | |
| **PDF note** | A paged note made by importing a PDF: a page per PDF page, the PDF kept inside the note. | The PDF file itself. |
| **template** | An `.xtemplate`: a page background (ruling, planner layout, cover) carried inside a note. | The built-in rulings (lines, dots, grid). |
| **item** | One thing on a page or canvas: a stroke, text box, picture, shape, tape. | |
| **rail** | The narrow bar at the far left with the book icon (show/hide the lists) and the magnifier (find notes). | |
| **finder** | The magnifier's search: notes in the chosen folder by name, text, or PDF text. | **search** (Ctrl+F / `/`): inside the open note. |
| **Live / smart sync** | Saving each change at once and merging changes another device made to the same file. | **manual saving**: Ctrl+S only. |
| **conflict copy** | A copy a sync client (Nextcloud, Syncthing, …) made when two devices changed a note; OneCoat merges it. | |
| **input log** | The debug recording of touchpad, wheel and view events (Settings → Debug). | |
| **preloading** | Rendering the first pages of notes before they are clicked (4 pages of each note in the folder shown; 1 page of every note when a folder is opened). | **kept notes**: notes already opened, held as they were. |
| **kept notes** | The last 8 notes opened, held in memory so going back to one is instant. | |
| **request / accepted change** | The two parts of every entry in INTENTIONS.md: what the owner asked, and the change the owner accepted, with concrete values. A change not tried yet is marked "awaiting the owner's test". | |
