---
name: release
description: Build and ship the next OneCoat release on a git-flow release branch (CHANGES, version bump, zip, Nix debug build, screenshots of every change, .deb) after the code changes are done and committed. Use when the owner says "release".
---

# Release OneCoat

Use this when the bugfixes or features are already in the code. A release adds no new code.
If you are in doubt, stop and ask. A broken release costs more than a question does.

## Hard rules (the owner's)
- **Git flow** (Vincent Driessen; INTENTIONS 156) in `/home/user/onecoat`, a clone of
  g14p/onecoat (the owner's repo; the crate is the repo root): `develop` is the bleeding edge,
  `main` holds only releases, one merge commit and one tag `vX` per release. A release is made
  on a branch `release/X` from `develop` (step 0) and merged into both at the end (step 9).
- Push only to g14p/onecoat (`origin`), never to any other repository. Push `develop` without
  asking whenever a feature, bugfix or release branch was merged into it locally. **Every
  release is merged into `main`** and `main` is pushed without asking at the end of the release
  (step 9; INTENTIONS 158). Never push another branch on your own. Nobody pushes the tag `vX`:
  CI creates it with the GitHub Release when `main` arrives with a new version (INTENTIONS 182). If the stop hook nags about those, decline in one line
  and cite the owner's rule.
- `rm` only literal paths or `"${VAR:?}"`. Never `rm -rf $VAR/…` with a bare variable.
- Order (the owner's): **1. send the zip** (the owner builds from it), **2. build the Nix debug
  build** to prove it builds, **3. send screenshots** that show every feature and bugfix of this
  release working, **4. build and send the .deb**.
- **No commit with failing tests** (the owner's). The release commit is made only by
  `tools/release/commit.sh`, which refuses to commit unless every test and clippy pass.
  Any other commit during a release (a fix from step 6 or 7) runs `cargo test` first and is
  made only if its exit code is 0, checked on its own, not through a pipe.
- Every push is a fast-forward (`git fetch origin`, then `git merge-base --is-ancestor
  origin/<branch> <branch>`); never force. If `origin` moved because the owner edited on
  GitHub, follow "When the owner changed something too" in `AGENTS.md`.
  Pushing `main` with a version that has no tag yet makes GitHub Actions build the .deb, create the
  tag `vX` and a GitHub Release (`.github/workflows/ci.yml`, `md/BUILD.md`, INTENTIONS 182).
- The xnotes app (shardulvs/xnotes-android, not the owner's) is only a reference for porting.
  When you need it, clone it into the scratchpad (`git clone --depth 1
  https://github.com/shardulvs/xnotes-android.git $S/xnotes`; drop `--depth 1` for history).
  Never commit into it or push to it. Until Dec 14 OneCoat lived in its subfolder
  `onecoat-viewer/` on the local branch `xnote-smart-sync`; that history is on g14p/onecoat.
- Build and test without debug info (`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
  CARGO_INCREMENTAL=0`); with it, the test build is about 20 GB and fills the container.
- Report the container's free disk space (`df -h /home | tail -1`) at the end of every answer.
- Never put the owner's e-mail address anywhere.
- Commit messages end with the attribution lines that the system reminder gives.

## Variables
```bash
V=/home/user/onecoat                   # git root = the crate; cargo, tests and nix run here
S=<your scratchpad dir>                # release folders live here, NOT in the repo
X=0.44.0  PREV=0.43.0                  # new / previous version; folder tag: 044 / 043
```
Choose the version: by default bump the minor (0.43.0 → 0.44.0). A release with only small fixes
may be a patch (0.43.1) if the owner says so.

## 0. Start the release branch
```bash
cd $V && git status --short            # must be empty; finish or merge open feature branches first
git switch develop && git fetch origin && git merge --ff-only origin/develop
git switch -c release/X develop
```
Everything until step 9 happens on `release/X`, including fixes found in steps 6 to 8.

## 1. Check the tree is green (all three must pass)
```bash
cd $V && export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test --no-fail-fast 2>&1 | grep -E "^test result|FAILED|panicked" | sort | uniq -c
mkdir -p /dev/shm/oc-tmp && TMPDIR=/dev/shm/oc-tmp cargo test --no-fail-fast -- --test-threads=1 2>&1 | grep -E "FAILED|panicked"
cargo clippy --all-targets 2>&1 | grep -E "^(warning|error)" | sort | uniq -c
```
The single-thread `/dev/shm` run copies how the Nix sandbox runs the tests. A test that passes
here but fails there depends on timing or order. Fix the test (see `skills/bugfix.md`). Never
add sleeps.

## 2. md/CHANGES.md (enforced by `tests/about.rs`)
Add `## X` at the top, above `## PREV`. List one bullet per change that a user can notice,
written for a user: what they can do now, not how it works inside. Under each bullet put a `de:`
line with the same sentence in German (use du, not Sie). Read `git log --oneline vPREV..` or the
commits since the last "Release PREV" commit to collect the changes. Copy the style of the
existing sections.
```
## 0.44.0
- Hold Shift+E to erase; let go and the tool before comes back.
  de: Umschalt+E gedrückt halten zum Radieren; loslassen bringt das Werkzeug davor zurück.
```

## 3. Bump the version and commit
- `Cargo.toml` line 3: `version = "X"`.
- `Cargo.lock`: the `[[package]] name = "onecoat-viewer"` entry, its `version` line. Edit only
  that one line. Do not run `cargo update`.
- Commit only through `tools/release/commit.sh` (last item below): it runs every test and
  clippy and commits only when all pass.
- **`flake.lock`** pins nixpkgs and crane, so the owner's `nix run .` uses the same recipe as your
  build (the same store path; needed for sharing builds and for `--rebuild` checks, INTENTIONS 150).
  Update it only when necessary: a new Rust or crate needs a newer compiler, a library bug or
  security fix in nixpkgs, or the pin is older than about three months. Then:
  `nix flake lock --override-input nixpkgs 'git+https://github.com/NixOS/nixpkgs?ref=nixos-unstable&shallow=1' --override-input crane 'git+https://github.com/ipetkov/crane?shallow=1'`
  (git URLs: the container cannot use `github:` ones), the full check and the Nix debug build, and one line in CHANGES ("Built with
  nixpkgs of DATE"). Otherwise leave it unchanged. Never edit it by hand.
- Commit: `tools/release/commit.sh X "<the attribution lines>"`. It checks the version and the
  CHANGES heading, runs the whole test suite and clippy, and commits "Release X" only if all
  pass; otherwise it prints the failures and "NOT COMMITTED". Fix them and run it again.
  **Never commit a release by hand**, never `--amend` a release commit past the script, and never
  chain `cargo test … | grep … && git commit`: the pipe reports grep's exit code, so a failing
  test still commits (this happened in 0.44.0, the owner's rule: no commit with failing tests).

## 4. Release folder → zip
The outer folder holds files from outside the crate (LICENSE, docs, sample-notes, the outer
README). Copy it from the previous release and replace only the crate:
```bash
cp -a $S/relPREVTAG $S/relXTAG && mv $S/relXTAG/onecoat-viewer-PREV $S/relXTAG/onecoat-viewer-X
D=$S/relXTAG/onecoat-viewer-X
rm -rf "${D:?}/onecoat-viewer"
(cd $V && git archive --prefix=onecoat-viewer/ HEAD | tar -x -C "$D")
```
If `$S/relPREVTAG` is gone (fresh container), rebuild it from the previous zip, which is still in
`$V/dist/onecoat-viewer-PREV.zip`:
```bash
mkdir $S/relPREVTAG && cd $S/relPREVTAG && unzip -q $V/dist/onecoat-viewer-PREV.zip
```
`dist/` is not in git, so a new container has no previous zip at all, and the GitHub Release
holds only the .deb (seen Dec 17 with 0.49.0: the old outer folder with sample notes was lost).
Then rebuild a plain outer folder: `mkdir -p $D`, `git archive` as above, `cp $V/LICENSE $D/`, and
write `$D/README.md` anew (`# OneCoat X`, two lines on what OneCoat is and that the program, its
README, `md/BUILD.md` and `md/CHANGES.md` are in `onecoat-viewer/`, then the `New in X:` paragraph).
Tell the owner that the outer folder was rebuilt.
Then edit the outer `$D/README.md`:
- line 1 becomes `# OneCoat X`;
- add a `New in X:` paragraph just **before** the existing `New in PREV:` paragraph
  (`grep -n "^New in" $D/README.md`). It is a short prose summary of the CHANGES bullets, in
  English only.

Zip it and send it:
```bash
(cd $S/relXTAG && zip -qr $V/dist/onecoat-viewer-X.zip onecoat-viewer-X)
```
Send `$V/dist/onecoat-viewer-X.zip` with SendUserFile (status `normal`) **now, before the Nix
build**. The owner builds from it.

## 5. Free disk, unpack a clean copy
```bash
rm -rf "${S:?}/relPREVTAG" "${S:?}"/unz0*      # old release and unpacked folders
rm -rf "${V:?}/target/debug"                    # the biggest item (several GB)
mkdir $S/unzXTAG && cd $S/unzXTAG && unzip -q $V/dist/onecoat-viewer-X.zip
cd onecoat-viewer-X/onecoat-viewer && git init -q && git add -A   # flakes only see tracked files
```

## 6. Nix debug build (it runs the whole test suite inside)
Run it from inside `$S/unzXTAG/onecoat-viewer-X/onecoat-viewer`. `flake.lock` pins the inputs
(as git URLs the container can fetch), so no overrides are needed:
```bash
nix build .#debug -L -o result-debug > $S/nixdbg.log 2>&1; echo debug $?
grep -oE "[0-9]+ passed; [0-9]+ failed" $S/nixdbg.log | awk '{p+=$1;f+=$3}END{print p,f}'
```
It takes a long time. Run it in the background (`run_in_background`) and wait for the
notification. Do not poll with sleep. It must exit 0 with 0 failed. The release build
(`nix build .`) is the owner's, from the zip. A test that fails only here:
`grep -B5 -A30 "panicked" $S/nixdbg.log`, then fix it (bugfix skill), commit, and **start again
at step 4**, using the same version number with the zip rebuilt.

## 7. Screenshots of every change (from the Nix debug binary)
List every bullet of this release's md/CHANGES.md section. For each one, drive the app built in
step 6 with the live-check harness (`skills/bugfix.md` §4) and take a screenshot that shows it
working: a feature in use, a bug's old trigger now behaving right.
```bash
export ONECOAT_BIN=$PWD/result-debug/bin/.onecoat-viewer-wrapped   # the ELF; bin/onecoat-viewer is a shell wrapper the harness loader cannot run
export LC=$S/lcXTAG; mkdir -p $LC/vault; cp tests/fixtures/basic.xnote $LC/vault/
. $V/tools/livecheck/env.sh; start $LC/vault   # drive it, then: shot ch1-<short-name>
```
Look at every screenshot with Read before you send it. A bullet that can't be seen (a speed-up,
a file-format fix) gets a one-line note instead of a picture. Send all of them in one SendUserFile
call, with a caption that maps each file to its CHANGES bullet. If one shows the change is not
working, stop and fix it (bugfix skill), then start again at step 4. Use only test fixtures,
never the owner's private notes. `stop` the app afterwards.

## 8. Build and send the .deb
From `$V` (needs Docker; start `dockerd` in the background if `docker info` fails):
```bash
CA_BUNDLE=/root/.ccr/ca-bundle.crt tools/deb/build.sh > $S/deb.log 2>&1; echo deb $?     # → $V/dist/onecoat-viewer_X-1_amd64.deb
CA_BUNDLE=/root/.ccr/ca-bundle.crt tools/deb/test.sh dist/onecoat-viewer_X-1_amd64.deb > $S/debtest.log 2>&1; echo debtest $?
```
`test.sh` installs it in Debian 12, Debian 13 and Ubuntu 24.04 and starts it there. Both must exit
0. In this container both need `CA_BUNDLE` (the proxy's CA): without it cargo in the build image
cannot fetch crates ("self-signed certificate in certificate chain") and apt in the test images
fails, so every image reports FAIL. A failed build can leave an empty *directory* named like the
.deb in `dist/`; the next build then fails with "Is a directory": `rmdir` it (seen in 0.45.0). Then send the .deb with SendUserFile (status `normal`, display `attach`).

## 9. Finish the release (git flow)
Only after steps 6 to 8 passed. Both merges carry the attribution lines.
```bash
git switch main && git merge --no-ff release/X -m "Release X" -m "<attribution lines>"
git switch develop && git merge --no-ff release/X -m "Merge release/X into develop" -m "<attribution lines>"
git branch -d release/X
git fetch origin && git merge-base --is-ancestor origin/main main && git merge-base --is-ancestor origin/develop develop
git push origin main develop            # both without asking (INTENTIONS 158)
```
No `git tag` and no tag push: the push of `main` starts the CI release, which creates `vX` itself
(INTENTIONS 182). A local tag would only differ from the one CI makes.
`main` only ever gets these merges (and hotfix merges), so its tree is exactly the tested release.

## 10. Report (short), then hand the publishing to the owner
Give the version, the commit hash, the zip and .deb names, the test count of the debug build
(`debug 753/0`), the .deb check result, that `main` and `develop` are pushed, and the free disk
space.

**CI publishes the release itself** (INTENTIONS 182). The push of `main` in step 9 starts
`.github/workflows/ci.yml`; since `Cargo.toml` has a version without a tag, it runs the tests, the
Nix debug build, builds and checks the .deb, then creates the tag `vX` at that `main` commit and
the GitHub Release with the CHANGES notes. His majesty runs nothing. End the report by telling him
to look at the release on the GitHub Releases page, https://github.com/g14p/onecoat/releases/tag/vX
(it appears once CI has finished, roughly half an hour). Never give him `gh run watch` or
`gh release view` (INTENTIONS 175). If he asks how the run went, check it yourself with REST, e.g.
`gh api repos/g14p/onecoat/actions/runs?per_page=3` (gh's GraphQL commands are refused from the
container).

**Only the newest release counts** (INTENTIONS 181). Never list or make up tags for older releases
that have none: a missing old release is not a problem.

**Fallback, only if CI did not publish it** (he tells you, or the run failed for a reason other
than the code), or for a `main` whose `ci.yml` predates INTENTIONS 182 (0.48.0 and older): give him
the tag commands for the newest release only. Introduce them with exactly: "go into the onecoat git
folder and there run the command:", each in its own `bash` block. He already has a clone; no
`clone`, no `cd`. `git pull` fetches first, which brings the release commit (without it the tag
command fails with "not a valid object name"); no separate `git fetch origin` (Dec 16):
```bash
git pull --ff-only
```
```bash
git tag -a vX <main hash> -m "OneCoat X" && git push origin vX
```
(`git push origin vX`, not `git push --tags`: only this release's tag goes up, so only its build
starts; INTENTIONS 179.) If CI still does not publish, he publishes it by hand with the .deb sent
in step 8:
```bash
awk '/^## X$/{f=1;next} /^## /{f=0} f' md/CHANGES.md > notes.md && gh release create vX onecoat-viewer_X-1_amd64.deb --repo g14p/onecoat --title "OneCoat X" --notes-file notes.md
```
Never try to push the tag or create the release through the API from the container instead.

## Hotfix (a bug in the released version that can't wait)
`git switch -c hotfix/X main` (X = patch bump, e.g. 0.45.1), fix it test-first (bugfix skill), add
the CHANGES section, bump the version and commit with `tools/release/commit.sh`, then steps 4 to
10 as above, with `hotfix/X` in place of `release/X`.

## Known traps
- **Releases are immutable** (his majesty turned it on, Dec 18; INTENTIONS 185). Once a GitHub
  Release is published (from Dec 18 on; older ones stay editable), its tag `vX` can't be moved or deleted, and its assets (the .deb) can't be
  added, replaced or removed. So:
  - a broken or incomplete release is never redone under the same version: bump to the next patch
    version and make a hotfix (above);
  - never add a .deb to a published release by hand or through the API; it must be in the CI run
    that publishes it;
  - CI is fine as it is: `softprops/action-gh-release@v2` creates a draft, uploads the .deb, then
    publishes (draft → published is the only moment assets can go up). Don't split the upload into
    a later step, and don't set `draft: false` / `prerelease: true` without checking this again.
  - A CI run that fails before the release step leaves nothing behind: fix on develop, release the
    next patch version. A failed run that left a draft can simply be re-run.
- `git push origin vX` from the cloud container fails with `HTTP 403` / "unexpected disconnect":
  the session's git proxy lets branches through but refuses tags (seen Dec 14 with v0.44.0). Don't
  work around it through the GitHub API. Since INTENTIONS 182 CI makes the tag, so this matters
  only for the fallback in step 10.
  CI builds the .deb and the GitHub Release only for commits that contain `.github/workflows/ci.yml`
  (0.45.0 on); for older ones, send the .deb so the owner can attach it to the release by hand (possible only
  for releases published before immutability was turned on, Dec 18).
- `nix build` "GitHub access … not enabled": `flake.lock` is missing or not `git add`ed, or you
  used `--inputs-from` or `nix flake update`. Lock with git URLs as in step 3.
- Nix ignores files git doesn't know about: always `git init && git add -A` in the unpacked copy.
- `tests/about.rs` fails: the CHANGES heading doesn't match Cargo.toml exactly, or a bullet has
  no `de:` line, or a bullet uses a letter the window font lacks (e.g. `→`; write "View ribbon" instead).
- Out of disk: build the tests with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` (1.4 GB instead
  of 13 GB for the 77 test binaries). Delete `target/debug`, `target/deb`, old `$S/unz*`, `$S/rel*` and `result*` links. Deletes still
  work while writes fail.
- Don't edit files inside the unpacked copy to "fix" a build. Fix them in `$V`, commit, and
  repackage.
