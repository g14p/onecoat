# OneCoat

![OneCoat in use: browsing folders, importing a PDF, split view, writing on the PDF, typing, moving strokes](md/demo.gif)

## What is OneCoat?

OneCoat is a desktop client for the [xnotes Android app](https://github.com/shardulvs/xnotes-android)
by shardulv. It is written in Rust.

## What does OneCoat focus on?
- always using the .xnote file format for notes or a subset of it (extensions only relate to how notes are organized and shown)
- offer improved syncing compared to xnotes (three way merge and all that stuff)
- purvey the feeling of creative freedom and full control in a note taking app (by using onenotes style in UI and offering a vim styled keyboard driven workflow alongside onenote typic shortcuts -> see profiles) 


## Status
Okayish.
You can already use OneCoat for your university notes, and it usually feels quite snappy. Some
features may be missing and bugs may occur. For example, releases before 0.43 could not drag and
drop strokes onto another page or note. The author didn't notice, because they usually do that in the Android client.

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

The [tutorials](md/tutorials.md) show how to [sync your phone and PC](md/setup-syncing.md).
The [long README](md/LONG-README.md) covers building, running, syncing and every feature.
[BUILD.md](md/BUILD.md) explains the tests, the builds, debugging, how long each takes and
what can be deleted.
