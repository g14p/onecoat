//! The help OneCoat shows on F1 (INTENTIONS 51): short pages, one per topic. Longer help pages
//! are in the backlog; this is their first, short form. The text is kept here, apart from the
//! window that shows it, so it can grow (and be translated) without touching the window.

/// One help page: a title and its paragraphs.
pub struct Page {
    pub title: &'static str,
    pub paragraphs: &'static [&'static str],
}

/// The help pages, in the order shown.
pub const PAGES: &[Page] = &[
    Page {
        title: "Getting around",
        paragraphs: &[
            "The left side lists the folders (sections) and notes of the vault; a note's pages show on the right. Scroll with the wheel or touchpad, pinch or Ctrl+wheel to zoom, Ctrl+0 to see the page whole.",
            "J and K go page by page: the first press fits the page in view into the window, each further press shows the next (J) or previous (K) page whole. With h, l and /, these are vim's keys on the page; Settings, Text, \"Vim keys on the page\" turns them off.",
            "Notes are listed oldest first. With Settings, Notes list, \"Sort notes by dragging\" on, drag a note to where it belongs; with \"Subnotes\" on, Tab puts the picked notes under the note above them and Shift+Tab takes them back out, and the triangle before a note folds its subnotes away. The order is kept in the vault's .onecoat folder, never in the notes.",
            "New here? The \"Neu hier\" tab sets OneCoat up for you: it makes a practice note and learns your shortcuts with you. It also prints all shortcuts and exports or imports your settings.",
            "Ctrl+F searches the open note, the magnifier in the left rail searches every note. Ctrl+, opens the settings, where every shortcut can be changed; Ctrl+P finds any setting or shortcut by name and switches it right there. F1 asks a question in your words and shows the way, click by click. Usage metrics (on unless you turn them off, in the settings) count how often each feature is used, never what you type.",
        ],
    },
    Page {
        title: "Tools",
        paragraphs: &[
            "Hand (H) scrolls and picks, Lasso (L) selects ink and pictures to move or delete, Text (T) writes into the note's flow. Pen, pencil and highlighter draw; the stroke eraser takes away whole strokes.",
            "Ctrl+Z undoes, Ctrl+Y (or Ctrl+Shift+Z) redoes.",
        ],
    },
    Page {
        title: "Writing in the flow",
        paragraphs: &[
            "With the Text tool, click anywhere on the page and type: past a line's end, into an empty line or below the text, OneCoat adds the spaces, indent and empty lines it takes, as if writing into a text box there. Enter starts the next line with the line's own indent; Shift+Enter starts it below the caret.",
            "Select with Shift and the arrows, by dragging, a double click (a word) or a triple click (a line). Drag selected text to move it somewhere else; hold Ctrl as you let go to copy it.",
            "Ctrl+B, Ctrl+I and Ctrl+Shift+U make text bold, italic or underlined: the selection, or with nothing selected the part of the line around the caret, up to a tab or a wide space (Settings, Text, turns that off). Ctrl+1, Ctrl+2 and Ctrl+3 make the line a heading; the same again makes it body text. Ctrl+. and Ctrl+/ make bullet or numbered lists. All of these can be changed in the settings, or learnt in the \"Neu hier\" tab.",
            "Ctrl+U deletes back to the start of the line, Ctrl+K on to its end, Ctrl+Backspace (or Alt+Backspace) a word back. Tab and Shift+Tab indent. The right-click menu has every format: colours, sizes, fonts, lists, checkboxes, quotes and alignment. Escape stops typing.",
            "Vim keys (Settings, Text, \"Vim keys while typing\"; on for the Developer): Escape goes to normal mode, where the caret is a block on its letter. There h j k l move, w b e go by words, 0 ^ $ gg G to lines, f and t find a letter; d, c, y and > < work with them (dw, ciw, 5jdd, yy), x, p, P, J, r and u (undo) as in vim, v and V select. i, a, o and the like write on; Escape again stops typing. A line is a paragraph of the flow, or a line of a text box.",
        ],
    },
    Page {
        title: "Saving and syncing",
        paragraphs: &[
            "With smart sync on (the default), OneCoat saves on its own and merges what other devices change in the same note. Off, Ctrl+S saves over what the file holds.",
        ],
    },
];
