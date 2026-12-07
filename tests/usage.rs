//! The log of shortcuts used, and reminders of the ones not used for a while.

use onecoat_viewer::settings::Action;
use onecoat_viewer::usage::{Usage, DAY};

#[test]
fn uses_are_counted_and_kept() {
    let mut u = Usage::default();
    u.record(Action::Bold, 100);
    u.record(Action::Bold, 200);
    u.record(Action::Pen, 300);
    assert_eq!(u.count(Action::Bold), 2);
    let back = Usage::from_json(&u.to_json());
    assert_eq!(back, u);
    assert_eq!(Usage::from_json(&serde_json::json!({"bold": "x"})).count(Action::Bold), 0);
}

#[test]
fn a_shortcut_not_used_for_a_while_is_recalled_and_the_gap_grows_with_use() {
    let mut u = Usage::default();
    u.learned(Action::Bold, 0);
    assert_eq!(u.reminder(DAY / 2), None, "just learnt");
    assert_eq!(u.reminder(2 * DAY), Some(Action::Bold), "two days without it");
    u.reminded(Action::Bold, 2 * DAY);
    assert_eq!(u.reminder(2 * DAY + 3600), None, "not again at once");
    // Used often: it is recalled only after longer.
    let mut v = Usage::default();
    v.learned(Action::Bold, 0);
    for i in 0..5 {
        v.record(Action::Bold, i * 60);
    }
    assert_eq!(v.reminder(3 * DAY), None);
    assert_eq!(v.reminder(60 * DAY), Some(Action::Bold));
}

#[test]
fn only_learnt_shortcuts_are_recalled_the_longest_unused_first() {
    let mut u = Usage::default();
    u.record(Action::Pen, 0);
    assert_eq!(u.reminder(100 * DAY), None, "never learnt in the tutorial");
    u.learned(Action::Bold, 0);
    u.learned(Action::Italic, 5 * DAY);
    assert_eq!(u.reminder(30 * DAY), Some(Action::Bold));
}
