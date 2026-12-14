# Text lines parent ink (draft for his majesty, Dec 14)

Refines `stroke-text-overlap.md`. In one sentence: **ink put onto text belongs to that text and
moves with it; nothing else ever owns anything.**

## Words
- **Ink**: strokes and shapes (pen, pencil, highlighter, lines, rectangles, ellipses).
- **Outline**: the real shape of a piece of ink (its points, thinned), not its box.
- **Touches**: an outline comes within `JOIN` (15 px) of a line's words, or encloses some of
  them (a circle round a word).
- **Child**: ink that belongs to one or more text lines (its **parents**).
- **Free ink**: ink that belongs to no line.

## Who may parent whom
1. Only a **text line** can be a parent. Ink never parents text, and ink never parents ink: to
   move some strokes together, select them.
2. So the relationship goes one way. The stroke on a word follows the word; the word never
   follows the stroke.

## When ink becomes a child
3. Ink becomes a child when it **lands on text**: it is drawn, pasted or dropped so that it
   touches words. Its parents are every line it touches.
4. Ink that touches several lines is one child of all of them (a frame round a paragraph).
   Ink that touches each other forms one child of all their lines (a scribble made of many
   strokes).
5. Text that is typed into, or moved under, ink that already lies there does **not** make that
   ink a child. The text gets a **pass** for it instead (rule 10).
6. When a note is opened, the order is unknown, so ink that touches words then is a child of
   those lines and text inside free ink has a pass for it. This is all that is needed: nothing
   is stored in the .xnote.

## How children move
7. A child keeps its position relative to its parents, exactly, through any typing.
   - When all its parents move alike, it moves the same way (also onto the next page).
   - When its parents move apart (Enter between two of them), it stays. Each of its parents'
     *own* smaller children still follows its own line.
8. A child stops being a child only when
   - it is deleted, or
   - it is dragged by hand: where it is dropped decides again (rule 3), or
   - all its parents are deleted: it stays where it is, as free ink.
9. Children never push or are pushed by their own parents.

## How free ink moves
10. **Pass.** Text with a pass for some free ink may move into it, through it and out again,
    freely. The pass lives as long as the paragraph (in memory, for this session). This is what
    makes N newlines in, then N out, end where they began.
11. Text without a pass pushes free ink out of its way, keeping the clearance
    (162, "a clear drawing stays clear").
12. **Spring back.** Free ink that was pushed remembers where it was drawn and returns towards
    that place as far as the text lets it, when the text moves back. Dragging it by hand sets a
    new home.

## Seeing it
13. Settings → Debug → "Show drawings" (exists) also shows the outlines, and a new toggle
    "Show parents" draws a thin line from each child to the start of each parent line. Free ink
    is shown blue, children orange, a free ink the caret's paragraph has a pass for dashed.

## His majesty's questions, answered by the rules
- *If text parents a stroke, does the stroke parent the text?* No (rule 1).
- *A drawing round text, the text has a stroke on it.* The drawing is not the text's parent
  (rule 1). If the drawing was drawn round the text, it is a child of the lines it encloses
  (rule 3) and moves with them; if the text was typed into it, the text has a pass (rule 5).
  Either way the small stroke follows its own line (rule 7). Dragging the big drawing away moves
  only the drawing; the text and its strokes stay.
