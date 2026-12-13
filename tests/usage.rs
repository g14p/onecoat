//! Reminders of learnt shortcuts not used for a while (the Rentner): when each was learnt and
//! last recalled; how often and when it was used comes from the usage metrics.

use onecoat_viewer::metrics::Metrics;
use onecoat_viewer::settings::Action;
use onecoat_viewer::usage::Usage;

const D: i64 = 20_000;

#[test]
fn a_shortcut_not_used_for_a_while_is_recalled_and_the_gap_grows_with_use() {
    let m = Metrics::default();
    let mut u = Usage::default();
    u.learned(Action::Bold, D);
    assert_eq!(u.reminder(D, &m), None, "just learnt");
    assert_eq!(u.reminder(D + 1, &m), Some(Action::Bold), "a day without it");
    u.reminded(Action::Bold, D + 1);
    assert_eq!(u.reminder(D + 1, &m), None, "not again the same day");
    // Used often: it is recalled only after longer.
    let mut m = Metrics::default();
    let mut v = Usage::default();
    v.learned(Action::Bold, D);
    for _ in 0..5 {
        m.record("bold", true, D);
    }
    assert_eq!(v.reminder(D + 3, &m), None);
    assert_eq!(v.reminder(D + 32, &m), Some(Action::Bold));
}

#[test]
fn only_learnt_shortcuts_are_recalled_the_longest_unused_first() {
    let mut m = Metrics::default();
    m.record("pen", true, D);
    let mut u = Usage::default();
    assert_eq!(u.reminder(D + 100, &m), None, "never learnt in the tutorial");
    u.learned(Action::Bold, D);
    u.learned(Action::Italic, D + 5);
    assert_eq!(u.reminder(D + 30, &m), Some(Action::Bold));
}

#[test]
fn kept_as_dates_and_read_from_the_old_file() {
    let mut u = Usage::default();
    u.learned(Action::Bold, D);
    u.reminded(Action::Bold, D + 2);
    let v = u.to_json();
    assert_eq!(v["bold"], serde_json::json!({"learned": "2024-10-04", "reminded": "2024-10-06"}));
    assert_eq!(Usage::from_json(&v), u);
    // Before 0.30 the file had seconds and counts of every shortcut.
    let old = serde_json::json!({"bold": {"count": 4, "last": D * 86_400 + 500, "learned": D * 86_400, "reminded": null}, "pen": {"count": 2, "last": 7}});
    let back = Usage::from_json(&old);
    let mut want = Usage::default();
    want.learned(Action::Bold, D);
    assert_eq!(back, want, "only what reminders need is kept");
    let mut m = Metrics::default();
    Usage::carry_over(&old, &mut m);
    assert_eq!(m.get("bold").unwrap().uses, 4, "the old counts go into the metrics");
}

/// Owner: "make reminders that are due appear only when the user is not doing anything for 5
/// seconds" (INTENTIONS 145): before that, the time still to wait.
#[test]
fn a_due_reminder_waits_for_five_seconds_without_input() {
    use onecoat_viewer::usage::{idle_wait, REMINDER_IDLE};
    use std::time::Duration;
    assert_eq!(REMINDER_IDLE, Duration::from_secs(5));
    assert_eq!(idle_wait(Duration::ZERO), Some(Duration::from_secs(5)));
    assert_eq!(idle_wait(Duration::from_millis(4900)), Some(Duration::from_millis(100)));
    assert_eq!(idle_wait(Duration::from_secs(5)), None);
    assert_eq!(idle_wait(Duration::from_secs(60)), None);
}
