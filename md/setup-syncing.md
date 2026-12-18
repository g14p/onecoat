# Sync your / shared notes between to Linux PCs

## High Level Summary: 

## Idea: 
Create a Nextcloud Folder and share it with your friend. 
Both now need have Nextcloud client installed.
In `~/.config/Nextcloud/nextcloud.cfg` 
Ensure to set the sync interval to a nicer value then 30000 ms 
```toml
[Nextcloud]
remotePollInterval=3000
```
Not tested yet. 



# Sync your notes between phone and PC

Both devices use the **same Nextcloud folder**. That's it, really. On the phone, refresh the
xnotes vault in the Nextcloud app now and then (open the folder, ⋮ → **Sync**, which syncs its
subfolders too). OneCoat's syncer on the PC makes sure no merge conflicts come out of it.

```mermaid
flowchart LR
    subgraph Phone["📱 Phone"]
        X["xnotes app"] <--> PV[("vault folder<br/>*.xnote")]
        PV <-->|"Sync (now and then)"| NA["Nextcloud<br/>Android app"]
    end

    Cloud[("☁️ Nextcloud server<br/>Notes folder")]

    subgraph PC["💻 PC"]
        ND["Nextcloud<br/>desktop client"] <-->|"syncs on its own"| LV[("~/Nextcloud/Notes<br/>*.xnote")]
        LV <-->|"watches the folder,<br/>saves and merges"| OC["OneCoat viewer<br/>(smart sync)"]
        OC --> H[("history<br/>~/.local/share/onecoat/history")]
    end

    NA <--> Cloud
    Cloud <--> ND
```

## Set it up

1. **Nextcloud folder:** pick one folder on your Nextcloud for your notes, e.g. `Notes`.
2. **PC:** let the [Nextcloud desktop client](https://nextcloud.com/install/#install-clients)
   sync it, e.g. to `~/Nextcloud/Notes`. Open that folder in OneCoat:
   **File → Open vault…** (Ctrl+O), or `onecoat-viewer ~/Nextcloud/Notes`.
3. **Phone:** in the Nextcloud Android app, make the same folder available on the phone and
   use it as the vault in xnotes.
4. **Now and then:** in the Nextcloud app, open the folder and tap **Sync**, so the phone gets
   what you wrote on the PC (and the server gets what you wrote on the phone).

**Smart sync** is on by default (Settings → Smart sync). Leave it on.

## What OneCoat does for you

- It saves about a second after your last change, always as a whole file (a hidden temporary
  file, then a rename), so a sync client never uploads half a note.
- It watches the folder: when the phone's changes arrive, the open note updates by itself.
- If both devices changed the same note, the two versions are **merged item by item**: strokes,
  pages, pictures and the words of a text box all combine. To know what was deleted and what was
  added, it compares with an older version from its history, which lies outside the synced folder.
- An item both sides changed differently is kept **twice**; a panel on the right lets you keep
  yours, theirs or both. **Undo the merge** keeps theirs next to it as "Name (other device).xnote".
- Conflict copies that Nextcloud leaves next to a note ("… (conflict …)", "… (conflicted copy
  …)") are merged in and put away into the history.
- A note moved on one device and edited on the other is joined back into one.

Merging happens only on the PC, in OneCoat. The xnotes app on the phone doesn't merge, so sync
the phone before you edit a note there that you just changed on the PC; whatever slips through
as a conflict copy is merged in when OneCoat sees it.

Details: [Saving and syncing](LONG-README.md#saving-and-syncing) in the long README and
[`src/sync/README.md`](../src/sync/README.md).
