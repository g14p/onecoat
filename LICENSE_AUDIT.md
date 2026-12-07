# License audit (OneCoat 0.17.1, Dec 5 2026)

**Can OneCoat be published under GPL-3.0-or-later?** Yes. Everything it is built from, or copied
from, is under a permissive license that is compatible with GPL-3.0. None is copyleft-incompatible
or proprietary.

Being compatible does not remove the other licenses. Their copyright notices and license texts
must travel with the source and the binary. Since 0.17.1 they do: see `THIRD-PARTY-NOTICES.txt`
and **Gaps** below.

## What OneCoat uses

```mermaid
flowchart LR
    OC["<b>OneCoat</b><br/>GPL-3.0-or-later"]

    subgraph ported["Code and data ported from the xnotes app"]
        XN["xnotes-android<br/>MIT · © 2026 Shardul Vikram Singh<br/>flow.rs, template.rs, note.rs, pdf.rs,<br/>create.rs, icons.rs, ink.rs, select.rs …"]
        SN["sample-notes/<br/>MIT (same repo)"]
        LU["Lucide icon paths<br/>ISC · © Lucide Contributors"]
        FE["Feather icon paths<br/>MIT · © Cole Bemis"]
    end

    subgraph own["The owner's own material"]
        PH["pencil_grain.bin, pencil_paper.bin<br/>cut from the owner's own photo<br/>(owner's copyright)"]
        ICN["assets/onecoat-viewer.svg/.png<br/>made for OneCoat"]
    end

    subgraph crates["243 Rust crates linked into the binary"]
        PERM["MIT and/or Apache-2.0: 215<br/>(egui, eframe, winit, hayro, image, zip,<br/>serde_json, kurbo, skrifa, rfd, chrono,<br/>pulldown-cmark, rmpv …)"]
        BSD["BSD-2/3-Clause, alone or as a choice: 12<br/>(tiny-skia, brotli, zerocopy …)"]
        ISC["ISC: 3<br/>(inotify, libloading)"]
        ZL["Zlib: 3 · BSL-1.0: 1 (xxhash-rust)<br/>CC0-1.0: 1 (notify)"]
        UNI["Unicode-3.0: 6<br/>(yoke, zerofrom, unicode-ident …)"]
        SC["self_cell<br/>Apache-2.0 OR GPL-2.0-only<br/>→ used under Apache-2.0"]
    end

    subgraph fonts["Fonts inside the binary (epaint_default_fonts)"]
        UB["Ubuntu-Light<br/>Ubuntu Font Licence 1.0"]
        NE["NotoEmoji<br/>SIL OFL-1.1"]
        HK["Hack<br/>MIT (+ public-domain DejaVu)"]
        EI["emoji-icon-font, egui-icons<br/>MIT"]
    end

    XN -->|"ported (Kotlin → Rust)"| OC
    SN -->|"shipped in the zip"| OC
    LU --> XN
    FE --> XN
    LU -->|"path data copied"| OC
    PH --> OC
    ICN --> OC
    PERM -->|linked| OC
    BSD -->|linked| OC
    ISC -->|linked| OC
    ZL -->|linked| OC
    UNI -->|linked| OC
    SC -->|linked| OC
    UB -->|"bundled as data"| OC
    NE -->|"bundled as data"| OC
    HK -->|"bundled as data"| OC
    EI -->|"bundled as data"| OC

    classDef gpl fill:#e9d8fd,stroke:#6b46c1,color:#000;
    classDef ok fill:#d4edda,stroke:#2f855a,color:#000;
    classDef data fill:#fff3cd,stroke:#b7791f,color:#000;
    class OC gpl;
    class XN,SN,LU,FE,PERM,BSD,ISC,ZL,UNI,SC ok;
    class UB,NE,HK,EI,PH,ICN data;
```

Green: permissive code, compatible with GPL-3.0. Yellow: fonts and data, which keep their own
license and are bundled, not relicensed. Purple: OneCoat.

## Findings

| Source | License | GPL-3.0 compatible? | Obligation |
|---|---|---|---|
| xnotes-android code ported to Rust (FlowXml/TextFlow/FlowTable, Template*, PageStyle/PageMargins, Room, Pdf, XnotesIcons, stroke shaping, EraseRule) | MIT, © 2026 Shardul Vikram Singh | Yes | Keep the MIT copyright and permission notice |
| sample-notes/ in the zip | MIT (same repo) | Yes | The same notice |
| Icon path data (Lucide hand, pen-tool, pencil and others via XnotesIcons.kt) | ISC (Lucide), MIT (Feather, which Lucide forked) | Yes | Keep the ISC and MIT notices |
| 215 crates: MIT and/or Apache-2.0 (some also Zlib, Unlicense or 0BSD) | MIT / Apache-2.0 | Yes. Apache-2.0 is compatible with GPL-3 (not GPL-2) | License texts; Apache NOTICE files, if a crate has one |
| tiny-skia, brotli, arrayref, alloc-*, zerocopy, moxcms, pic-scale, pxfm | BSD-2/3-Clause (or a choice) | Yes | License text with the binary |
| inotify, inotify-sys, libloading | ISC | Yes | License text |
| xxhash-rust | BSL-1.0 | Yes | None for binaries; the license text with source |
| notify | CC0-1.0 | Yes | None |
| yoke, zerofrom, unicode-ident, unicode-properties | Unicode-3.0 | Yes | License text |
| self_cell | Apache-2.0 OR GPL-2.0-only | Yes, under the Apache-2.0 choice | As Apache-2.0 |
| Ubuntu-Light (egui's default font) | Ubuntu Font Licence 1.0 | Bundling is allowed; the font stays under UFL | Ship UFL.txt |
| NotoEmoji | SIL OFL-1.1 | Bundling is allowed; the font stays under OFL | Ship OFL.txt |
| Hack, emoji-icon-font | MIT | Yes | License text |
| Pencil grain (pencil_grain.bin, pencil_paper.bin) | Cut from the owner's own photo (strokes on recycled paper) | Yes | None. The first reference photo was not the owner's; the grain once cut from it was replaced in 0.17.1 |
| System libraries loaded at run time (libGL, X11, Wayland, xkbcommon) | Various | GPL's system-library exception | None |
| xnotes' own third-party assets (Base2Tone, gemoji, material-color-utilities, the app's fonts) | Various | Not used by OneCoat | None today. The flow work (#27) will want the app's fonts, which are OFL; bundle them with OFL.txt |

Nothing is copied from Saber (GPL-3.0); even if it were, GPL-3.0 would be compatible.

## Gaps found, and how they were closed (0.17.1)

1. **The xnotes MIT notice was missing.** It is now in `THIRD-PARTY-NOTICES.txt` and the README.
   Each ported file's header names its source and the notice, and so do `lib.rs` and `--help`.
2. **There was no third-party notice file.** `THIRD-PARTY-NOTICES.txt` is generated by
   `tools/third_party_notices.py` from the crates' own license files. It covers the xnotes app,
   Lucide, Feather, the fonts and all 243 crates. It ships with the source and the zip, and the
   Nix package and Docker image install it to `share/doc/onecoat-viewer/`. Run the script again
   after changing dependencies.
3. **Settings → About** still doesn't show the licenses. That is optional, since the notices ship
   with every copy.
4. **Photos:** the first reference photo was not the owner's. The grain cut from it was
   replaced by grain cut from the owner's own photo (`tools/pencil_grain.py`).
