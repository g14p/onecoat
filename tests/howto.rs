//! The help's answers: questions people ask, and the answer each must find first. Every miss
//! someone reports becomes one more line here.

use onecoat_viewer::howto::{ask, catalogue, parse_steps, tokens, Click, TARGETS, WRITTEN};
use onecoat_viewer::settingslist::Item;

fn first(q: &str) -> String {
    let all = catalogue();
    ask(&all, q, 8).first().map_or_else(|| "nothing".into(), |&i| all[i].id.clone())
}

#[test]
fn questions_find_their_answer_first() {
    let mut wrong = vec![];
    for (q, want) in [
        ("how can I share my notes with my wife", "share_vault"),
        ("Notizen mit jemandem teilen", "share_vault"),
        ("How to Insert PdF", "import_pdf"),
        ("how do i import a pdf", "import_pdf"),
        ("wie füge ich ein PDF ein", "import_pdf"),
        ("pfd einfügen", "import_pdf"),
        ("new folder", "new_folder"),
        ("neuer Ordner", "new_folder"),
        ("make text bold", "shortcut.bold"),
        ("fett", "shortcut.bold"),
        ("delete a page", "delete_page"),
        ("Seite löschen", "delete_page"),
        ("rename note", "rename_note"),
        ("change the colour of a folder", "folder_colour"),
        ("folder color", "folder_colour"),
        ("fulscreen", "fullscreen"),
        ("hide the sidebar", "sidebar"),
        ("insert picture", "insert_picture"),
        ("Bild einfügen", "insert_picture"),
        ("pencil", "pencil"),
        ("print shortcuts", "print_shortcuts"),
        ("Tastenkürzel ausdrucken", "print_shortcuts"),
        ("vim keys while typing", "setting.VimEditing"),
        ("vim keys on the page", "setting.VimPaging"),
        ("usage metrics", "setting.UsageMetrics"),
        ("change language", "setting.Language"),
        ("subnote", "make_subnote"),
        ("move note to another folder", "move_note"),
        ("copy a note", "copy_note"),
        ("sync with nextcloud", "sync"),
        ("upright page", "new_note_upright"),
        ("search all notes", "find_notes"),
        ("which version", "about"),
        ("licence", "about"),
        ("what is new in this version", "about"),
        ("Lizenz", "about"),
    ] {
        let got = first(q);
        if got != want {
            wrong.push(format!("{q:?}: {got} (wanted {want})"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn nonsense_and_filler_find_nothing() {
    let all = catalogue();
    assert!(ask(&all, "", 8).is_empty());
    assert!(ask(&all, "how to do it", 8).is_empty(), "only filler words");
    assert!(ask(&all, "xyzzy qwrtz", 8).is_empty());
}

#[test]
fn words_are_cut_to_the_same_form() {
    assert_eq!(tokens("Inserting PDFs"), tokens("insert pdf"));
    assert_eq!(tokens("Notizen löschen"), tokens("note delete"));
    assert_eq!(tokens("folders"), tokens("Ordner"));
}

#[test]
fn every_setting_and_shortcut_is_an_answer_that_follows_the_settings_list() {
    let all = catalogue();
    for item in Item::all() {
        let a = all.iter().find(|a| a.id == item.key()).unwrap_or_else(|| panic!("{item:?} has no answer"));
        assert_eq!(a.en, item.label(false));
        assert_eq!(a.steps.last().unwrap().target, item.key(), "the way ends at its row");
        assert!(matches!(a.steps[2].click, Click::Type { .. }), "its name is typed into the settings search");
        if let Item::Shortcut(act) = item {
            assert_eq!(a.action, Some(act), "its keys are read from the settings when shown");
        }
    }
}

#[test]
fn written_how_tos_name_known_buttons_marked_in_the_window() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // app.rs and every file of the window in src/app/.
    let mut files = vec![dir.join("app.rs")];
    files.extend(std::fs::read_dir(dir.join("app")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "rs")));
    let src: String = files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
    let mut ids = std::collections::HashSet::new();
    for h in WRITTEN {
        assert!(ids.insert(h.id), "{} twice", h.id);
        let steps = parse_steps(h.steps);
        assert_eq!(steps.len(), h.steps.split(" > ").filter(|s| !s.is_empty()).count(), "{}: a step is not L, R or T", h.id);
        for s in steps {
            assert!(TARGETS.contains(&s.target.as_str()) || s.target.starts_with("setting.") || s.target.starts_with("shortcut."), "{}: {} is not in TARGETS", h.id, s.target);
        }
    }
    for t in TARGETS {
        let marked = src.contains(&format!("\"{t}\"")) || (t.starts_with("draw.") && src.contains("format!(\"draw.{}\""));
        assert!(marked, "{t} is not marked in the window (help::mark)");
    }
}

/// A help demo clicks once a second and keeps the last button lit two seconds; for the Rentner
/// everything takes twice as long.
#[test]
fn demos_take_a_second_a_click_and_twice_that_for_the_rentner() {
    use onecoat_viewer::howto::Pace;
    let p = Pace::for_profile(None);
    assert_eq!((p.click, p.last), (1.0, 2.0));
    assert!(p.moving < p.click, "it moves, then clicks, within the second");
    assert_eq!(Pace::for_profile(Some("winlover")).click, 1.0);
    let r = Pace::for_profile(Some("rentner"));
    assert_eq!((r.click, r.moving, r.last), (2.0 * p.click, 2.0 * p.moving, 2.0 * p.last));
}
