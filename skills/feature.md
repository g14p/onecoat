---
name: feature
description: Plan and build a new OneCoat feature (onecoat-viewer). Use when the owner says "execute the feature skill" or asks for something OneCoat can't do yet, or wants a behaviour changed. Always starts by asking which feature (listing postponed ones), takes an unstructured idea, structures it and grills the owner on open points, checks what already exists, chooses the shortcut, the menu place and a OneNote-like button, then builds it test-first.
---

# Add a OneCoat feature

Order: **ask which feature → structure + grill → understand → look for what exists → design (key, menu, button) → confirm once →
build test-first → document → commit.**
The owner explains things once. Your job is to turn that into decisions quickly, and to ask only
what you can't decide yourself.

## 0. Hard rules (the owner's), same as the bugfix skill
- Branches follow git flow (Vincent Driessen; INTENTIONS 156) in `/home/user/onecoat`
  (g14p/onecoat): `develop` is the bleeding edge, `main` holds only releases. Work on a local
  `feature/<short-name>` branch made from `develop` (a one-commit fix may go straight onto
  `develop`). Never commit on `main` directly.
- Push only to g14p/onecoat (`origin` of `/home/user/onecoat`), never to any other repository.
  Whenever you have merged a feature or bugfix branch into `develop` locally (after the full
  check passed), push `develop` without asking: `git push origin develop`, fast-forward only,
  never force. `main` is pushed only at the end of a release (`skills/release.md`); never push a tag or any
  other branch without the owner's OK in this conversation.
- If the push is refused because `origin` moved (the owner edited on GitHub), follow
  "When the owner changed something too" in `AGENTS.md`: merge his changes, never drop them.
- Write the test first. Tests never depend on timing.
- Don't extend the xnote format. Only `.xnote` files matter. A "page" is a page of an .xnote. If
  a feature seems to need new file data, stop and ask.
- Every design choice the owner makes goes into `md/INTENTIONS.md` as a new `## N. Title (date)`
  section. The next N is `grep -c "^## [0-9]" md/INTENTIONS.md` + 1, but check the last heading.
  Add new words to `md/GLOSSARY.md`.
- Every shortcut must be changeable. The settings keep their About tab.
- OS-specific code goes only in `src/platform.rs` and is listed in `md/platforms.md`.
- Don't ask about edge cases. Decide them, build them, and list what you decided.
- End every answer with the free disk space: `df -h /home | tail -1`.

## 1. Ask which feature (always, even when invoked with no idea)
"Execute the feature skill" means: **start a new feature conversation**. It does NOT mean to
continue a feature you were already building.
1. Collect postponed features the owner mentioned but nobody built yet:
   - the session summary's pending/backlog lists;
   - pending tasks (TaskList);
   - `grep -n -i "later\|postpone\|parked\|backlog" md/INTENTIONS.md`;
   - `BACKLOG*` files.
2. In plain text, ask: "Which feature would you like?" Under it, show a numbered list of those
   postponed features, one line each with their source (INTENTIONS N, task #N). Say they can pick
   a number or paste a new idea in any form, unstructured is fine. Then **stop and wait**.

## 2. Structure the pasted idea and grill
When the idea arrives (often a long, unstructured paste):
1. Restate it as a structured spec:
   - goal ("when I …, I want …");
   - who it's for (profiles);
   - behaviour, as numbered points;
   - what's out of scope.
2. Compare it against this skill's checklist: does it exist already (step 3), shortcut (step 4),
   menu place and button (step 5), colon command and settings toggle (step 6), xnote-format
   impact (rule 0), profiles, INTENTIONS conflicts.
   Mark each item: decided by owner / proposed by me / open.
3. Grill: ask every question still open, a few at a time (AskUserQuestion, at most 4 per round).
   Put your proposal first as "(Recommended)", with ASCII previews for layout questions.
   Repeat rounds until nothing that changes behaviour is open. Pure edge cases are still yours
   to decide (rule 0); list them, don't ask.
4. Show the final spec. Then go on.

## 3. Does it exist already, or did it once, or is there something to build on?
Run these before you design anything:
```bash
grep -n -i "<words>" md/INTENTIONS.md md/GLOSSARY.md md/CHANGES.md md/common_errors.md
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

## 4. Choose the default shortcut
Read `md/shortcut_tree.md` first. Then:
1. Choose the **scope** (Page / Lists / Typing / Panes / Everywhere). It decides which modes the
   key works in.
2. Choose the **family**: a page tool takes a plain letter or Shift+letter. An app or window
   command takes the Windows/OneNote `Ctrl+…` key if OneNote has one. Anything else goes into a
   prefix tree (`Ctrl+W …` windows/panes, `Ctrl+B …` bookmarks).
3. Check for clashes: `grep -n '"<Key>"\|Key::<K>' src/settings.rs`. The same key is fine only
   if the scopes never meet (`Action::meets`). `tests/settings.rs` fails on a real clash.
4. Ask yourself: would a OneNote user expect this key to do something else? If so, pick another.
5. If you changed or added a default, update `md/shortcut_tree.md`, including its changelog line.

## 5. Menu place and button (for features you reach with the mouse)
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
- Check the look live (step 8) and compare it with the buttons next to it.

## 6. Colon command and settings toggle
Think about both and ask the owner in the step 2 grill (put your proposal first).
- **Colon command**: should the feature get a `:name` in the colon line, next to `:q`, `:w`,
  `:switch`? Propose one when it makes sense: an action on the open note or pane that vim users
  would type, or one that takes an argument (`:desk 3`). Skip it for pure drawing or mouse
  actions. Build it as a variant of `enum Command` in `src/commands.rs` (parse it there, test it
  in `tests/commands.rs`), run it in `run_command` in `src/app/splitui.rs`, and count it with
  `self.count("<action_id>", true)`.
- **Settings toggle**: ask which profiles (Winlover, Rentner, Developer) benefit. If some profile
  may find the feature in the way, add an on/off switch in the settings with a default per
  profile, an English and German label, and a test that each profile gets its default. When the
  switch is off, the shortcut, button and colon command do nothing visible.
- **Shortcuts stay changeable**: every shortcut the feature adds is an `Action`, so the owner can
  rebind it in the settings. Never hard-code a key.
Add the colon command and the toggle to the plan in step 7.

## 7. Confirm once, then build
Send the owner a short plan, about 6 lines: what it does, the key, the place, the button, the
colon command, the settings toggle, and the
edge cases you decided. Ask a question only if step 2 left something open. Otherwise go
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
cd /home/user/onecoat && export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test --no-fail-fast 2>&1 | grep -E "FAILED|panicked|^test result: F"
mkdir -p /dev/shm/oc-tmp && TMPDIR=/dev/shm/oc-tmp cargo test --no-fail-fast -- --test-threads=1 2>&1 | grep -E "FAILED|panicked"
cargo clippy --all-targets 2>&1 | grep -E "^(warning|error)" | sort | uniq -c
```

## 8. Check it live, document it, commit
- Live check with `tools/livecheck/env.sh` (see `skills/bugfix.md` §4). Take a screenshot of the
  new button or behaviour and look at it.
- `md/INTENTIONS.md`: a new section with the owner's words, the decisions and the defaults.
  `md/GLOSSARY.md`: any new terms.
- Don't add a md/CHANGES.md entry yet; that happens at release time (`skills/release.md`).
- Commit on the feature branch: `git add -A && git commit -m "<what the user can do now>"`, plus
  the attribution lines, only after the full check passed (exit code checked on its own).
- Finish the branch (git flow): `git merge develop` into it, run the full check again, then
  `git switch develop && git merge --no-ff feature/<name>` (message plus attribution lines),
  `git branch -d feature/<name>` and `git push origin develop`.
- Report briefly: what's new, the key, the place, the decided edge cases, the tests, a
  screenshot if it's visual, and the free disk space.
