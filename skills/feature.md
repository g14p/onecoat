---
name: feature
description: Plan and build a new OneCoat feature (onecoat-viewer). Use when the owner asks for something OneCoat can't do yet, or wants a behaviour changed. Questions the owner on the idea, checks what already exists, chooses the shortcut, the menu place and a OneNote-like button, then builds it test-first.
---

# Add a OneCoat feature

Order: **understand → look for what exists → design (key, menu, button) → confirm once →
build test-first → document → commit.**
The owner explains things once. Your job is to turn that into decisions quickly, and to ask only
what you can't decide yourself.

## 0. Hard rules (the owner's), same as the bugfix skill
- Never `git push`. Commit locally on `xnote-smart-sync`. Write the test first. Tests never
  depend on timing.
- Don't extend the xnote format. Only `.xnote` files matter. A "page" is a page of an .xnote. If
  a feature seems to need new file data, stop and ask.
- Every design choice the owner makes goes into `INTENTIONS.md` as a new `## N. Title (date)`
  section. The next N is `grep -c "^## [0-9]" INTENTIONS.md` + 1, but check the last heading.
  Add new words to `GLOSSARY.md`.
- Every shortcut must be changeable. The settings keep their About tab.
- OS-specific code goes only in `src/platform.rs` and is listed in `PLATFORMS.md`.
- Don't ask about edge cases. Decide them, build them, and list what you decided.
- End every answer with the free disk space: `df -h /home | tail -1`.

## 1. Understand the idea (one AskUserQuestion round, at most 4 questions)
Before you ask, write down for yourself what you think the feature is. Then ask only what is
still open. Choose from:
- **The idea in one sentence**, and the situation where they want it ("when I …, I want …").
- **Who it's for**: every profile, or mostly Winlover / Rentner / Developer? This decides how
  visible it must be.
- **The default shortcut**: should there be one? Offer the key you propose from step 3 as option 1
  "(Recommended)", plus one alternative and "no default key".
- **The menu place**: offer your proposal from step 4 as option 1.
Put a preview (a small ASCII mock of the ribbon or menu) on the options when the layout is the
question.

## 2. Does it exist already, or did it once, or is there something to build on?
Run these before you design anything:
```bash
grep -n -i "<words>" INTENTIONS.md GLOSSARY.md CHANGES.md common_errors.md
grep -rn -i "<words>" src --include=*.rs | head -30
git -C .. log --oneline -i --grep="<word>" | head
```
- **It's there**: tell the owner where it is and how to reach it (key, menu). Maybe the real
  problem is that it's hard to find; then the "feature" is a better button, menu entry or help
  answer.
- **It was there and was removed**: the INTENTIONS section says why. Quote it and ask.
- **Something similar exists**: reuse its machinery (e.g. a new tool reuses the `Tool` handling, a
  hold-to-use key copies `HeldTool`/Shift+E, a cross-note action reuses `src/clip.rs`, a list
  action copies the `List*` actions).

## 3. Choose the default shortcut
Read `shortcut_tree.md` first. Then:
1. Choose the **scope** (Page / Lists / Typing / Panes / Everywhere). It decides which modes the
   key works in.
2. Choose the **family**: a page tool takes a plain letter or Shift+letter. An app or window
   command takes the Windows/OneNote `Ctrl+…` key if OneNote has one. Anything else goes into a
   prefix tree (`Ctrl+W …` windows/panes, `Ctrl+B …` bookmarks).
3. Check for clashes: `grep -n '"<Key>"\|Key::<K>' src/settings.rs`. The same key is fine only
   if the scopes never meet (`Action::meets`). `tests/settings.rs` fails on a real clash.
4. Ask yourself: would a OneNote user expect this key to do something else? If so, pick another.
5. If you changed or added a default, update `shortcut_tree.md`, including its changelog line.

## 4. Menu place and button (for features you reach with the mouse)
Skip this for tiny editing actions ("delete the last line"). Add it for anything a person would
look for ("start split view of the marked notes").
- **Place**: where OneNote has it. The top bar has `File` (a menu) and the ribbon tabs `Draw`,
  `Insert`, `View`, `New here` (`enum Ribbon` and `fn top_bar` in `src/app.rs`). Drawing tools
  go in Draw. Pictures, pages, files and links go in Insert. Zoom, split, sidebar and full
  screen go in View. Open, export, print and settings go in File. A right-click menu is the
  second way to reach something for list items and selections.
- **Button look** (so Winlover and Rentner users find it at once): copy OneNote's button for the
  same job. That means an icon on top with a short label under it in a large ribbon group, or a
  small icon+label row. Use the same words OneNote uses (English and German). The icon is a line
  icon on a 24×24 grid in the style of `src/icons.rs` (Lucide/Feather, round caps,
  `currentColor`). New icons are SVG files that `icons.rs` writes into `icons/` on start. Check
  the licence: draw your own or use Lucide/Feather and note it in `THIRD-PARTY-NOTICES.txt`.
  Show the shortcut in the tooltip.
- **Help marks**: wrap the button in `helpui::mark("<tab>.<id>", …)` so the F1 walkthrough can
  point at it. Add a written how-to to `WRITTEN` in `src/howto.rs` if it's reached by clicks.
- **Usage count**: `self.count("<action_id>", false)` on click (`true` when the shortcut was
  used), so the Rentner reminders and metrics see it.
- Check the look live (step 6) and compare it with the buttons next to it.

## 5. Confirm once, then build
Send the owner a short plan, about 5 lines: what it does, the key, the place, the button, and the
edge cases you decided. Ask a question only if step 1 left something open. Otherwise go
straight on.

**Adding an `Action`** (a shortcut) touches, all in `src/settings.rs`: the enum variant, `ALL`
(bump the array length), `id` (a snake_case string, stored in settings files, so never rename
it), `label`, `label_de`, `default_binding`, `scope`, and `dispatched`/`is_vim` if it applies.
Then handle it where similar actions are handled (grep an existing action of the same scope). It
then shows up by itself in the settings list, the help answers and the shortcut PDF.

Build test-first: put the decision in a pure function in a module (as `keyseq`, `modes`,
`usage` and `clip` do) and test it in `tests/<module>.rs`. Keep `app.rs` as glue only. Then run
the full check:
```bash
cd /home/user/xnotes-android/onecoat-viewer && export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test --no-fail-fast 2>&1 | grep -E "FAILED|panicked|^test result: F"
mkdir -p /dev/shm/oc-tmp && TMPDIR=/dev/shm/oc-tmp cargo test --no-fail-fast -- --test-threads=1 2>&1 | grep -E "FAILED|panicked"
cargo clippy --all-targets 2>&1 | grep -E "^(warning|error)" | sort | uniq -c
```

## 6. Check it live, document it, commit
- Live check with `tools/livecheck/env.sh` (see `skills/bugfix.md` §4). Take a screenshot of the
  new button or behaviour and look at it.
- `INTENTIONS.md`: a new section with the owner's words, the decisions and the defaults.
  `GLOSSARY.md`: any new terms.
- Don't add a CHANGES.md entry yet; that happens at release time (`skills/release.md`).
- Commit: `git -C .. add -A onecoat-viewer && git -C .. commit -m "<what the user can do now>"`,
  plus the attribution lines. No push.
- Report briefly: what's new, the key, the place, the decided edge cases, the tests, a
  screenshot if it's visual, and the free disk space.
