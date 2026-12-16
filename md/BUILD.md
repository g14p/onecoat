# Building, testing and debugging OneCoat

Every command runs in the crate folder (the one with `Cargo.toml`). The times were measured on
a 4-core Linux machine (Dec 14, version 0.44.0); a laptop with more cores is quicker.

## The short version

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
```

```bash
cargo test
```

```bash
cargo run -- ~/Nextcloud/Notes
```

The first line keeps the test build at about **3 GB instead of about 20 GB**. Leave it out only
when you need a debugger (see *Debugging*).

## Running the tests

| Command | What it does | Time |
|---|---|---|
| `cargo test` | all tests (about 760, in `tests/*.rs` and inside `src/`) | **31 s** once built |
| `mkdir -p /dev/shm/oc-tmp && TMPDIR=/dev/shm/oc-tmp cargo test -- --test-threads=1` | the same tests one after another, temp files in memory; catches tests that only pass by luck of timing | **41 s** once built |
| `cargo test --test sync` | only the tests in `tests/sync.rs` | seconds |
| `cargo test --test sync merge_` | only the tests in that file whose name contains `merge_` | seconds |
| `cargo clippy --all-targets` | lints (warnings don't fail it, errors do) | about a minute once built |
| `make test` | `cargo test --locked` | as `cargo test` |

Building the tests takes longer than running them:

| Situation | Build time |
|---|---|
| nothing built yet (fresh clone) | the libraries (egui, the PDF renderer, …) compile first; not measured, expect 10 min or more |
| libraries built, OneCoat's own files deleted (`cargo clean -p onecoat-viewer`) | **4 min 45 s** |
| a small change in one file (`src/sync/text.rs`) | OneCoat recompiles and the test programs relink: **29 s** |

Every file in `tests/` is linked as its own program (76 of them, plus the unit tests), each with
the whole of OneCoat and egui inside. That is why the test build is big and why the link step
dominates.

A commit for a release goes through `tools/release/commit.sh VERSION`, which runs both test runs
above and refuses to commit when one fails.

## Building

| Build | Command | Output | Time | Size |
|---|---|---|---|---|
| debug (try changes) | `cargo build` / `cargo run -- FOLDER` | `target/debug/onecoat-viewer` | about the test build | part of `target/debug/` |
| release (optimized, for daily use) | `cargo build --release` or `make` | `target/release/onecoat-viewer` | not measured; several times the debug build (`lto = "thin"`) | a few GB in `target/release/` |
| install for your user | `make install` (`make uninstall` removes it) | `~/.local/bin`, `~/.local/share` | the release build | |
| Nix, debug | `nix build .#debug` / `nix run .#debug -- FOLDER` | `/nix/store/…-onecoat-viewer-0.44.0` (`result` link) | **131 s** with the libraries already in the Nix store; runs all tests too | |
| Nix, release | `nix build` / `nix run . -- FOLDER` | `/nix/store/…` | over 10 min on 4 cores (optimized + link-time optimization, then all tests optimized again) | |
| .deb | `tools/deb/build.sh` or `make deb` (needs Docker) | `dist/onecoat-viewer_VERSION-1_amd64.deb` | not measured; a release build inside Debian 12 | `target/deb/` a few GB, the .deb about 25 MB |
| .deb check | `tools/deb/test.sh dist/onecoat-viewer_VERSION-1_amd64.deb` | nothing: installs and starts it in Debian 12, Debian 13 and Ubuntu 24.04 | a few minutes (downloads the images once) | Docker images about 100 MB each |

The Nix builds don't share anything with `target/`: Nix builds in a clean sandbox and keeps the
libraries in the Nix store, rebuilt only when `Cargo.lock` changes. Only the files listed in
`flake.nix` (`src`, `tests`, `assets`, `fonts`, `icons`, `md/CHANGES.md`, …) go in, so editing
the README never rebuilds.

## GitHub Actions

`.github/workflows/ci.yml` runs on GitHub:

- **every push to `main` or `develop` and every pull request:** both test runs and clippy (with the libraries
  cached between runs);
- **a release**, that is a push to `main` whose `version` in `Cargo.toml` has no tag `vX` yet: also
  the Nix debug build, the .deb and its check, then the tag `vX` at that commit and a GitHub Release
  with the .deb and that version's section of `md/CHANGES.md` (INTENTIONS 182). Nobody pushes the
  tag by hand. A pushed version tag (`git push origin v0.45.0`) still works as a fallback; it must
  match `version` in `Cargo.toml`.

Branches follow git flow (INTENTIONS 156): `develop` is the bleeding edge, `main` gets only
releases, and each release on `main` carries its tag. Agents push `develop` after every local
merge of a feature or bugfix branch; every release is merged into `main`, which is then pushed. They push only to
g14p/onecoat.

The **Actions** tab on GitHub shows each run and its log; **Run workflow** there starts the tests
and the Nix build by hand.

## Debugging

- **What the app receives:** `ONECOAT_DEBUG=1 cargo run -- FOLDER` prints keys, wheel and
  file-dialog events to the terminal. This is the first thing to send with a bug report.
- **A panic:** `RUST_BACKTRACE=1 cargo run -- FOLDER` prints where it happened.
- **A failing test:** `cargo test --test FILE NAME -- --nocapture` shows the test's own output.
- **A debugger (gdb / lldb, or VS Code with CodeLLDB):** build *without* the
  `CARGO_PROFILE_DEV_DEBUG=0` line, so the program has full debug info, then
  `rust-gdb target/debug/onecoat-viewer`. Remember it makes the test build about 20 GB.
- **Settings on this computer:** `~/.config/onecoat/` (`settings.json`, `viewer.json` with the
  recent folders, `metrics.json`). Deleting the folder starts OneCoat fresh.
- **Narrowing down a cause:**
  - `ONECOAT_NO_PORTAL=1` uses the built-in file dialog instead of the desktop's;
  - `ONECOAT_GPU_BREAK=1` makes "Use GPU for strokes" fail on purpose, to test the fallback;
  - `ONECOAT_FONTS=DIR` and `ONECOAT_ICONS=DIR` load fonts and icons from another folder.
- **Seeing it on a virtual screen:** `tools/livecheck/env.sh` starts OneCoat on an invisible X
  screen, clicks and types with xdotool and takes screenshots (usage in the file's header).

## What builds create, and what you can delete

Everything below is rebuilt on demand, so all of it is safe to delete. The costs are build time
and, for the Nix store, downloads.

| Path | Made by | Size | Delete with |
|---|---|---|---|
| `target/debug/deps/` | `cargo build`, `cargo test` | **3 GB** without debug info, **18–20 GB** with it; grows with every build that changes the code, because old test programs stay | `cargo clean -p onecoat-viewer` (keeps the compiled libraries, so the next build takes about 5 min instead of 10+) |
| `target/debug/incremental/` | debug builds without `CARGO_INCREMENTAL=0` | 0.5–1 GB | `rm -rf target/debug/incremental` |
| `target/debug/examples/` | `cargo test` and `cargo build --examples` (benchmarks and tools in `examples/`) | about 1.8 GB | `rm -rf target/debug/examples` |
| `target/debug/build/` | build scripts of the libraries | about 150 MB | with `cargo clean` |
| `target/release/` | `cargo build --release`, `make` | a few GB | `rm -rf target/release` |
| `target/deb/` | `tools/deb/build.sh` (its own build and Cargo cache) | a few GB | `rm -rf target/deb` |
| `target/` (all of it) | all of the above | | `cargo clean` (everything, libraries included) |
| `dist/` | `tools/deb/build.sh` | about 25 MB per .deb | delete old .debs by hand |
| `result`, `result-debug` | `nix build` | links only | `rm result result-debug`, then the store path can go |
| `/nix/store/` | Nix builds and `nix develop` | 6–7 GB with the toolchain and libraries | `nix-collect-garbage` (removes what no `result` link or profile still uses) |
| `~/.cargo/registry/` | Cargo downloads | a few hundred MB | `rm -rf ~/.cargo/registry/cache` (downloads again when needed) |
| Docker images (`rust:…-bookworm`, `debian:12`, …) | the .deb scripts | about 1.5 GB for the Rust image | `docker image prune -a` |

## Making builds faster

- **No debug info** (the `export` line at the top): smaller files, much faster linking. The
  biggest single win.
- **A faster linker:** install `mold` and build with
  `RUSTFLAGS="-C link-arg=-fuse-ld=mold" cargo test`. Linking the ~80 test programs is most of a
  rebuild. Changing `RUSTFLAGS` rebuilds everything once.
- **Run only what you need:** `cargo test --test FILE` builds and runs one test program instead
  of all of them; `cargo check` (no program at all) is the quickest way to see compile errors.
- **Don't clean more than needed:** `cargo clean -p onecoat-viewer` instead of `cargo clean`
  keeps the libraries, which take the longest to build.
- **Leave the libraries optimized** (`[profile.dev.package."*"] opt-level = 3` in `Cargo.toml`):
  it costs time once, but debug builds then render PDFs at nearly release speed.
- **Use the debug Nix build to check** (`nix build .#debug`, 131 s) and the release one
  (`nix build`, 10+ min) only for the program you keep.
- **Let GitHub build:** pushing to `develop` runs the tests there (see *GitHub Actions*), so your own
  machine doesn't have to.
