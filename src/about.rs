//! The About tab of the settings window (INTENTIONS 103): the version, what changed in it (from
//! `md/CHANGES.md`) and the licences (OneCoat's and those of the works it contains).

/// OneCoat's licence, as Cargo.toml names it.
pub const LICENSE_ID: &str = env!("CARGO_PKG_LICENSE");
/// The full text of OneCoat's licence.
pub const LICENSE_TEXT: &str = include_str!("../LICENSE");
/// The notices and licence texts of the works OneCoat contains.
pub const NOTICES: &str = include_str!("../THIRD-PARTY-NOTICES.txt");
const CHANGES: &str = include_str!("../md/CHANGES.md");

/// What changed in [version], one line per change, in German if [de].
pub fn changes(version: &str, de: bool) -> Vec<String> {
    changes_in(CHANGES, version, de)
}

/// [changes] read from [text]: the bullets under `## {version}`; a bullet's lines up to `de:`
/// are English, from `de:` to the next bullet German.
pub fn changes_in(text: &str, version: &str, de: bool) -> Vec<String> {
    let mut out: Vec<(String, String)> = vec![];
    let mut inside = false;
    let mut german = false;
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            inside = h.trim() == version;
            continue;
        }
        if !inside {
            continue;
        }
        let t = line.trim();
        if let Some(b) = t.strip_prefix("- ") {
            out.push((b.trim().to_string(), String::new()));
            german = false;
        } else if let Some(g) = t.strip_prefix("de:") {
            german = true;
            if let Some(last) = out.last_mut() {
                last.1 = g.trim().to_string();
            }
        } else if !t.is_empty() {
            if let Some(last) = out.last_mut() {
                let s = if german { &mut last.1 } else { &mut last.0 };
                s.push(' ');
                s.push_str(t);
            }
        }
    }
    out.into_iter().map(|(en, d)| if de { d } else { en }).collect()
}

/// The works OneCoat contains, each with its licence (the summary; [NOTICES] has the texts).
pub fn third_party(de: bool) -> Vec<(&'static str, &'static str)> {
    if de {
        vec![
            ("Viel Code aus der xnotes-App (Shardul Vikram Singh), auch die Beispielnotizen", "MIT"),
            ("Umrisse der Werkzeug-Symbole: Lucide, Feather", "ISC, MIT"),
            ("Schriften: Ubuntu Light", "Ubuntu Font Licence 1.0"),
            ("Schriften: Noto Emoji", "SIL OFL 1.1"),
            ("Schriften: Hack, emoji-icon-font", "MIT"),
            ("239 Rust-Bibliotheken", "MIT, Apache-2.0, BSD, ISC, Zlib, BSL-1.0, CC0, Unicode-3.0"),
        ]
    } else {
        vec![
            ("Much of the code, from the xnotes app (Shardul Vikram Singh); the sample notes", "MIT"),
            ("Toolbar icon outlines: Lucide, Feather", "ISC, MIT"),
            ("Fonts: Ubuntu Light", "Ubuntu Font Licence 1.0"),
            ("Fonts: Noto Emoji", "SIL OFL 1.1"),
            ("Fonts: Hack, emoji-icon-font", "MIT"),
            ("239 Rust crates", "MIT, Apache-2.0, BSD, ISC, Zlib, BSL-1.0, CC0, Unicode-3.0"),
        ]
    }
}
