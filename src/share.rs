//! The Share window behind the Share button at the top right: OneCoat does not share a vault
//! itself. A vault is a folder, so it is shared the way Nextcloud shares any folder; the window
//! says how, with Nextcloud's own screenshots, and links to Nextcloud's guide and to a video.
//!
//! To change a link, change it here; the window and the help answer pick it up.

/// Nextcloud's guide to sharing files and folders.
pub const NEXTCLOUD_GUIDE: &str = "https://docs.nextcloud.com/server/latest/user_manual/en/files/sharing.html";

/// The video tutorial on YouTube. `None` until it is made: the window then says it is coming.
pub const VIDEO: Option<&str> = None;

/// Where the screenshots are from, shown under them (see `assets/nextcloud/CREDITS.md`).
pub const CREDIT: &str = "Screenshots: Nextcloud User Manual, \u{a9} the Nextcloud documentation contributors, CC BY 3.0";

/// One screenshot with what it shows.
pub struct Screenshot {
    pub png: &'static [u8],
    pub caption_en: &'static str,
    pub caption_de: &'static str,
}

/// The screenshots, in the order of the steps.
pub fn screenshots() -> [Screenshot; 2] {
    [
        Screenshot {
            png: include_bytes!("../assets/nextcloud/share-with-someone.png"),
            caption_en: "Steps 3 and 4: type a name, then under \u{2026} allow editing.",
            caption_de: "Schritte 3 und 4: einen Namen eintippen, dann unter \u{2026} Bearbeiten erlauben.",
        },
        Screenshot {
            png: include_bytes!("../assets/nextcloud/accept-the-share.png"),
            caption_en: "Step 5: what the other person sees.",
            caption_de: "Schritt 5: was die andere Person sieht.",
        },
    ]
}

/// The steps to share the vault in folder [vault] with someone.
pub fn steps(vault: &str, de: bool) -> Vec<String> {
    if de {
        vec![
            "Öffne deine Nextcloud im Webbrowser und geh zu Dateien.".into(),
            format!("Such den Ordner \u{201e}{vault}\u{201c} \u{2013} das ist dieser Tresor."),
            "Klick neben dem Ordner auf das Teilen-Symbol (oder öffne seine Details und den Reiter Teilen).".into(),
            "Tipp unter \u{201e}Search for share recipients\u{201c} den Namen oder die E-Mail der Person ein und wähl sie aus. Unter \u{2026} neben ihr \u{201e}Allow editing\u{201c} anhaken, damit sie mitschreiben kann.".into(),
            "Die Person bekommt eine Nachricht und klickt auf Accept. Ihr Nextcloud-Programm holt den Ordner auf ihren Computer; dort öffnet sie ihn in OneCoat mit Datei > Open vault\u{2026}.".into(),
        ]
    } else {
        vec![
            "Open your Nextcloud in the web browser and go to Files.".into(),
            format!("Find the folder \u{201c}{vault}\u{201d} \u{2013} that is this vault."),
            "Click the share icon next to the folder (or open its details and the Sharing tab).".into(),
            "Under \u{201c}Search for share recipients\u{201d} type the person's name or e-mail and pick them. Under \u{2026} next to them tick \u{201c}Allow editing\u{201d} so they can write too.".into(),
            "They get a notice and click Accept. Their Nextcloud app brings the folder onto their computer; there they open it in OneCoat with File > Open vault.".into(),
        ]
    }
}
