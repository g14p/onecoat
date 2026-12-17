//! The tribe of OneCoats on one vault: animal names, aliases, "edited 5 minutes ago"
//! (INTENTIONS 178).

use std::collections::{BTreeMap, BTreeSet};

use onecoat_viewer::tribe::{ago, animal_name, display_name, edited_text, initial, names_count, Writer};

#[test]
fn every_device_gets_an_alliterative_animal_name_from_its_id_alone() {
    let n = animal_name("3fa94c0e1b2d7a65");
    assert_eq!(n, animal_name("3fa94c0e1b2d7a65"), "the same id, the same name, on every OneCoat");
    let (adj, animal) = n.split_once(' ').unwrap();
    assert_eq!(adj.chars().next(), animal.chars().next(), "{n} alliterates");
    assert!(n.is_ascii(), "{n}");
    assert!(names_count() > 700, "{}", names_count());
}

#[test]
fn ten_devices_mostly_get_ten_different_names() {
    // Not guaranteed (the id tells devices apart), but rare to clash: of 100 tribes of ten
    // random ids, almost all have ten names.
    let mut clashes = 0;
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    for _ in 0..100 {
        let names: BTreeSet<String> = (0..10)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                animal_name(&format!("{x:016x}"))
            })
            .collect();
        clashes += 10 - names.len();
    }
    assert!(clashes < 15, "{clashes} clashes");
}

#[test]
fn the_names_cover_many_letters() {
    let letters: BTreeSet<char> = (0..2000u64).map(|i| animal_name(&format!("{i:016x}")).chars().next().unwrap()).collect();
    assert!(letters.len() >= 20, "{letters:?}");
}

#[test]
fn an_alias_replaces_the_name_only_here() {
    let id = "00000000000000aa";
    let mut aliases = BTreeMap::new();
    assert_eq!(display_name(id, &aliases), animal_name(id));
    aliases.insert(id.to_string(), " Tom ".to_string());
    assert_eq!(display_name(id, &aliases), "Tom");
    assert_eq!(initial(&display_name(id, &aliases)), "T");
    aliases.insert(id.to_string(), "  ".to_string());
    assert_eq!(display_name(id, &aliases), animal_name(id), "an empty alias is none");
}

#[test]
fn the_avatar_letter_is_the_first_letter_in_upper_case() {
    assert_eq!(initial("Wandering Wombat"), "W");
    assert_eq!(initial("tom"), "T");
    assert_eq!(initial("ödön"), "Ö");
    assert_eq!(initial(""), "?");
}

#[test]
fn ago_reads_like_speech_in_english_and_german() {
    let now = 1_800_000_000_000;
    let min = 60_000;
    assert_eq!(ago(now, now - 20_000, false), "just now");
    assert_eq!(ago(now, now + 5 * min, false), "just now", "a clock ahead elsewhere");
    assert_eq!(ago(now, now - min, false), "1 minute ago");
    assert_eq!(ago(now, now - 5 * min, false), "5 minutes ago");
    assert_eq!(ago(now, now - 5 * min, true), "vor 5 Minuten");
    assert_eq!(ago(now, now - 61 * min, false), "1 hour ago");
    assert_eq!(ago(now, now - 3 * 60 * min, true), "vor 3 Stunden");
    assert_eq!(ago(now, now - 30 * 60 * min, false), "yesterday");
    assert_eq!(ago(now, now - 5 * 24 * 60 * min, false), "5 days ago");
    assert_eq!(ago(now, now - 5 * 24 * 60 * min, true), "vor 5 Tagen");
}

#[test]
fn the_hover_text_says_who_and_when() {
    assert_eq!(edited_text("Wandering Wombat", false, Some("5 minutes ago"), false), "Wandering Wombat edited this 5 minutes ago");
    assert_eq!(edited_text("Tom", false, None, false), "Tom edited this");
    assert_eq!(edited_text("Agile Alpaca", true, Some("just now"), false), "You (Agile Alpaca) edited this just now");
    assert_eq!(edited_text("Tom", false, Some("vor 5 Minuten"), true), "Tom hat das vor 5 Minuten geändert");
}

#[test]
fn every_xnotes_is_one_anonymous_x() {
    // INTENTIONS 184: no names for xnotes apps, all look the same.
    assert_eq!(Writer::Xnotes.letter(), "X");
    assert_eq!(Writer::Xnotes.hover(false), "xnotes edited this");
    assert_eq!(Writer::Xnotes.hover(true), "xnotes hat das geändert");
}
