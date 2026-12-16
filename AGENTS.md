# Rules for AI agents working on OneCoat

Any coding agent (Claude Code, Mistral, Codex, ...) reads this file. `CLAUDE.md` only points
here, so the rules live in one place whichever agent his majesty (the owner) uses (INTENTIONS 172).

Step-by-step guides for recurring work are in `skills/` (release, bugfix, feature); see
`skills/README.md`. Design decisions are in `md/INTENTIONS.md`, shared words in `md/GLOSSARY.md`.

## Branches (git flow, INTENTIONS 156 to 158)
- `develop` is the bleeding edge; `main` holds only releases. Never commit on `main` directly.
- Features and fixes go on local `feature/<name>` or `bugfix/<name>` branches made from
  `develop`, and are merged back with `git merge --no-ff`.
- A release is made on `release/X`, merged into `main` (tagged `vX`) and back into `develop`
  (`skills/release.md`).

## Committing
- Never commit with failing tests. Run `cargo test` first and check its exit code on its own,
  not through a pipe. This applies to docs-only commits too.
- Write the test first. Tests never depend on timing.
- Never skip or override the git hooks.
- Never put the owner's email address in a commit, a package or a request to an outside service.

## Pushing
- Push only to g14p/onecoat (`origin`), never to any other repository.
- After merging a feature or bugfix branch into `develop` locally, push `develop` without asking.
  `main` is pushed at the end of a release. Never push a tag or another branch without the
  owner's OK.
- Every push is a fast-forward: `git fetch origin`, then
  `git merge-base --is-ancestor origin/<branch> <branch>`. Never force.

## When the owner changed something too
His majesty often edits files directly on GitHub (the README, for example) while an agent works.
Then `origin` has moved and the push is refused. In that case:
1. Fetch and read his changes.
2. Treat them as a prompt, not as a must-have. If they make sense, keep them exactly as he made
   them. If they are unpolished, you may improve them.
3. Never just delete his changes, and never force-push over them, unless he says so. Merge
   `origin/develop` into `develop` with `--no-ff`, resolve any conflicts and adapt his changes
   where needed.
4. Link what his text refers to. When his edits (README commits above all) mention a feature,
   spec, concept or guide that has a file in `md/` or `skills/` (syncing, profiles, the
   shortcut tree, setting up syncing, ...), add a Markdown link to that file next to his words,
   e.g. `([how it works](md/sync_concept.md))`. Find the file with
   `grep -ril "<word>" md/ skills/`. Link only files that exist on the branch, and keep his
   wording. Do this also when his commit merges without a conflict.
5. Run the tests, check the push is a fast-forward, then push.
6. Tell him what you kept, what you changed and which links you added.
