//! The customize mode ("Neu hier"): profiles, the welcome questions, the tutorial steps with the
//! back button, the checks on the practice note, and the profiles' shortcut presets.

use onecoat_viewer::flow::{ListKind, TextFlow};
use onecoat_viewer::profile::{practice_note, profile, Check, Goto, Stage, Step, Wizard, PROFILES, WELCOME};
use onecoat_viewer::settings::{Action, Settings};

#[test]
fn there_are_three_profiles_each_with_its_own_mascot() {
    let ids: Vec<&str> = PROFILES.iter().map(|p| p.id).collect();
    assert_eq!(ids, ["rentner", "winlover", "developer"]);
    let mut m: Vec<_> = PROFILES.iter().map(|p| p.mascot).collect();
    m.dedup();
    assert_eq!(m.len(), 3);
    assert!(profile("nobody").is_none());
}

#[test]
fn every_profile_is_reachable_from_the_welcome_question() {
    fn reach(c: &onecoat_viewer::profile::Choice, out: &mut Vec<&'static str>) {
        for o in c.options {
            match o.to {
                Goto::Profile(id) => out.push(id),
                Goto::Choice(c) => reach(c, out),
            }
        }
    }
    let mut ids = vec![];
    reach(&WELCOME, &mut ids);
    for p in &PROFILES {
        assert!(ids.contains(&p.id), "{} cannot be chosen", p.id);
    }
}

#[test]
fn the_welcome_leads_to_the_profiles() {
    let mut s = Settings::default();
    let mut w = Wizard::new();
    assert_eq!(w.stage, Stage::Choice(&WELCOME));
    w.pick(0, &mut s); // Ich vermeide Computer
    assert_eq!(s.profile.as_deref(), Some("rentner"));
    assert!(matches!(w.stage, Stage::Step(0, 0)));
    w.back(&mut s);
    assert_eq!(w.stage, Stage::Choice(&WELCOME));
    w.pick(1, &mut s); // Ich nutze Computer gerne
    assert!(matches!(w.stage, Stage::Choice(_)));
    w.pick(0, &mut s); // Windows
    assert_eq!(s.profile.as_deref(), Some("winlover"));
    w.back(&mut s);
    w.pick(1, &mut s); // programmiert, Linux
    assert_eq!(s.profile.as_deref(), Some("developer"));
    w.back(&mut s);
    w.back(&mut s);
    assert_eq!(w.stage, Stage::Choice(&WELCOME));
    w.back(&mut s);
    assert_eq!(w.stage, Stage::Choice(&WELCOME), "nothing before the first question");
}

#[test]
fn the_developer_gets_vim_keys_and_the_others_do_not() {
    let mut s = Settings::default();
    (profile("developer").unwrap().preset)(&mut s);
    assert!(s.vim_editing && s.vim_paging, "both vim modes on for the developer");
    for other in ["rentner", "winlover"] {
        (profile(other).unwrap().preset)(&mut s);
        assert!(!s.vim_editing, "{other}: no vim keys while typing (also after going back from the developer)");
        assert!(!s.vim_paging, "{other}: no vim keys on the page either (INTENTIONS 85)");
    }
}

#[test]
fn only_the_winlover_gets_the_notes_order_and_subnotes() {
    let mut s = Settings::default();
    assert!(!s.note_order && !s.subnotes, "off unless a profile turns them on");
    for (id, on) in [("winlover", true), ("rentner", false), ("developer", false), ("winlover", true)] {
        (profile(id).unwrap().preset)(&mut s);
        assert_eq!((s.note_order, s.subnotes), (on, on), "{id}");
    }
    let back = Settings::from_json(&s.to_json());
    assert!(back.note_order && back.subnotes, "kept in settings.json");
}

#[test]
fn the_winlover_gets_onenote_shortcuts() {
    let mut s = Settings::default();
    (profile("winlover").unwrap().preset)(&mut s);
    let b = |a| s.binding(a).label();
    assert_eq!([b(Action::Heading1), b(Action::Heading2), b(Action::Heading3)], ["Ctrl+Alt+1", "Ctrl+Alt+2", "Ctrl+Alt+3"]);
    assert_eq!(b(Action::Underline), "Ctrl+U");
    assert_eq!([b(Action::BulletList), b(Action::NumberedList)], ["Ctrl+.", "Ctrl+/"]);
    assert_eq!(b(Action::FindNotes), "Ctrl+E");
}

#[test]
fn a_preset_starts_from_the_defaults() {
    let mut s = Settings::default();
    s.set_binding(Action::Pen, onecoat_viewer::settings::Binding::parse("Ctrl+Alt+P").unwrap());
    (profile("rentner").unwrap().preset)(&mut s);
    assert_eq!(s.binding(Action::Pen).label(), "P");
}

#[test]
fn going_through_the_rentner_steps_and_back() {
    let mut s = Settings::default();
    let mut w = Wizard::new();
    w.pick(0, &mut s);
    let n = profile("rentner").unwrap().steps.len();
    let mut learns = vec![];
    for i in 0..n {
        assert_eq!(w.stage, Stage::Step(0, i));
        if let Some(Step::Learn { action, .. }) = w.step() {
            learns.push(*action);
        }
        w.next(&mut s);
    }
    assert_eq!(learns, [Action::Heading1, Action::Heading2, Action::Heading3, Action::Bold, Action::BulletList, Action::NumberedList]);
    assert_eq!(w.stage, Stage::Done);
    w.back(&mut s);
    assert_eq!(w.stage, Stage::Step(0, n - 1));
    assert_eq!(w.learning(), None);
    w.back(&mut s);
    w.back(&mut s);
    assert_eq!(w.learning(), Some(Action::BulletList));
}

#[test]
fn a_cancelled_tutorial_is_resumed_where_it_stopped() {
    let mut s = Settings::default();
    let mut w = Wizard::new();
    w.pick(0, &mut s);
    w.next(&mut s);
    w.next(&mut s);
    w.cancel(&mut s);
    assert_eq!(s.tutorial, Some(("rentner".into(), 2)));
    let w2 = Wizard::resume(&s).unwrap();
    assert_eq!(w2.stage, Stage::Step(0, 2));
    // Finishing forgets the place.
    let mut w3 = w2;
    while w3.stage != Stage::Done {
        w3.next(&mut s);
    }
    assert_eq!(s.tutorial, None);
}

fn flow_of(bytes: &[u8]) -> TextFlow {
    let doc = onecoat_viewer::doc::Doc::from_bytes(bytes).unwrap();
    onecoat_viewer::flow::read(doc.asset("flow.xml").expect("the practice note has a flow"))
}

#[test]
fn the_practice_note_has_four_pages_the_third_empty_and_nothing_formatted() {
    let bytes = practice_note("2026-12-07T10:00:00Z");
    let doc = onecoat_viewer::doc::Doc::from_bytes(&bytes).unwrap();
    assert_eq!(doc.page_count(), 4);
    assert!(doc.items(0).iter().filter(|i| onecoat_viewer::doc::kind(i) == "image").count() >= 2, "pictures on the first page");
    assert!(doc.items(2).is_empty(), "the third page is empty");
    // An image's rect is [x, y, width, height] in content px: both pictures fit on the page.
    let page_w = doc.pages()[0]["width"].as_f64().unwrap();
    let page_h = doc.pages()[0]["height"].as_f64().unwrap();
    for it in doc.items(0) {
        let r: Vec<f64> = it["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= page_w && r[1] + r[3] <= page_h, "{r:?} leaves the page");
        assert!((r[2] / r[3] - 480.0 / 320.0).abs() < 1e-6, "kept in shape: {r:?}");
    }
    let flow = flow_of(&bytes);
    assert!(flow.paragraphs.iter().all(|p| p.heading_level == 0 && p.list == ListKind::None));
    assert!(flow.paragraphs.iter().flat_map(|p| &p.runs).all(|r| r.style == Default::default()), "no rich text formatting yet");
    // The flow skips the third page: the break to page 4 says so.
    assert!(flow.paragraphs.iter().any(|p| p.break_before && p.break_to_page == Some(3)));
}

#[test]
fn the_rentner_checks_are_unmet_on_the_practice_note_and_met_when_formatted() {
    let mut flow = flow_of(&practice_note("2026-12-07T10:00:00Z"));
    let steps = profile("rentner").unwrap().steps;
    let checks: Vec<&Check> = steps.iter().filter_map(|s| if let Step::Learn { check, .. } = s { Some(check) } else { None }).collect();
    for c in &checks {
        assert!(!c.met(&flow), "{c:?} met before anything was done");
        assert!(c.found(&flow), "{c:?} has its text in the practice note");
    }
    for c in &checks {
        c.fulfil(&mut flow);
        assert!(c.met(&flow), "{c:?}");
    }
}

mod videos {
    use onecoat_viewer::profile::{parse_video_urls, profile, video_url, Step};

    #[test]
    fn the_sync_video_link_comes_from_video_urls_json() {
        assert_eq!(video_url("nextcloud_sync").as_deref(), Some("https://www.youtube.com/watch?v=m98eVsopmI4"));
        // The Rentner's video step names that entry.
        let steps = profile("rentner").unwrap().steps;
        assert!(steps.iter().any(|s| matches!(s, Step::Video { video: "nextcloud_sync", .. })));
    }

    #[test]
    fn a_missing_empty_or_broken_entry_means_no_video_yet() {
        let m = parse_video_urls(r#"{"a": "https://x.example/v", "b": "", "c": 5}"#);
        assert_eq!(m.get("a").map(String::as_str), Some("https://x.example/v"));
        assert!(!m.contains_key("b") && !m.contains_key("c"));
        assert!(parse_video_urls("{ not json").is_empty());
        assert_eq!(video_url("no_such_video"), None);
    }
}

#[test]
fn only_the_rentner_is_offered_to_print_the_shortcuts() {
    let offers: Vec<(&str, bool)> = PROFILES.iter().map(|p| (p.id, p.offers_print)).collect();
    assert_eq!(offers, [("rentner", true), ("winlover", false), ("developer", false)]);
    // Nor do the others' steps mention it.
    for p in PROFILES.iter().filter(|p| !p.offers_print) {
        for s in p.steps {
            let text = match s {
                Step::Say(t) | Step::Learn { text: t, .. } | Step::Ask { text: t, .. } | Step::Video { text: t, .. } => t,
            };
            assert!(!text.de.contains("ausdrucken") && !text.en.contains("print"), "{}", p.id);
        }
    }
}

#[test]
fn usage_metrics_are_on_by_default_and_a_profile_keeps_them_on() {
    // On by default (INTENTIONS 77); the Rentner's reminders need them.
    let mut s = Settings::default();
    assert!(s.usage_metrics);
    for id in ["rentner", "winlover", "developer"] {
        (profile(id).unwrap().preset)(&mut s);
        assert!(s.usage_metrics, "{id}");
    }
    // Turned off, a profile other than the Rentner leaves them off; the Rentner turns them on.
    s.usage_metrics = false;
    (profile("winlover").unwrap().preset)(&mut s);
    assert!(!s.usage_metrics);
    assert!(!Settings::from_json(&s.to_json()).usage_metrics, "an off kept in settings.json stays off");
    (profile("rentner").unwrap().preset)(&mut s);
    assert!(s.usage_metrics);
    // A settings.json without the key gets the default.
    let mut v = s.to_json();
    v.as_object_mut().unwrap().remove("usage_metrics");
    assert!(Settings::from_json(&v).usage_metrics);
}

/// Ctrl+E exports a PDF (INTENTIONS 96), except for the Winlover, whose Ctrl+E is OneNote's
/// search; the export then takes Find notes' old key.
#[test]
fn ctrl_e_exports_except_for_the_winlover() {
    let s = Settings::default();
    assert_eq!(s.binding(Action::ExportPdf).label(), "Ctrl+E");
    let mut w = Settings::default();
    (profile("winlover").unwrap().preset)(&mut w);
    assert_eq!(w.binding(Action::FindNotes).label(), "Ctrl+E");
    assert_eq!(w.binding(Action::ExportPdf).label(), "Ctrl+Shift+F");
}
