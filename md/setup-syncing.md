# Sync your / shared notes between two Linux PCs 🐧🐧

## High level summary

Using the "Smart Sync Feature" ([how it works](sync_concept.md)), OneCoat automatically saves, loads and merges
all notes and their remotely changed counterparts, giving you the opportunity to work quite relaxedly on the
same xnote file on different computers.
As Nextcloud is used as the backend, you can even inspect a bit of what is synced.
However, this can feel slow if you don't configure your Nextcloud client to make the sync interval smaller.

## Setting up two PC OneCoat instances to sync with each other
Create a Nextcloud folder and share it with your friend.
Both now need to have the Nextcloud client installed.
In `~/.config/Nextcloud/nextcloud.cfg`, set the sync interval to a nicer value than the default of
30000 ms. The client ignores anything below 5000 ms and falls back to 30000, so 5000 is the fastest:
```ini
[Nextcloud]
remotePollInterval=5000
```
Not tested yet.

# Sync your notes between phone and PC 📱🐧

## Disclaimer: no real-time sync on xnotes
Real-time syncing will not work on the Android app xnotes, as it doesn't support OneCoat's smart sync feature.
Instead, in xnotes you save and load the notes manually, and before opening a note you tap 'sync all' on the
folder dedicated to xnotes inside the Nextcloud app.
This workflow is not optimal, but it will suffice for now and then, for loading in some background PDFs that are
only accessible on your PC, or for adding new notes to the vault.

## Now the 'HowTo'

Both devices use the **same Nextcloud folder**. That's it, really. On the phone, refresh the
xnotes vault in the Nextcloud app now and then (open the folder, ⋮ → **Sync**, which syncs its
subfolders too). OneCoat's syncer on the PC makes sure no merge conflicts come out of it.

```mermaid
flowchart TB
    Cloud[("☁️ Nextcloud server<br/>Notes folder")]:::nextcloud

    subgraph PC["💻 PC"]
        direction TB
        ND["Nextcloud<br/>desktop client"]:::nextcloud <-->|"syncs on its own"| LV[("~/Nextcloud/Notes<br/>*.xnote")]:::xnoteDb
        LV <-->|"watches the folder,<br/>saves and merges"| OC["OneCoat viewer<br/>(smart sync)"]:::onecoat
        OC --> H[("history<br/>~/.local/share/onecoat/history")]:::history
    end

    subgraph Phone["📱 Phone"]
        direction TB
        NA["Nextcloud<br/>Android app"]:::nextcloud
        PV[("vault folder<br/>*.xnote")]:::xnoteDb
        X["xnotes app"]:::xnotesApp
        PV <-->|"manual saving"| X
        NA <-->|"Sync (now and then)"| PV
    end

    Cloud <--> NA
    Cloud <--> ND

    %% Subgraph containers
    style Phone fill:#3DDC84,stroke:#1ea35a,stroke-width:2px,color:#052e16
    style PC fill:#000000,stroke:#404040,stroke-width:2px,color:#ffffff

    %% Node classes
    classDef nextcloud fill:#0082C9,stroke:#005a8c,stroke-width:2px,color:#ffffff
    classDef xnoteDb fill:#f472b6,stroke:#db2777,stroke-width:2px,color:#ffffff
    classDef onecoat fill:#9333ea,stroke:#6b21a8,stroke-width:2px,color:#ffffff
    classDef xnotesApp fill:#000000,stroke:#f472b6,stroke-width:2px,color:#f472b6
    classDef history fill:#262626,stroke:#737373,stroke-width:2px,color:#e5e5e5

    %% Connector styling (numbers = order of the links above)
    linkStyle 0,4,5,6 stroke:#0082C9,stroke-width:2.5px
    linkStyle 1 stroke:#9333ea,stroke-width:2.5px
    linkStyle 2 stroke:#a3a3a3,stroke-width:2px
    linkStyle 3 stroke:#db2777,stroke-width:2.5px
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
