# Dropped ideas

Ideas that were worked out with his majesty but **not built**, with the reason. Kept so the
thinking is not lost and need not be redone if one comes back. Each entry links to the
INTENTIONS section that decided it. Newest first.

## Show the Nextcloud account that last changed a note, via a WebDAV helper (Dec 17)

**Dropped because:** "to complicated for now and needs an app password" (his majesty).
Decided instead: INTENTIONS 184. The wish behind it: INTENTIONS 183.

**The wish.** Show *who* (which person, i.e. Nextcloud account) last changed a note, whichever of
their devices they used; and show it when his majesty's own xnotes app (tablet, phone) made the
change. xnotes writes nothing into a note that names a device or app, and OneCoat's lineage
(`.onecoat/lineage/<device>`) only covers OneCoats, so this cannot be seen in the vault itself.

**Where the information is.**
- Nextcloud keeps an author for every file version: the WebDAV property
  `{http://nextcloud.org/ns}version-author` (`apps/files_versions/lib/Sabre/Plugin.php`), the
  account that uploaded it; the web UI shows it in the Versions tab. Read with
  `PROPFIND /remote.php/dav/versions/<user>/versions/<file id>`; one entry per version, named by
  its timestamp. Old versions are thinned out (per minute, hour, day), but only the newest
  matters.
- It is the **account**, not the device: two phones on one account look the same. It needs one
  account per person, with the notes folder shared between them (so the vault is stored once).
- Nothing local has it: the desktop client's journal (`.sync_*.db`, table `metadata`) holds path,
  mtime, size, file id, ETag, checksum, permissions, share and lock state, but no author; its
  activity list is fetched from the server; its log only says "downloaded".
- Rejected on the way: one subfolder per xnotes app (tells the apps apart, but stores the vault
  twice on the server: Nextcloud has no deduplication and does not sync symlinks; hard links break
  when the client replaces a file by renaming).

**The design (his majesty's).**
- A small **WebDAV helper**, a separate program that OneCoat starts and stops when needed. It is
  the only code that talks to Nextcloud and the only program that holds a login. It polls cheaply
  (about every 30 s: compare the folder's ETags, fetch the version list only of notes that
  changed) and keeps one file up to date, e.g. `~/.cache/onecoat/authors.json`: note, version
  hash or ETag, author, time. Outside the vault, so it is not synced. OneCoat only reads that
  file, and parses it strictly as untrusted input.
- **Landlock** makes the split real. Without it both programs run as the same user, and OneCoat
  could read the helper's password or replace its binary. With it, each program gives up rights
  at start, for good:
  - OneCoat: read and write the vault, its settings and cache; **read only** Desktop, Downloads,
    Documents and folders added in the settings (so PDF and picture import and drag and drop
    still work; the portal file dialog hands a plain path to a program outside Flatpak);
    nothing else; **no network**.
  - Helper: network only to the Nextcloud server; writes only its output file.
  - Filesystem rules need kernel 5.13, network rules 6.7.
- Landlock does not cover D-Bus, so the helper must **not** keep its password in the keyring
  (OneCoat could ask the keyring for it). It keeps it in its own file
  (`~/.local/share/onecoat-helper/`), which OneCoat's rules leave out.
- **Login.** An app password made by Nextcloud's Login Flow (browser opens, "Grant access"),
  shown as its own entry in Settings → Security, revocable alone. App passwords cannot be limited
  to one folder, and a full one also reads contacts and calendars. Least privilege instead: a
  second account (e.g. `onecoat-reader`) that the notes folder is shared with **read-only**;
  people a file is shared with see its versions (to be tested on a test server first). A public
  share link does not work: it shows no versions.
- Honest limits: write access to the vault is the biggest risk either way (what OneCoat writes
  there gets synced, deletions too; Nextcloud's trash bin and versions are the safety net). The
  helper protects the rest of the Nextcloud account, not the notes.
