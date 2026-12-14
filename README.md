# OneCoat

![OneCoat in use: browsing folders, importing a PDF, split view, writing on the PDF, typing, moving strokes](md/demo.gif)

## What is OneCoat?

OneCoat is a desktop client , vibecoded in Rust,  for the [xnotes Android app](https://github.com/shardulvs/xnotes-android)
by shardulv.

## What does OneCoat focus on?
- **Compatibility with .xnote format** When editing, OneCoat stays fully compatible with a subset of the xnotes
  format, and it opens every xnote file. There is no vendor lock-in by design: all note content
  is stored in the format of another open source app (xnotes Android).
- **The feeling of full control and freedom on a desktop client.** There will be no OneCoat android app: xnotes already is one.
  this is also reached by mimicking OneNote's UI
- **Keyboard driven workflow as an option but not a must**
- **Adding cloud syncing and change merging to the xnote experience** Other kinds of cloud folders should work as well.


## Look and profiles

OneCoat tries to look like OneNote. It has three user profiles:

- **Rentner**: for people who avoid computers;
- **Winlover**: for people used to Windows software;
- **Developer**: somewhat vim-like behaviour through a [shortcut tree](md/shortcut_tree.md).
  The tree is not perfectly organized yet.

## Status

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
