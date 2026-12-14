# Skills for agents working on OneCoat

Step-by-step guides that an AI agent (or a person) follows for recurring work:

| File | Use when |
|---|---|
| `release.md` | the owner says "release"; the code changes are already committed |
| `bugfix.md` | something is broken or behaves unexpectedly |
| `feature.md` | the owner wants something new or a behaviour changed |

Shared files they read and write: `../md/common_errors.md` (fixed bugs, newest first),
`../md/shortcut_tree.md` (how default keys are organised), `../md/INTENTIONS.md`, `../md/GLOSSARY.md`.
The live-check harness (screenshots of the real app in a virtual X server) is in
`../tools/livecheck/env.sh`.

**Keeping them right:** when the owner criticises something an agent did because a skill said
so, fix the skill in the same turn. Then tell the owner which file changed and what changed.

To load them as Claude Code skills, link each one in (the `.claude/` folder is git-ignored):
```bash
for n in release bugfix feature; do mkdir -p ../../.claude/skills/$n && ln -sf ../../../onecoat-viewer/skills/$n.md ../../.claude/skills/$n/SKILL.md; done
```
(run it from `onecoat-viewer/skills`).
