//! The About tab of the settings window (INTENTIONS 103): version, what changed, licences.
use onecoat_viewer::about;

#[test]
fn this_version_says_what_changed_in_both_languages() {
    let v = env!("CARGO_PKG_VERSION");
    let en = about::changes(v, false);
    let de = about::changes(v, true);
    assert!(!en.is_empty(), "md/CHANGES.md needs a \"## {v}\" section");
    assert_eq!(en.len(), de.len(), "the German list matches the English one");
    assert!(en.iter().chain(&de).all(|l| !l.trim().is_empty() && !l.starts_with('-')));
}

#[test]
fn an_unknown_version_has_no_changes() {
    assert!(about::changes("0.0.0", false).is_empty());
}

#[test]
fn the_parser_takes_only_its_own_section() {
    let text = "# Changes\n\n## 1.1.0\n- New A\n  de: Neu A\n- New B\n  wrapped on\n  de: Neu B\n\n## 1.0.0\n- Old\n  de: Alt\n";
    assert_eq!(about::changes_in(text, "1.1.0", false), vec!["New A", "New B wrapped on"]);
    assert_eq!(about::changes_in(text, "1.1.0", true), vec!["Neu A", "Neu B"]);
    assert_eq!(about::changes_in(text, "1.0.0", false), vec!["Old"]);
}

#[test]
fn the_licences_are_disclosed() {
    assert_eq!(about::LICENSE_ID, env!("CARGO_PKG_LICENSE"));
    assert!(about::LICENSE_TEXT.contains("GNU GENERAL PUBLIC LICENSE") && about::LICENSE_TEXT.contains("Version 3"));
    assert!(about::NOTICES.contains("xnotes-android") && about::NOTICES.contains("MIT"));
    let parts = about::third_party(false);
    assert!(parts.iter().any(|(what, lic)| what.contains("xnotes") && lic.contains("MIT")));
    assert!(parts.iter().any(|(_, lic)| lic.contains("Ubuntu Font Licence")));
    assert_eq!(parts.len(), about::third_party(true).len());
}

#[test]
fn the_changes_use_only_letters_the_window_font_has() {
    // Ubuntu Light, the window's font, has no arrows: "→" showed as a box.
    for de in [false, true] {
        for line in about::changes(env!("CARGO_PKG_VERSION"), de) {
            assert!(!line.contains(['→', '←', '⇒']), "{line}");
        }
    }
}
