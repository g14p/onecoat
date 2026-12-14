# Stroke-text overlap handler (spec)

The stroke-text overlap handler decides what happens to handwritten ink when typing in OneCoat
moves the typed text (the note's flow) on a page. It covers:

- ink following the text;
- keeping drawings away from the text;
- Enter eating blank lines only when no drawing suffers.

It also provides a debug view of what it detected. The owner's wish is in INTENTIONS 162.
INTENTIONS 122 describes the first version, which worked stroke by stroke. The code is in
`src/inkfollow.rs`; `src/overflowstop.rs` holds the Enter rule.

**Turning it off:** Settings → Typing → "Stroke-text overlap handler", on by default (the
settings file keeps the old key `ink_follows_text`). Off, typing never moves ink, and Enter eats
blank lines without looking at ink.

## Top priority: never destroy a drawing

A drawing is moved **whole or not at all**. Strokes of one drawing are never moved apart.
Typing never deletes ink. When no position satisfies every rule below, the drawing stays where
it was.

## What a drawing is

All lengths are content pixels: 150 per inch, so 5.9 px per mm. A typed line is about 29 px tall.

1. **Ink** means the strokes and shapes of a page: pen, pencil, highlighter, lines, rectangles and
   ellipses.
   - Pictures, text boxes, tape and audio are not ink. They are never moved.
   - Each piece of ink has a box: the smallest rectangle round its points.
2. **Near:** two pieces of ink are near when their boxes, each grown by `JOIN` = 15 px (half a
   line, 2.5 mm) on every side, overlap.
3. **A drawing** is a group of ink that is chained by "near": A near B and B near C puts A, B and
   C in one drawing. A single stroke far from all others is a drawing of its own; a circle round
   a word is an example.
4. **One exception keeps marks on text apart.** A *text mark* is a piece of ink that marks one
   line of text: an underline, a highlight, or a circle round a word. Precisely, it is a piece
   of ink that
   - is at most 1.8 lines tall,
   - has its middle on a line that has words, and
   - has at least 60 % of its width over that line's words.

   A text mark is joined by "near" only to text marks on the **same** line, never to other
   ink (INTENTIONS 173). So highlights on consecutive lines stay separate drawings, and a
   strikethrough or a circle round a word inside a bigger sketch round the text stays with its
   words when Enter moves the text out of the sketch.
5. **The drawing's box** is the rectangle round all of its ink.
6. **The keep-out zone** is the drawing's box grown by the *clearance* on every side.
   - The clearance is set in Settings → Typing → "Space kept between drawings and text": 2 mm by
     default, from −2 mm to 10 mm.
   - A negative clearance shrinks the zone into the drawing, but not past its middle.
7. **Words** are the parts of typed lines that hold visible characters, from the first to the
   last visible character of each line. Spaces, tabs, page breaks and zero-width characters are
   not words. A line with none of them, such as an empty line, has no words.
8. **The drawing's relation to the text**, measured before the edit:
   - **on text:** its box touches words. Text marks are on text; so is a drawing over text.
   - **clear:** its keep-out zone touches no words.
   - **near text:** neither of the above (closer to words than the clearance).
9. **The lines a drawing covers** are the typed lines on its page, empty ones included, that
   - overlap the drawing's box vertically by at least 40 % of the line's height, or
   - contain the vertical middle of the drawing's box.

   Horizontal position does not matter: a drawing beside the text covers the lines next to it.

## How a drawing moves when the text moves

For each drawing, after an edit typed in OneCoat:

1. **Fixed drawings never move.** A drawing is fixed when its page shows a PDF page, or when its
   box touches a picture.
2. **Text marks follow their characters** (INTENTIONS 174, `md/text-parents-ink.md`). A drawing
   made only of text marks moves as its first kept anchor character moves (also when its word
   wraps to the next line). If a pure deletion removed all its characters, it is removed too, in
   the same undo step. A drawing whose anchors are all gone after a replacement, or whose
   character went to another page, falls through to the next rule.
3. **Follow the covered lines.**
   - If every covered line is still on the same page and moved by the same amount, the drawing
     moves by that amount.
   - If they moved by different amounts, the edit happened inside the drawing. A covered line that
     was deleted or went to another page counts the same way. In either case the drawing stays.
   - A drawing that covers no line also stays.

   Lines are matched between before and after through their paragraphs (by their text) and their
   place in the paragraph.
4. **Stay on the page.** A move that would push any part of the drawing off its page is not made;
   the drawing stays.
5. **Keep the distance.** A drawing that has had text on or in it during the session (a *home*)
   is never pushed: text may leave it and come back. A drawing pushed earlier first tries to
   spring back, the whole way, then 3/4, 1/2 and 1/4 of the push. Otherwise, check whether the
   drawing still keeps its distance from the text:
   - a drawing that was **clear** must still be clear;
   - a drawing that was **near text** must still not be on text;
   - a drawing that was **on text** has nothing to keep.

   If the check fails, OneCoat tries other places, the closest first:
   - up or down to the heights that the covered lines moved to;
   - just below the words that now come too close if the drawing is below their middle, else just
     above them (a drawing never moves to the other side of a line);
   - each of these also shifted sideways by up to `SIDEWAYS` = 30 px (5 mm), in 1 mm steps;
     sideways steps count double when picking the closest.

   A place is taken only if it satisfies the check, keeps the drawing on its page, and doesn't
   touch any other drawing's box, and the way there passes over no words the drawing didn't
   already touch (it never jumps over text). If no place works, the drawing keeps the result of step 3. It
   then counts as **harmed**.
6. All ink of the drawing moves by the same amount, in the same undo step as the typing. The moved
   ink is saved like any edit, so the phone shows it where OneCoat put it. Edits made on the phone
   don't move ink.

## Enter eating blank lines

When Enter on a full page eats blank lines below the caret instead of pushing text onto the next
page (INTENTIONS 123), each blank line it would remove is tested first. The line is not eaten if
eating it would harm more drawings than plain Enter does, meaning a drawing would be torn from its
place or brought closer to the text than allowed. OneCoat then tries the next blank line up. If no
blank line can be eaten, the text overflows to the next page as it does without the rule.

## Debug view

With debug mode on, Settings → Debug → "Show detected drawings" draws over the pages:

- a **blue** frame round each drawing, with its keep-out zone as a light blue area;
- an **orange** frame (and zone) for drawings that are **on text** already;
- a **grey** frame for drawings that are fixed (PDF page or touching a picture).

Shrinking or growing the clearance in the settings changes the zones at once.

"Show what ink belongs to" draws a green line from each text mark to the character it follows and
a dashed green frame round each home (`md/text-parents-ink.md`).

## Limits (known, accepted)

- Boxes, not ink outlines, decide "near" and "on text": a long diagonal stroke has a big box.
- A line's words span from its first to its last visible character, so a gap made with tabs
  counts as words too.
- Grouping more strokes than needed is safe: a drawing that is too large just moves less often.
