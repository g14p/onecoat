OneCoat's icons
===============

Every icon OneCoat shows in its toolbar and lists is one SVG file here, on a 24 x 24 grid
(viewBox="0 0 24 24"). Artists and new contributors are welcome to redraw them.

How to change one
  1. Open the file in any SVG editor (Inkscape, a text editor, ...).
  2. Keep a margin of about 1 unit to the edge of the grid.
  3. Save, and start OneCoat from this source folder (cargo run): it draws the files here.

Two colours are filled in when an icon is shown:
  currentColor   the line colour: grey, purple while the tool is picked
  #ff00ff        (magenta) the colour the pen, pencil or highlighter draws in

A missing file is drawn anew from OneCoat's own design when OneCoat starts (src/icons.rs);
a file that is here is never overwritten or deleted. Delete one to get OneCoat's own back.
A file OneCoat cannot read is skipped (its own design is shown) and left as it is.

The line icons follow Lucide (ISC) and Feather (MIT), see THIRD-PARTY-NOTICES.txt; the pen,
pencil and highlighter are OneCoat's own, drawn in the manner of OneNote's (not copied).
New drawings are contributed under OneCoat's license (GPL-3.0-or-later).
