# OneCoat

![OneCoat in use: browsing folders, importing a PDF, split view, writing on the PDF, typing, moving strokes](md/demo.gif)

## What is OneCoat?

OneCoat is a desktop client , vibecoded in Rust,  for the [xnotes Android app](https://github.com/shardulvs/xnotes-android)
by shardulv.

## What does OneCoat focus on?
- **Always the .xnote format** (or a subset of it) for notes. OneCoat's extensions only change
  how notes are organized and shown.
- **Better syncing than xnotes**, with three-way merges of changes ([how it works](md/sync_concept.md),
  [setting it up](md/setup-syncing.md)).
- **The feeling of creative freedom and full control** in a note-taking app: a OneNote-style
  UI, and a vim-style keyboard-driven workflow alongside OneNote's usual shortcuts (see
  [profiles](md/profile.md) and the [shortcut tree](md/shortcut_tree.md)).

## Status
Okayish.
You can already use OneCoat for your university notes, and it usually feels quite snappy. Some
features may be missing and bugs may occur. For example, releases before 0.43 could not drag and
drop strokes onto another page or note. The author didn't notice, because his majesty usually does that in the Android client.

## Platforms

Linux only for now. Actively supported desktops: **KDE Plasma** and **GNOME**.

| System | How |
|---|---|
| Debian, Ubuntu and other Debian-based systems | the `.deb` package |
| NixOS | the flake (`nix run .`) |
| Arch-based systems | `make install`, fixed on demand |

## License

Free software under the [GNU GPL v3](LICENSE). Notices for bundled third-party parts are in
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

## More

The [tutorials](md/tutorials.md) show how to [sync your tablet and PC](md/setup-syncing.md).
The [long README](md/LONG-README.md) covers building, running, syncing and every feature.
[BUILD.md](md/BUILD.md) explains the tests, the builds, debugging, how long each takes and
what can be deleted.
