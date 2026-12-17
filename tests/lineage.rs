//! Lineage files (md/sync_concept.md §5.4): who wrote which version, and when.

use onecoat_viewer::sync::lineage::{parse, Lineage, FOLDER};
use onecoat_viewer::sync::MemoryStore;

fn lineage(device: &str, own: &MemoryStore, others: Vec<(&'static str, MemoryStore)>) -> Lineage {
    let mine = (device.to_string(), own.clone());
    Lineage::new(
        device,
        Box::new(own.clone()),
        Box::new(move || {
            std::iter::once((mine.0.clone(), mine.1.clone()))
                .chain(others.iter().map(|(n, s)| (n.to_string(), s.clone())))
                .filter(|(_, s)| s.exists())
                .map(|(n, s)| (n, s.bytes()))
                .collect()
        }),
    )
}

fn empty() -> MemoryStore {
    let s = MemoryStore::new(vec![]);
    s.delete();
    s
}

#[test]
fn a_line_carries_the_time_after_the_hashes_and_old_readers_skip_it() {
    let own = empty();
    let mut l = lineage("a", &own, vec![]);
    l.record(0xabc, &[0x123], 1_800_000_000_000);
    let text = String::from_utf8(own.bytes()).unwrap();
    assert_eq!(text, "0000000000000abc 0000000000000123 @1800000000000\n");
    assert_eq!(parse(text.as_bytes()), vec![(0xabc, vec![0x123])], "the time is no hash");
}

#[test]
fn a_line_without_a_time_from_an_older_onecoat_still_counts() {
    let b = MemoryStore::new(b"0000000000000abc 0000000000000123\n".to_vec());
    let l = lineage("a", &empty(), vec![("b", b)]);
    assert_eq!(l.last_writer(0xabc), Some(("b".to_string(), None)));
}

#[test]
fn the_last_writer_of_a_version_is_the_device_that_wrote_it() {
    let (a, b) = (empty(), empty());
    let mut la = lineage("a", &a, vec![("b", b.clone())]);
    let mut lb = lineage("b", &b, vec![("a", a.clone())]);
    la.record(0x10, &[0x1], 1000);
    lb.record(0x20, &[0x10], 2000);
    assert_eq!(la.last_writer(0x10), Some(("a".to_string(), Some(1000))));
    assert_eq!(la.last_writer(0x20), Some(("b".to_string(), Some(2000))));
    assert_eq!(la.last_writer(0x30), None, "written outside OneCoat (xnotes)");
    // Both merged alike to the same bytes: the later one counts.
    la.record(0x40, &[0x20], 3000);
    lb.record(0x40, &[0x10], 3500);
    assert_eq!(lb.last_writer(0x40), Some(("b".to_string(), Some(3500))));
}

#[test]
fn the_same_line_is_not_written_twice_in_a_row_whatever_the_time() {
    let own = empty();
    let mut l = lineage("a", &own, vec![]);
    l.record(0xabc, &[0x123], 1000);
    l.record(0xabc, &[0x123], 2000);
    assert_eq!(String::from_utf8(own.bytes()).unwrap().lines().count(), 1);
}

#[test]
fn a_new_note_without_a_parent_is_recorded_so_its_writer_is_known() {
    let own = empty();
    let mut l = lineage("a", &own, vec![]);
    l.record(0xabc, &[], 1000);
    assert_eq!(l.last_writer(0xabc), Some(("a".to_string(), Some(1000))));
    assert_eq!(parse(&own.bytes()), vec![(0xabc, vec![])]);
}

#[test]
fn the_sync_clients_hidden_temp_files_are_no_device() {
    let dir = std::env::temp_dir().join(format!("oc-lineage-{}", std::process::id()));
    let folder = dir.join(FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("b"), "0000000000000abc 0000000000000123 @5\n").unwrap();
    // Nextcloud downloading a newer "b": half a file, hidden.
    std::fs::write(folder.join(".b.~1f"), "0000000000000abd 00000").unwrap();
    let l = Lineage::in_vault(&dir, "a");
    assert_eq!(l.last_writer(0xabc), Some(("b".to_string(), Some(5))));
    assert_eq!(l.last_writer(0xabd), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_note_this_device_made_is_its_own_before_anyone_edits_it() {
    // "+ Add note" writes the file directly, not through a save: it is claimed right after,
    // so its avatar shows this OneCoat, not xnotes (INTENTIONS 184).
    let own = empty();
    let mut l = lineage("a", &own, vec![]);
    let bytes = std::fs::read("tests/fixtures/basic.xnote").unwrap();
    let v = onecoat_viewer::sync::merge::fnv(&bytes);
    assert_eq!(l.last_writer(v), None);
    l.claim(&bytes, 4000);
    assert_eq!(l.last_writer(v), Some(("a".to_string(), Some(4000))));
}

fn session_on(bytes: &[u8], lineage: Option<Lineage>) -> onecoat_viewer::sync::Session {
    use onecoat_viewer::sync::{History, Mode, Session};
    let mut s = Session::open_with(Box::new(MemoryStore::new(bytes.to_vec())), History::memory(), Mode::Smart).unwrap();
    if let Some(l) = lineage {
        s.set_lineage(l);
    }
    s
}

#[test]
fn a_version_no_onecoat_wrote_is_shown_as_xnotes_but_only_on_a_vault() {
    use onecoat_viewer::tribe::Writer;
    let bytes = std::fs::read("tests/fixtures/basic.xnote").unwrap();
    // No lineage (no vault): nobody to show.
    assert_eq!(session_on(&bytes, None).writer(), None);
    // On a vault, a version no OneCoat noted down came from an xnotes app (INTENTIONS 184).
    let own = empty();
    assert_eq!(session_on(&bytes, Some(lineage("a", &own, vec![]))).writer(), Some(Writer::Xnotes));
    // One a OneCoat wrote names that OneCoat.
    let theirs = empty();
    let mut lb = lineage("b", &theirs, vec![]);
    lb.claim(&bytes, 7000);
    let s = session_on(&bytes, Some(lineage("a", &own, vec![("b", theirs.clone())])));
    assert_eq!(s.writer(), Some(Writer::OneCoat { device: "b".into(), at: Some(7000) }));
}
