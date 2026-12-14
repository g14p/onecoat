# Text parents ink (INTENTIONS 174, Dec 14)

Refines `stroke-text-overlap.md`. In one sentence: **ink put onto text belongs to that text and
moves with it; nothing else ever owns anything.** Nothing of this is stored in the .xnote: the
parenting is worked out again on every edit, and what must be remembered between edits lives in
memory for the session only.

## Words
- **Ink**: strokes and shapes (pen, pencil, highlighter, lines, rectangles, ellipses).
- **Text mark**: ink on the words of one line (strikethrough, underline, a circle round a word).
- **Anchor characters**: the characters a text mark lies on: on its page, on the line that holds
  the mark's vertical middle, overlapping it left to right.
- **Child**: ink that belongs to text (its **parent**). A text mark's parent is its first
  anchor character that is still there. Other ink's parents are the lines it covers.
- **Home**: ink that had text on or in it at some point during the session.
- **Memory**: the homes and the pushes of the session, per note, kept in memory only.

## Who may parent whom
1. Only text can be a parent. Ink never parents text, and ink never parents ink: to move some
   strokes together, select them.
2. So the relationship goes one way. The stroke on a word follows the word; the word never
   follows the stroke.

## Text marks follow their characters
3. A text mark joins only text marks on the same line, never other ink (173).
4. On an edit, a text mark moves exactly as its first kept anchor character moves, in x and y:
   when the word wraps to the next line, the strike goes with it.
5. It stays where it is if that character went to another page, or if the move would take the
   mark off its page.
6. If the edit removed all its anchor characters and only deleted, the mark is **removed** too,
   in the same undo step (Ctrl+Z brings both back). If the characters were replaced (typed over a
   selection), the mark stays.

## Other ink follows its lines
7. Ink that is not a text mark keeps following the lines it covers (162): when they move alike,
   it moves the same way; when they move apart, it stays.

## Free ink: homes and spring back
8. **Homes.** Ink that has had text on or in it during the session is a home: text may move
   into it, through it and out again without pushing it. This is what makes N Enters, then N
   Backspaces end where they began.
9. Other ink keeps its distance from text that comes towards it ("a clear drawing stays clear",
   162): it is pushed out of the way.
10. **Spring back.** A pushed drawing remembers how far it was pushed. On every later edit it
    first tries to go back the whole way, then three quarters, half and a quarter, as far as the
    text lets it.
11. The memory forgets a drawing as soon as it is changed by other means (dragged, erased, undone
    to another place). It starts empty when a note is opened: ink that has text on it then is a
    home from the first edit on.

## Seeing it
12. Settings → Debug → "Show what ink belongs to" (off by default) draws a green line from each
    text mark to the character it follows, and a dashed green frame round each home (after the
    first edit).

## Not done
- **Outlines** (polygons instead of boxes, to avoid false overlaps of a big sketch with the
  marks inside it) were not built. Rule 3 and the character anchors already keep the marks
  apart from the sketch, which was the false overlap that hurt.

## His majesty's questions, answered by the rules
- *If text parents a stroke, does the stroke parent the text?* No (rule 1).
- *A drawing round text, the text has a stroke on it.* The stroke follows its word (rules 3, 4);
  the drawing follows the lines it covers or stays (rule 7) and is a home, so the text may leave
  and come back (rule 8). Dragging the drawing moves only the drawing.
- *Does this need the .xnote to change?* No. Characters and lines are known from the text, and
  homes and pushes are kept in memory (rule 11).
