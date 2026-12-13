---
name: release
description: Build and ship the next OneCoat release (CHANGES, version bump, zip, Nix debug and release builds) after the code changes are done and committed. Use when the owner says "release".
---

# Release OneCoat

Use this when the bugfixes or features are already in the code. A release adds no new code.
If you are in doubt, stop and ask. A broken release costs more than a question does.

## Hard rules (the owner's)
- **Never `git push`.** Commit locally on branch `xnote-smart-sync`. The stop hook nags about
  unpushed commits. Decline that in one line, citing the owner's rule.
- `rm` only literal paths or `"${VAR:?}"`. Never `rm -rf $VAR/…` with a bare variable.
- Send the zip **before** you start the Nix builds.
- Report the container's free disk space (`df -h /home | tail -1`) at the end of every answer.
- Never put the owner's e-mail address anywhere.
- Commit messages end with the attribution lines that the system reminder gives.

## Variables
```bash
R=/home/user/xnotes-android            # git root
V=$R/onecoat-viewer                    # the crate; cargo, tests and nix run here
S=<your scratchpad dir>                # release folders live here, NOT in the repo
X=0.44.0  PREV=0.43.0                  # new / previous version; folder tag: 044 / 043
```
Choose the version: by default bump the minor (0.43.0 → 0.44.0). A release with only small fixes
may be a patch (0.43.1) if the owner says so.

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

## 2. CHANGES.md (enforced by `tests/about.rs`)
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
- `cargo test --test about` must now pass.
- **`flake.lock`** pins nixpkgs and crane, so the owner's `nix run .` uses the same recipe as your
  build (the same store path; needed for sharing builds and for `--rebuild` checks, INTENTIONS 150).
  Update it only when necessary: a new Rust or crate needs a newer compiler, a library bug or
  security fix in nixpkgs, or the pin is older than about three months. Then:
  `nix flake lock --override-input nixpkgs 'git+https://github.com/NixOS/nixpkgs?ref=nixos-unstable&shallow=1' --override-input crane 'git+https://github.com/ipetkov/crane?shallow=1'`
  (git URLs: the container cannot use `github:` ones), the full check and both Nix builds, and one line in CHANGES ("Built with
  nixpkgs of DATE"). Otherwise leave it unchanged. Never edit it by hand.
- `git -C $R add -A onecoat-viewer && git -C $R commit -m "Release X"` plus the attribution lines.

## 4. Release folder → zip
The outer folder holds files from outside the crate (LICENSE, docs, sample-notes, the outer
README). Copy it from the previous release and replace only the crate:
```bash
cp -a $S/relPREVTAG $S/relXTAG && mv $S/relXTAG/onecoat-viewer-PREV $S/relXTAG/onecoat-viewer-X
D=$S/relXTAG/onecoat-viewer-X
rm -rf "${D:?}/onecoat-viewer"
(cd $R && git archive HEAD onecoat-viewer | tar -x -C "$D")
```
If `$S/relPREVTAG` is gone (fresh container), rebuild it from the previous zip, which is still in
`$R/dist/onecoat-viewer-PREV.zip`:
```bash
mkdir $S/relPREVTAG && cd $S/relPREVTAG && unzip -q $R/dist/onecoat-viewer-PREV.zip
```
Then edit the outer `$D/README.md`:
- line 1 becomes `# OneCoat X`;
- add a `New in X:` paragraph just **before** the existing `New in PREV:` paragraph
  (`grep -n "^New in" $D/README.md`). It is a short prose summary of the CHANGES bullets, in
  English only.

Zip it and send it:
```bash
(cd $S/relXTAG && zip -qr $R/dist/onecoat-viewer-X.zip onecoat-viewer-X)
```
Send `$R/dist/onecoat-viewer-X.zip` with SendUserFile (status `normal`) **now, before the Nix
builds**.

## 5. Free disk, unpack a clean copy
```bash
rm -rf "${S:?}/relPREVTAG" "${S:?}"/unz0*      # old release and unpacked folders
rm -rf "${V:?}/target/debug"                    # the biggest item (several GB)
mkdir $S/unzXTAG && cd $S/unzXTAG && unzip -q $R/dist/onecoat-viewer-X.zip
cd onecoat-viewer-X/onecoat-viewer && git init -q && git add -A   # flakes only see tracked files
```

## 6. Nix builds (they run the whole test suite inside)
Run both from inside `$S/unzXTAG/onecoat-viewer-X/onecoat-viewer`. `flake.lock` pins the inputs
(as git URLs the container can fetch), so no overrides are needed:
```bash
nix build .#debug -L -o result-debug > $S/nixdbg.log 2>&1; echo debug $?
nix build . -L > $S/nixrel.log 2>&1; echo release $?
for f in $S/nixdbg.log $S/nixrel.log; do grep -oE "[0-9]+ passed; [0-9]+ failed" $f | awk '{p+=$1;f+=$3}END{print p,f}'; done
```
Each build takes a long time. Run each in the background (`run_in_background`) and wait for the
notification. Do not poll with sleep. Both must exit 0, and both counts must show the same number
passed with 0 failed. A test that fails only here: `grep -B5 -A30 "panicked" $S/nixrel.log`,
then fix it (bugfix skill), commit, and **start again at step 4**, using the same version
number with the zip rebuilt.

## 7. Report (short)
Give the version, the commit hash, the zip name, the test counts of both builds
(`debug 753/0, release 753/0`), and the free disk space.

## Known traps
- `nix build` "GitHub access … not enabled": `flake.lock` is missing or not `git add`ed, or you
  used `--inputs-from` or `nix flake update`. Lock with git URLs as in step 3.
- Nix ignores files git doesn't know about: always `git init && git add -A` in the unpacked copy.
- `tests/about.rs` fails: the CHANGES heading doesn't match Cargo.toml exactly, or a bullet has
  no `de:` line.
- Out of disk: delete `target/debug`, old `$S/unz*`, `$S/rel*` and `result*` links. Deletes still
  work while writes fail.
- Don't edit files inside the unpacked copy to "fix" a build. Fix them in `$V`, commit, and
  repackage.
