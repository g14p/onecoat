#!/usr/bin/env bash
# Commit the release, but only when every test passes (release skill, step 3).
# Usage: tools/release/commit.sh X "<attribution lines>"
# It stages the whole repo (the crate is the repo root), runs the whole test suite and clippy on exactly that tree, and
# commits only if cargo exits 0, clippy is clean and the version in Cargo.toml is X.
# Never wrap the test run in a pipe before `&&`: a pipe takes the exit code of its last part
# (e.g. grep), so a failing test would still lead to a commit.
set -euo pipefail
X=${1:?usage: commit.sh VERSION ATTRIBUTION}
ATTR=${2:?usage: commit.sh VERSION ATTRIBUTION}
cd "$(dirname "$0")/../.."                  # the crate
R=$(git rev-parse --show-toplevel)

grep -qx "version = \"$X\"" <(sed -n 3p Cargo.toml) || { echo "Cargo.toml line 3 is not version = \"$X\""; exit 1; }
grep -qx "## $X" md/CHANGES.md || { echo "md/CHANGES.md has no '## $X' section"; exit 1; }

export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
LOG=$(mktemp)
if ! cargo test --no-fail-fast >"$LOG" 2>&1; then
    grep -E "FAILED|panicked" "$LOG" | head -40
    echo "NOT COMMITTED: tests fail (full log: $LOG)"; exit 1
fi
if cargo clippy --all-targets 2>&1 | grep -qE "^(warning|error)"; then
    echo "NOT COMMITTED: clippy reports warnings or errors"; exit 1
fi
grep -E "^test result" "$LOG" | awk '{p+=$4;f+=$6}END{print "tests:",p,"passed,",f,"failed"}'

git -C "$R" add -A
git -C "$R" commit -q -m "Release $X

$ATTR"
git -C "$R" log --oneline -1 | cat
