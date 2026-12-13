# What changes for macOS and Windows

OneCoat runs on **Linux** only for now; macOS and Windows may follow. Actively supported: KDE Plasma
and GNOME, on Debian-based systems and NixOS; other desktops and systems are fixed on demand
(INTENTIONS 149). This list names every place
that assumes Linux, and what each platform would need instead, so nothing is forgotten when
that work starts. Add to it whenever new code assumes Linux.

**Rule for new code:** anything that depends on the operating system (folders, programs,
the desktop) goes into `src/platform.rs` or calls it, with the Linux rule kept apart from
pure, tested logic. Then a port changes that file, not the whole app.

## Already in `src/platform.rs`

| What | Linux (now) | macOS | Windows |
|---|---|---|---|
| Home folder (`home`) | `$HOME` | `$HOME` | `%USERPROFILE%` |
| Downloads (`downloads`) | `XDG_DOWNLOAD_DIR` in `~/.config/user-dirs.dirs`, else `~/Downloads` | `~/Downloads` | Known Folder `FOLDERID_Downloads` |
| Where file dialogs start (`dialog_start`) | home | home | home |
| A path shown to people (`shown_path`) | `~/…` | `~/…` | as it is |
| File URL (`file_url`) | `file:///home/…` | same | `file:///C:/…`, `\` → `/` |
| Default browser (`open_in_browser`) | `xdg-mime query default x-scheme-handler/https` (else `xdg-settings`), its desktop entry's `Exec` | `open -b <bundle id>` of the `https` handler (LaunchServices) | the `http` handler's command (`HKCU\…\UrlAssociations\http\UserChoice`) |
| Web links in PDFs (`open_url`) | as `open_in_browser`, with the address; only http, https and mailto | the same | the same |
| When a file arrived here (`arrived_ms`, for twins: which of two moves was later) | `st_ctime` (inode change time) | `st_ctime` as well | no change time: the file's creation time |
| Bringing the browser to the front | **TODO** (INTENTIONS 149): on KDE the browser window opens but cannot take the focus from OneCoat; pass an xdg-activation token (`XDG_ACTIVATION_TOKEN`) | `open` activates it | `AllowSetForegroundWindow` before starting it |

## Still elsewhere (move into `platform.rs` when touched)

| Where | What it assumes | macOS | Windows |
|---|---|---|---|
| `src/recent.rs`, `src/settings.rs`, `src/usage.rs`, `src/metrics.rs` | settings, shortcut log and usage metrics in `$XDG_CONFIG_HOME/onecoat` (`~/.config/onecoat`) | `~/Library/Application Support/OneCoat` | `%APPDATA%\OneCoat` |
| `src/sync/history.rs` | history in `$XDG_DATA_HOME/onecoat` (`~/.local/share`) | `~/Library/Application Support/OneCoat` | `%LOCALAPPDATA%\OneCoat` |
| `src/finder.rs` | search index in `$XDG_CACHE_HOME` (`~/.cache`) | `~/Library/Caches/OneCoat` | `%LOCALAPPDATA%\OneCoat\Cache` |
| `src/files.rs` | deleting moves to the freedesktop.org trash (`~/.local/share/Trash`) | the Finder's trash (`NSFileManager trashItemAtURL`) | the Recycle Bin (`SHFileOperation` / `IFileOperation`) |
| `src/desktop.rs` | installs an icon and a `.desktop` entry so the launcher finds OneCoat | an app bundle's `Info.plist` and icon | a Start menu shortcut, icon in the `.exe` |
| `src/pinch.rs` | touchpad pinch from Wayland pointer gestures or XInput 2.4 | winit reports pinch itself | winit / precision touchpad gestures |
| `src/app.rs` (`ask`, `file_dialog`) | the desktop's file dialog through xdg-desktop-portal (needs `DBUS_SESSION_BUS_ADDRESS`), else the built-in browser | `rfd` uses the native dialog; drop the D-Bus check | same |
| `src/browse.rs` (`places`) | places of the built-in browser: home and the usual cloud folders | add `/Volumes` | drive letters |
| `src/app.rs` (input log, debug) | reads `XDG_SESSION_TYPE`, `XDG_CURRENT_DESKTOP`, `WAYLAND_DISPLAY` | — | — |
| `src/app.rs` (input log "Save log") | writes into `$HOME` | fine | `%USERPROFILE%` |
| `src/flowview.rs` | fonts looked up under `$HOME` | fine | `%USERPROFILE%` |
| `src/main.rs` | the vault defaults to `$HOME` | fine | `%USERPROFILE%` |
| `src/notepick.rs`, `src/editor.rs` | copied notes and pasted files as `file:///…` lines (what Linux file managers use) | Finder puts file URLs on the pasteboard differently | Explorer uses `CF_HDROP` |
| `src/noteorder.rs` | `.onecoat` is hidden because its name starts with a dot | hidden as well | needs the "hidden" attribute set |
| `src/library.rs` | creation time: the manifest's `created`, else the file's birth time (`statx`, not every Linux filesystem has it) | birth time always there | creation time always there |
| `src/settings.rs`, help, shortcut sheet | shortcuts shown as Ctrl, Alt | ⌘ and ⌥ (egui's `command` already maps Ctrl to ⌘) | as now |
| `src/focuskeys.rs` | Alt tapped alone focuses the File menu (as on Windows and KDE) | not a Mac habit; the menu bar is the system's | as now |
| `src/shortcutpdf.rs` | the sheet opens the print dialog by a PDF script: Firefox runs it, Chrome/Chromium not for a file | Safari and Preview ignore it (press ⌘P) | Edge: like Chrome |
| `flake.nix`, `Makefile`, `tools/deb/`, `[package.metadata.deb]` | Nix builds, a .deb (Debian 12+, Ubuntu 24.04+), `make install` on Debian- and Arch-based systems | a `.app`/`.dmg` build | an `.msi`/installer build |
