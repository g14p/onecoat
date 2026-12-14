# Profiles

The customize mode ("Neu hier" tab → **Einrichten…**) asks who is using OneCoat. Each answer
leads to a **profile**. A profile gives OneCoat its shortcuts, its tutorial steps and some
behaviour. This file decides what each profile gets, and why. The code is in `src/profile.rs`
(data and rules), `src/mascot.rs` (the pictures) and `src/app/customize.rs` (the window).

The short names (Rentner, Winlover, Developer) are for us: the docs and GLOSSARY.md use them.
OneCoat itself never shows them. The window counts the steps instead ("Schritt 2 von 8").

## The welcome

OneCoat first makes a **practice note** ("OneCoat Übung") in the folder chosen. It has four
pages, and none of its text is formatted yet:

- Page 1: three lines that are to become headings, a paragraph with the word "wichtig", and two
  pictures (a garden and a house).
- Page 2: a shopping list and a morning routine, both still plain lines.
- Page 3: empty (room to draw).
- Page 4: a last line.

Then it asks:

> Willkommen in OneCoat! Eine Notizenapp. Bitte sag mir, wie IT-affin du bist!

| Answer | Next |
|---|---|
| Ich vermeide Computer | **Rentner** |
| Ich nutze Computer gerne | a second question |
| … Ich kenne mich standardmäßig mit Windows-Software aus | **Winlover** |
| … Ich habe schon öfter mal selber etwas programmiert und mag Linux | **Developer** |

Anyone who already has a settings.json can import it right there and skip the rest.

## What each profile gets

| | Rentner | Winlover | Developer |
|---|---|---|---|
| Mascot | a farmer with a straw hat and a pitchfork | a knight, shield in the four Windows colours | a knight riding a penguin, shield with a green and blue "N" |
| Shortcuts to start with | OneCoat's defaults | like OneNote for Windows (below) | OneCoat's defaults; they already move like vim (h j k l, /) |
| Tutorial | learn six formatting shortcuts on the practice note, then a video on syncing | one message, then done | one message: vim keys are on, and where to turn them off |
| Shortcuts learnt from the keys pressed | yes | no (they bring their habits as a preset) | no (the vim mode is its own keymap) |
| Reminders of shortcuts not used for a while | yes | no | no |
| Usage metrics (the reminders read them) | on | off | off |
| Printed shortcut sheet | offered in the tutorial | in the "Neu hier" tab | in the "Neu hier" tab |
| Vim keys while typing | no | no | yes (below) |
| Notes sorted by dragging, subnotes | no | yes | no |

### Why

- **Rentner** avoids computers. They won't read a settings window, but they will follow a
  friendly voice through a practice note. So the shortcuts come from what their hands already
  do: "press the combination you are used to". If they have none, the step names the
  default. What they learn is printed on paper, and a reminder comes before they forget.
  Every step can be skipped, and the tutorial can be stopped and taken up again later
  ("Tutorial fortsetzen" in the "Neu hier" tab).
- **Winlover** knows Windows software and wants it to behave as they are used to. They get
  OneNote's shortcuts straight away, no teaching, and are pointed to the settings (Ctrl+,)
  for the rest. Their notes list works as OneNote's pages list: notes are sorted by dragging
  and Tab makes subnotes.
- **Developer** lives in an editor. No tutorial: one message that vim keys are on while
  typing and on the page, and that the settings (Ctrl+,) switch them off.

### The Rentner tutorial

1. What is about to happen; how to print; how to stop and carry on later.
2. Heading 1 on "Mein erster Tag mit OneCoat" (default Ctrl+1).
3. Heading 2 on "Was ich heute lerne" (Ctrl+2).
4. Heading 3 on "Bilder vom Garten" (Ctrl+3).
5. Bold on the word "wichtig" (Ctrl+B), and a word on the shortcut log and its reminders.
6. Bullet list on "Äpfel / Brot / Milch" (Ctrl+.).
7. Numbered list on "Aufstehen / Kaffee kochen / Zeitung lesen" (Ctrl+/).
8. A YouTube video on syncing with Nextcloud. Its link is the entry `nextcloud_sync` in
   `video_urls.json`; with no link, the step says the video follows soon.

In a learning step, the key combination pressed while typing into the practice note becomes
the shortcut and acts at once. Rules (`settings::learnable`):

- It needs Ctrl or Alt held, or it must be a function key.
- Keys needed for writing don't count: arrows, Backspace, Enter, Tab and the like.
- Combinations everyone expects don't count: Ctrl+C/X/V/A/Z/Y/S/F/Q/O, F1, F11. The step says
  so.
- Ctrl, Alt or Shift pressed on its own on the way to a combination is never learnt.
- If the combination belonged to another action, the two swap, and the step says so.

A step is done when the practice note looks as it should (`Check`), whatever way it was
done: a learnt key, a default key, or the right-click menu. Until then the button says
"Überspringen" instead of "Weiter".

### The Winlover preset (OneNote for Windows)

| Action | Shortcut |
|---|---|
| Heading 1, 2, 3 | Ctrl+Alt+1, 2, 3 |
| Underline | Ctrl+U (in the flow it comes before "delete to the line's start") |
| Bullet list | Ctrl+. |
| Numbered list | Ctrl+/ |
| Find notes | Ctrl+E |
| Bold, italic, undo, redo, new note | Ctrl+B, Ctrl+I, Ctrl+Z, Ctrl+Y, Ctrl+N (as OneCoat already has) |

### Developer: vim keys

The Developer's preset turns on both vim modes (Settings → Text, each can be turned off):

- **Vim keys while typing** (`vim_editing`), in the flow and in text boxes. Clicking in to
  write types as usual; Escape goes to normal mode (a see-through block caret), Escape again
  stops typing. A line is a paragraph (flow) or a line (text box).

| | |
|---|---|
| Move | h j k l, w b e W B E, 0 ^ $, gg G, { }, f F t T ; , (with counts: 5j, 3w) |
| Operators | d c y > < with a motion, doubled (dd cc yy >> <<) or with iw aw: 5jdd, d2w, ciw, yG |
| Single keys | x X D C s S Y p P J r |
| Write on | i a I A o O |
| Undo | u, Ctrl+R |
| Select | v, V, then a motion and d c y > < J p r, o for the other end |

- **Vim keys on the page** (`vim_paging`): h and l scroll sideways, J and K go page by page, /
  searches. Ctrl+W h / Ctrl+W l move between the folder list, the notes list and the page; in
  the lists j k browse, h l take a level out or in, ciw renames (INTENTIONS 85).
- Both vim modes are on for the Developer and by default; off for the Rentner and the Winlover.
- Not there: the command line (`:`), registers by name, macros, `.`. INTENTIONS 64.

## Everyone, in the "Neu hier" tab

- **Einrichten…** starts the customize mode again, with a new practice note.
- **Tutorial fortsetzen** appears only while a tutorial was stopped half-way.
- **Shortcuts ausdrucken** (for everyone; only the Rentner is offered it in the customize mode)
  writes all shortcuts as a PDF (`Tastenkuerzel.pdf` beside
  settings.json) and opens it to print. It is large and plain, with "Strg" for Ctrl in German.
- **Einstellungen exportieren… / importieren…** saves settings.json elsewhere, or takes one in
  (for a second computer). Broken entries in an imported file keep their defaults.

Every step of the customize mode has **Zurück**. Going back to the profile question and
choosing again applies the other profile's preset; presets always start from the defaults.

## How to add a profile

1. In `src/profile.rs`, add a `Profile` to `PROFILES`:
   - `id`: stored in settings.json; never change it once released.
   - `name`: the short name for the docs.
   - `mascot`
   - `preset`: a function that calls `s.reset_keys()` and then binds what differs.
   - `steps`: `Step::Say`, `Step::Learn { action, text, check }`, `Step::Ask { text, yes, no,
     set }` or `Step::Video { text, video }` (`video` names an entry in `video_urls.json`), every text in German and English.
   - `reminders`
2. Make it reachable: give an option of `WELCOME` (or of a question under it, a `Choice`)
   `to: Goto::Profile("<id>")`. A new question is a `static Choice` with its options.
3. For a new mascot, add a `Mascot` variant and draw it in `src/mascot.rs`, in shapes on a
   unit square.
4. A `Learn` step needs its text in the practice note (`practice_flow` in `src/profile.rs`),
   and a `Check` that tells when it is done. A step with an action that formats the flow
   needs that action in `Action::in_flow` and in `apply_flow_action` (`src/app/customize.rs`).
5. Run `cargo test --test profile`. It checks that every profile can be reached from the
   welcome, and that every `Learn` step's text is in the practice note and is not done yet.
6. Add the profile to the table above, to GLOSSARY.md, and its request to INTENTIONS.md.
