//! The notes list's order and subnotes (INTENTIONS 66): as made by default; as dragged and
//! indented once that is done, kept in `.onecoat/note-display-order.json` at the vault's top.

use onecoat_viewer::library::{created_in, scan, NoteRef};
use onecoat_viewer::noteorder::{subtree, DisplayOrder, Features, Shown, DIR_NAME, FILE_NAME};
use std::path::{Path, PathBuf};

const NOW: i64 = 1_800_000_000_000;
const DAY: i64 = 24 * 3600 * 1000;

/// Notes as a scan gives them: [name, created] in the order made.
fn notes(list: &[(&str, Option<i64>)]) -> Vec<NoteRef> {
    list.iter().enumerate().map(|(k, (t, c))| NoteRef { title: t.to_string(), path: PathBuf::from(format!("/v/F/{t}.xnote")), created: c.unwrap_or(k as i64), born: *c }).collect()
}

fn abc() -> Vec<NoteRef> {
    notes(&[("A", Some(1)), ("B", Some(2)), ("C", Some(3)), ("D", Some(4))])
}

/// The rows as "title/level", hidden ones in brackets.
fn show(o: &DisplayOrder, n: &[NoteRef], f: Features) -> Vec<String> {
    o.arrange("F", n, f).iter().map(|s| {
        let t = format!("{}{}", n[s.note].title, if s.level > 0 { format!("/{}", s.level) } else { String::new() });
        if s.hidden { format!("({t})") } else { t }
    }).collect()
}

fn all(o: &DisplayOrder, n: &[NoteRef]) -> Vec<String> {
    show(o, n, Features::ALL)
}

#[test]
fn without_an_order_notes_are_listed_as_made_on_one_level() {
    let o = DisplayOrder::default();
    assert_eq!(all(&o, &abc()), ["A", "B", "C", "D"]);
}

#[test]
fn dragging_moves_a_note_and_the_order_stays() {
    let n = abc();
    let mut o = DisplayOrder::default();
    assert!(o.drag("F", &n, Features::ALL, 3, 0, NOW), "D to the top");
    assert_eq!(all(&o, &n), ["D", "A", "B", "C"]);
    assert!(o.drag("F", &n, Features::ALL, 0, 4, NOW), "and to the end");
    assert_eq!(all(&o, &n), ["A", "B", "C", "D"]);
    assert!(o.drag("F", &n, Features::ALL, 0, 2, NOW), "A below B");
    assert_eq!(all(&o, &n), ["B", "A", "C", "D"]);
    assert!(!o.drag("F", &n, Features::ALL, 1, 1, NOW), "onto itself: nothing");
    assert!(!o.drag("F", &n, Features::ALL, 1, 2, NOW), "just below itself: nothing");
    assert!(!o.drag("F", &n, Features::ALL, 9, 0, NOW), "no such row: nothing");
}

#[test]
fn switched_off_the_order_shows_as_made_but_is_kept() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    o.indent("F", &n, true, &[1], true, NOW);
    assert_eq!(show(&o, &n, Features { order: false, subnotes: false }), ["A", "B", "C", "D"]);
    assert_eq!(show(&o, &n, Features { order: true, subnotes: false }), ["D", "A", "B", "C"], "subnotes off: one level");
    assert_eq!(all(&o, &n), ["D", "A/1", "B", "C"], "on again: as it was");
}

#[test]
fn tab_makes_subnotes_and_they_belong_to_the_note_above_with_a_lower_level() {
    let n = abc();
    let mut o = DisplayOrder::default();
    assert!(!o.indent("F", &n, true, &[0], true, NOW), "the first note cannot be a subnote");
    assert!(o.indent("F", &n, true, &[1], true, NOW));
    assert_eq!(all(&o, &n), ["A", "B/1", "C", "D"]);
    assert!(o.indent("F", &n, true, &[2], true, NOW));
    assert!(o.indent("F", &n, true, &[2], true, NOW));
    assert_eq!(all(&o, &n), ["A", "B/1", "C/2", "D"], "C is B's subnote");
    assert!(!o.indent("F", &n, true, &[2], true, NOW), "two levels at most");
    o.indent("F", &n, true, &[3], true, NOW);
    assert_eq!(all(&o, &n), ["A", "B/1", "C/2", "D/1"], "one level under C's: D belongs to A");
    let rows = o.arrange("F", &n, Features::ALL);
    assert_eq!(subtree(&rows, 0), 1..4, "A's subnotes: B, C, D");
    assert_eq!(subtree(&rows, 1), 2..3, "B's: C");
    assert!(rows[0].parent && rows[1].parent && !rows[2].parent);
    assert!(o.indent("F", &n, true, &[1], false, NOW), "Shift+Tab");
    assert_eq!(all(&o, &n), ["A", "B", "C/1", "D/1"], "C stays B's subnote, a level higher");
    assert!(o.indent("F", &n, true, &[2, 3], false, NOW), "several at once");
    assert_eq!(all(&o, &n), ["A", "B", "C", "D"]);
}

#[test]
fn a_note_and_its_subnotes_fold_away_and_move_together() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.indent("F", &n, true, &[1, 2], true, NOW);
    assert_eq!(all(&o, &n), ["A", "B/1", "C/1", "D"]);
    assert!(o.toggle_collapsed("F", &n, true, 0, NOW));
    assert_eq!(all(&o, &n), ["A", "(B/1)", "(C/1)", "D"]);
    assert!(!o.toggle_collapsed("F", &n, true, 3, NOW), "D has no subnotes");
    assert!(o.drag("F", &n, Features::ALL, 0, 4, NOW), "A dragged below D");
    assert_eq!(all(&o, &n), ["D", "A", "(B/1)", "(C/1)"], "its subnotes came along, still folded");
    o.toggle_collapsed("F", &n, true, 1, NOW);
    assert_eq!(all(&o, &n), ["D", "A", "B/1", "C/1"]);
    assert!(!o.drag("F", &n, Features::ALL, 1, 3, NOW), "into its own subnotes: nothing");
    // With subnotes off, a drag moves the note alone; its subnotes go to the note above.
    assert!(o.drag("F", &n, Features { order: true, subnotes: false }, 1, 0, NOW));
    assert_eq!(all(&o, &n), ["A", "D", "B/1", "C/1"]);
}

#[test]
fn a_folded_note_shows_none_of_its_subnotes_until_unfolded() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.indent("F", &n, true, &[1], true, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    o.toggle_collapsed("F", &n, true, 1, NOW);
    assert_eq!(all(&o, &n), ["A", "B/1", "(C/2)", "D"]);
    o.toggle_collapsed("F", &n, true, 0, NOW);
    assert_eq!(all(&o, &n), ["A", "(B/1)", "(C/2)", "D"]);
    o.toggle_collapsed("F", &n, true, 0, NOW);
    assert_eq!(all(&o, &n), ["A", "B/1", "(C/2)", "D"], "B is still folded");
}

#[test]
fn new_notes_come_last_and_a_deleted_one_leaves_no_gap() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    let more = notes(&[("A", Some(1)), ("B", Some(2)), ("C", Some(3)), ("D", Some(4)), ("E", Some(5))]);
    assert_eq!(all(&o, &more), ["D", "A", "B", "C", "E"]);
    let fewer = notes(&[("A", Some(1)), ("C", Some(3)), ("D", Some(4))]);
    assert_eq!(all(&o, &fewer), ["D", "A", "C"]);
}

#[test]
fn a_deleted_note_brought_back_returns_to_its_place() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    assert_eq!(all(&o, &n), ["D", "A", "B/1", "C"]);
    let without_b = notes(&[("A", Some(1)), ("C", Some(3)), ("D", Some(4))]);
    assert!(o.tidy("F", &without_b, NOW), "B noted as gone");
    assert!(!o.tidy("F", &without_b, NOW + 1), "nothing new");
    assert_eq!(all(&o, &without_b), ["D", "A", "C"]);
    assert_eq!(all(&o, &n), ["D", "A", "B/1", "C"], "undo of the delete: B is back where it was");
    o.tidy("F", &without_b, NOW + 40 * DAY);
    assert_eq!(all(&o, &n), ["D", "A", "C", "B"], "gone for more than 30 days: forgotten");
}

#[test]
fn a_new_note_with_a_deleted_notes_name_does_not_take_its_place() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    o.toggle_collapsed("F", &n, true, 1, NOW);
    // B deleted; later a new note is called "B" (made later: another time).
    let new_b = notes(&[("A", Some(1)), ("C", Some(3)), ("D", Some(4)), ("B", Some(99))]);
    o.tidy("F", &notes(&[("A", Some(1)), ("C", Some(3)), ("D", Some(4))]), NOW);
    assert_eq!(all(&o, &new_b), ["D", "A", "C", "B"], "the new B is new: last, not a subnote");
    // Renamed to a gone note's name: the same.
    let c_now_b = notes(&[("A", Some(1)), ("B", Some(3)), ("D", Some(4))]);
    assert_eq!(all(&o, &c_now_b), ["D", "A", "B"], "C renamed to B keeps C's place");
}

#[test]
fn a_note_renamed_anywhere_keeps_its_place() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    let renamed = notes(&[("A", Some(1)), ("Bee", Some(2)), ("C", Some(3)), ("D", Some(4))]);
    assert_eq!(all(&o, &renamed), ["D", "A", "Bee/1", "C"], "found by its created time");
    assert!(o.tidy("F", &renamed, NOW));
    assert_eq!(all(&o, &renamed), ["D", "A", "Bee/1", "C"]);
    // Two notes renamed so they swap names: each keeps its own place.
    let swapped = notes(&[("C", Some(1)), ("Bee", Some(2)), ("A", Some(3)), ("D", Some(4))]);
    assert_eq!(all(&o, &swapped), ["D", "C", "Bee/1", "A"]);
}

#[test]
fn notes_without_a_created_time_go_by_name_and_follow_renames_made_here() {
    let n = notes(&[("A", None), ("B", None), ("C", None)]);
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 2, 0, NOW);
    assert_eq!(all(&o, &n), ["C", "A", "B"]);
    o.renamed("F", "A.xnote", "Ay.xnote");
    let n2 = notes(&[("Ay", None), ("B", None), ("C", None)]);
    assert_eq!(all(&o, &n2), ["C", "Ay", "B"]);
}

#[test]
fn a_renamed_folder_keeps_its_notes_order() {
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    o.drag("F/Sub", &n, Features::ALL, 2, 0, NOW);
    o.folder_renamed("F", "G");
    assert_eq!(o.arrange("G", &n, Features::ALL).iter().map(|s| n[s.note].title.clone()).collect::<Vec<_>>(), ["D", "A", "B", "C"]);
    assert_eq!(o.arrange("G/Sub", &n, Features::ALL)[0].note, 2);
    assert_eq!(all(&o, &n), ["A", "B", "C", "D"], "nothing left under the old name");
}

#[test]
fn copies_with_the_same_time_are_told_apart_by_name() {
    let n = notes(&[("A", Some(1)), ("A copy", Some(1)), ("B", Some(2))]);
    let mut o = DisplayOrder::default();
    o.drag("F", &n, Features::ALL, 2, 0, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    assert_eq!(all(&o, &n), ["B", "A", "A copy/1"]);
}

#[test]
fn levels_are_kept_sound_whatever_the_file_says() {
    let n = abc();
    let v = serde_json::json!({"folders": {"F": {"notes": [
        {"file": "B.xnote", "created": 2, "level": 2},
        {"file": "A.xnote", "created": 1, "level": 7},
        {"file": "../x.xnote", "level": 1},
        {"file": 5},
        {"level": 1}
    ]}}});
    let o = DisplayOrder::from_json(&v);
    assert_eq!(all(&o, &n), ["B", "A/1", "C", "D"], "the first on top, none deeper than one under the one above");
    assert_eq!(DisplayOrder::from_json(&serde_json::json!("nonsense")), DisplayOrder::default());
}

#[test]
fn the_file_is_at_the_vaults_top_and_holds_only_the_display() {
    let root = std::env::temp_dir().join(format!("onecoat-display-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Work")).unwrap();
    let n = abc();
    let mut o = DisplayOrder::default();
    o.drag(&DisplayOrder::key(&root, &root.join("Work")), &n, Features::ALL, 3, 0, NOW);
    o.save(&root).unwrap();
    let file = root.join(DIR_NAME).join(FILE_NAME);
    assert_eq!(DisplayOrder::file(&root), file);
    assert!(file.is_file(), "{}", file.display());
    assert_eq!(DisplayOrder::load(&root), o, "read back as written");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"Work\"") && text.contains("D.xnote"));
    for word in ["items", "pages", "text", "strokes"] {
        assert!(!text.contains(&format!("\"{word}\"")), "no note content ({word})");
    }
    assert_eq!(DisplayOrder::key(&root, &root), "");
    assert_eq!(DisplayOrder::key(&root, &root.join("Work").join("Deep")), "Work/Deep");
    std::fs::write(&file, "{ broken").unwrap();
    assert_eq!(DisplayOrder::load(&root), DisplayOrder::default(), "a broken file: notes as made");
    // The hidden folder is no folder of the vault.
    let lib = scan(&root);
    assert!(lib.children.iter().all(|c| c.name != DIR_NAME));
}

#[test]
fn the_created_time_is_read_from_the_manifests_start() {
    assert_eq!(created_in(r#"{"format":"xnote","created":"1970-01-01T00:00:01Z","pages":[]}"#), Some(1000));
    assert_eq!(created_in(r#"{"created" : "1970-01-01T00:00:02.5Z"}"#), Some(2500));
    assert_eq!(created_in(r#"{"format":"xnote","pages":[]}"#), None);
    assert_eq!(created_in(r#"{"created":"yesterday"}"#), None);
    assert_eq!(created_in(r#"{"created":"#), None, "cut off: nothing, no panic");
}

#[test]
fn scanned_notes_are_listed_as_made_not_by_name() {
    use std::io::Write;
    let d = std::env::temp_dir().join(format!("onecoat-made-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let note = |title: &str, created: &str| {
        let mut z = zip::ZipWriter::new(std::fs::File::create(d.join(format!("{title}.xnote"))).unwrap());
        z.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(format!(r#"{{"format":"xnote","writer":"xnotes","created":"{created}","pages":[]}}"#).as_bytes()).unwrap();
        z.finish().unwrap();
    };
    note("Zebra", "2026-01-01T10:00:00Z");
    note("Apple", "2026-03-01T10:00:00Z");
    note("Mango", "2026-02-01T10:00:00.123Z");
    std::fs::write(d.join("Broken.xnote"), b"not a zip").unwrap();
    let lib = scan(&d);
    let t: Vec<&str> = lib.notes.iter().map(|n| n.title.as_str()).collect();
    assert_eq!(t, ["Zebra", "Mango", "Apple", "Broken"], "the broken one goes by its file's time (now)");
    assert_eq!(lib.notes[0].born, Some(1_767_261_600_000));
    assert_eq!(lib.notes[3].born, None);
    let _ = Path::new("");
    let _: Option<Shown> = None;
}

#[test]
fn a_note_dropped_among_subnotes_becomes_one_below_them_it_stays_on_top() {
    // INTENTIONS 79: A has the subnote B. A note takes the level of the row it is dropped
    // before (where the drop line is drawn): between A and B a subnote of A, below the group a
    // note of its own.
    let n = abc();
    let fresh = || {
        let mut o = DisplayOrder::default();
        o.indent("F", &n, true, &[1], true, NOW);
        o
    };
    let mut o = fresh();
    assert_eq!(all(&o, &n), ["A", "B/1", "C", "D"]);
    assert!(o.drag("F", &n, Features::ALL, 3, 1, NOW), "D right below A");
    assert_eq!(all(&o, &n), ["A", "D/1", "B/1", "C"]);
    let mut o = fresh();
    assert!(o.drag("F", &n, Features::ALL, 3, 2, NOW), "D below B, the last subnote");
    assert_eq!(all(&o, &n), ["A", "B/1", "D", "C"]);
    let mut o = fresh();
    assert!(o.drag("F", &n, Features::ALL, 2, 4, NOW), "C to the end");
    assert_eq!(all(&o, &n), ["A", "B/1", "D", "C"]);
    // A subnote dragged out to the top level is a note of its own again, its subnotes with it.
    let mut o = fresh();
    o.indent("F", &n, true, &[2], true, NOW);
    o.indent("F", &n, true, &[2], true, NOW);
    assert_eq!(all(&o, &n), ["A", "B/1", "C/2", "D"]);
    assert!(o.drag("F", &n, Features::ALL, 1, 4, NOW), "B (with C) to the end");
    assert_eq!(all(&o, &n), ["A", "D", "B", "C/1"]);
    // With A folded, the row below A is C: dropped there, D goes after A's hidden subnotes.
    let mut o = fresh();
    o.toggle_collapsed("F", &n, true, 0, NOW);
    assert!(o.drag("F", &n, Features::ALL, 3, 2, NOW));
    assert_eq!(all(&o, &n), ["A", "(B/1)", "D", "C"]);
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn folders_shown(o: &DisplayOrder, parent: &str, list: &[&str]) -> Vec<String> {
    let n = names(list);
    o.arrange_folders(parent, &n).into_iter().map(|i| n[i].clone()).collect()
}

#[test]
fn folders_keep_their_order_until_one_is_dragged() {
    let o = DisplayOrder::default();
    assert_eq!(folders_shown(&o, "", &["Bio", "Chemie", "Mathe"]), ["Bio", "Chemie", "Mathe"]);
}

#[test]
fn a_dragged_folder_stays_where_it_was_put_and_new_ones_come_last() {
    let mut o = DisplayOrder::default();
    let list = names(&["Bio", "Chemie", "Mathe"]);
    // Mathe (shown third) dragged before Bio.
    assert!(o.drag_folder("", &list, 2, 0));
    assert_eq!(folders_shown(&o, "", &["Bio", "Chemie", "Mathe"]), ["Mathe", "Bio", "Chemie"]);
    // Bio dragged to the end (after Chemie).
    assert!(o.drag_folder("", &list, 1, 3));
    assert_eq!(folders_shown(&o, "", &["Bio", "Chemie", "Mathe"]), ["Mathe", "Chemie", "Bio"]);
    // Dropped where it is: nothing changes.
    assert!(!o.drag_folder("", &list, 1, 1));
    // A folder made later goes last; one gone is left out.
    assert_eq!(folders_shown(&o, "", &["Bio", "Chemie", "Mathe", "Art"]), ["Mathe", "Chemie", "Bio", "Art"]);
    assert_eq!(folders_shown(&o, "", &["Bio", "Mathe"]), ["Mathe", "Bio"]);
    // Each parent has its own order.
    assert_eq!(folders_shown(&o, "Mathe", &["b", "a"]), ["b", "a"]);
}

#[test]
fn the_folder_order_is_kept_in_the_note_order_file_and_follows_renames() {
    let mut o = DisplayOrder::default();
    let list = names(&["Bio", "Chemie", "Mathe"]);
    o.drag_folder("", &list, 2, 0);
    o.drag_folder("Mathe", &names(&["x", "y"]), 1, 0);
    let back = DisplayOrder::from_json(&o.to_json());
    assert_eq!(back, o);
    assert!(!o.is_empty());
    o.folder_renamed("Mathe", "Math");
    assert_eq!(folders_shown(&o, "", &["Bio", "Chemie", "Math"]), ["Math", "Bio", "Chemie"]);
    assert_eq!(folders_shown(&o, "Math", &["x", "y"]), ["y", "x"], "its subfolders' order goes with it");
}

#[test]
fn a_subfolder_moved_to_the_top_comes_right_after_the_folder_it_was_in() {
    let mut o = DisplayOrder::default();
    o.folder_moved_up(&names(&["Bio", "Chemie", "Mathe"]), "Chemie", "Organik");
    assert_eq!(folders_shown(&o, "", &["Bio", "Chemie", "Mathe", "Organik"]), ["Bio", "Chemie", "Organik", "Mathe"]);
}

// The sort button above the notes list (INTENTIONS 88): by name, as made, or as dragged.

use onecoat_viewer::noteorder::Sort;

fn zyx() -> Vec<NoteRef> {
    notes(&[("beta", Some(1)), ("Alpha", Some(2)), ("delta", Some(3)), ("Gamma", Some(4))])
}

#[test]
fn a_folder_sorts_as_dragged_until_another_sort_is_picked() {
    let n = zyx();
    let mut o = DisplayOrder::default();
    assert_eq!(o.sort_of("F", Features::ALL), Sort::Custom);
    assert_eq!(o.sort_of("F", Features { order: false, subnotes: true }), Sort::Created, "dragging switched off: as made");
    o.drag("F", &n, Features::ALL, 3, 0, NOW);
    o.set_sort("F", Sort::Name);
    assert_eq!(all(&o, &n), ["Alpha", "beta", "delta", "Gamma"], "by name, whatever the case");
    o.set_sort("F", Sort::Created);
    assert_eq!(all(&o, &n), ["beta", "Alpha", "delta", "Gamma"]);
    o.set_sort("F", Sort::Custom);
    assert_eq!(all(&o, &n), ["Gamma", "beta", "Alpha", "delta"], "the dragged order is kept meanwhile");
    assert_eq!(o.sort_of("G", Features::ALL), Sort::Custom, "each folder has its own");
}

#[test]
fn sorted_by_name_or_time_the_notes_are_on_one_level() {
    let n = zyx();
    let mut o = DisplayOrder::default();
    o.indent("F", &n, true, &[1], true, NOW);
    assert_eq!(all(&o, &n), ["beta", "Alpha/1", "delta", "Gamma"]);
    o.set_sort("F", Sort::Name);
    assert_eq!(all(&o, &n), ["Alpha", "beta", "delta", "Gamma"]);
    o.set_sort("F", Sort::Custom);
    assert_eq!(all(&o, &n), ["beta", "Alpha/1", "delta", "Gamma"], "back: subnotes as they were");
}

#[test]
fn dragging_a_note_switches_to_the_custom_order_starting_from_the_one_shown() {
    let n = zyx();
    let mut o = DisplayOrder::default();
    o.set_sort("F", Sort::Name);
    assert!(o.drag("F", &n, Features::ALL, 3, 0, NOW), "Gamma to the top");
    assert_eq!(o.sort_of("F", Features::ALL), Sort::Custom);
    assert_eq!(all(&o, &n), ["Gamma", "Alpha", "beta", "delta"]);
}

#[test]
fn indenting_a_note_switches_to_the_custom_order_too() {
    let n = zyx();
    let mut o = DisplayOrder::default();
    o.set_sort("F", Sort::Name);
    assert!(o.indent("F", &n, true, &[1], true, NOW));
    assert_eq!(o.sort_of("F", Features::ALL), Sort::Custom);
    assert_eq!(all(&o, &n), ["Alpha", "beta/1", "delta", "Gamma"]);
}

#[test]
fn the_sort_is_kept_in_the_note_order_file_and_follows_renames() {
    let mut o = DisplayOrder::default();
    o.set_sort("F", Sort::Name);
    o.set_sort("F/Sub", Sort::Created);
    let back = DisplayOrder::from_json(&o.to_json());
    assert_eq!(back, o);
    assert_eq!(o.to_json()["sort"]["F"], "name");
    let mut r = back;
    r.folder_renamed("F", "H");
    assert_eq!(r.sort_of("H", Features::ALL), Sort::Name);
    assert_eq!(r.sort_of("H/Sub", Features::ALL), Sort::Created);
    assert_eq!(r.sort_of("F", Features::ALL), Sort::Custom);
}

/// Two devices of one synced vault: each changes another folder, then saves. Neither loses the
/// other's change (a folder changed here goes as here; one left alone takes what the file has).
#[test]
fn a_save_keeps_what_another_device_changed_in_another_folder() {
    let dir = Tmp::new();
    let n = abc();
    let base = DisplayOrder::load(dir.path());
    let (mut here, mut there) = (base.clone(), base.clone());
    there.drag("G", &n, Features::ALL, 3, 0, NOW);
    let there = there.save_over(&base, dir.path()).unwrap();
    here.drag("F", &n, Features::ALL, 1, 0, NOW);
    let saved = here.save_over(&base, dir.path()).unwrap();
    let on_disk = DisplayOrder::load(dir.path());
    assert_eq!(saved, on_disk);
    assert_eq!(on_disk.arrange("F", &n, Features::ALL).iter().map(|s| s.note).collect::<Vec<_>>(), [1, 0, 2, 3], "here's drag");
    assert_eq!(on_disk.arrange("G", &n, Features::ALL), there.arrange("G", &n, Features::ALL), "there's drag kept");
    assert_eq!(on_disk.arrange("G", &n, Features::ALL).iter().map(|s| s.note).collect::<Vec<_>>(), [3, 0, 1, 2]);
}

/// A folder changed on both: the device saving last keeps its own order for it.
#[test]
fn a_folder_changed_on_both_devices_goes_as_the_last_save() {
    let dir = Tmp::new();
    let n = abc();
    let base = DisplayOrder::load(dir.path());
    let (mut here, mut there) = (base.clone(), base.clone());
    there.drag("F", &n, Features::ALL, 3, 0, NOW);
    there.save_over(&base, dir.path()).unwrap();
    here.drag("F", &n, Features::ALL, 1, 0, NOW);
    here.save_over(&base, dir.path()).unwrap();
    assert_eq!(DisplayOrder::load(dir.path()).arrange("F", &n, Features::ALL).iter().map(|s| s.note).collect::<Vec<_>>(), [1, 0, 2, 3]);
}

/// A folder of its own under the system's temporary folder, removed when dropped.
struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Tmp {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("onecoat-two-devices-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
