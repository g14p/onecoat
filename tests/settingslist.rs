//! Every setting and shortcut by topic: what the settings window lists, its search field and the
//! Ctrl+P palette search.

use onecoat_viewer::settings::{Action, Settings};
use onecoat_viewer::settingslist::{search, toggle_mut, Item, Toggle, Topic};

#[test]
fn every_shortcut_is_listed_once_under_a_topic() {
    let all = Item::all();
    for a in Action::ALL {
        assert_eq!(all.iter().filter(|i| **i == Item::Shortcut(a)).count(), 1, "{a:?}");
    }
    for t in Toggle::ALL {
        assert_eq!(all.iter().filter(|i| **i == Item::Toggle(t)).count(), 1, "{t:?}");
    }
    // Listed topic after topic, in the window's order.
    let order: Vec<usize> = all.iter().map(|i| Topic::ALL.iter().position(|t| *t == i.topic()).unwrap()).collect();
    assert!(order.windows(2).all(|w| w[0] <= w[1]), "grouped by topic");
}

#[test]
fn every_switch_reaches_its_setting() {
    let mut s = Settings::default();
    for t in Toggle::ALL {
        let before = *toggle_mut(&mut s, t);
        *toggle_mut(&mut s, t) = !before;
        let back = Settings::from_json(&s.to_json());
        let mut b = back.clone();
        assert_eq!(*toggle_mut(&mut b, t), !before, "{t:?} is kept in settings.json");
    }
}

#[test]
fn search_finds_settings_in_english_and_german() {
    let has = |q: &str, i: Item| search(q).contains(&i);
    assert!(has("bold", Item::Shortcut(Action::Bold)));
    assert!(has("Fett", Item::Shortcut(Action::Bold)), "the German name");
    assert!(has("unterseite", Item::Toggle(Toggle::Subnotes)));
    assert!(has("vim", Item::Toggle(Toggle::VimEditing)) && has("vim", Item::Toggle(Toggle::VimPaging)));
    assert!(has("scroll speed", Item::ScrollSpeed), "all words, in any order");
    assert!(has("speed scroll", Item::ScrollSpeed));
    assert!(has("sprache", Item::Language));
    assert!(has("typing", Item::Shortcut(Action::Heading1)), "by its topic");
    assert!(has("ctrl+b", Item::Shortcut(Action::Bold)), "by its default keys");
    assert!(!has("bold", Item::Toggle(Toggle::SmartSync)));
    assert!(search("zzzz").is_empty());
    assert_eq!(search("").len(), Item::all().len(), "nothing typed: everything");
    assert_eq!(search("  ").len(), Item::all().len());
}

#[test]
fn closer_matches_come_first() {
    let r = search("search");
    assert_eq!(r.first(), Some(&Item::Shortcut(Action::Search)), "{r:?}");
    let r = search("pen");
    assert_eq!(r.first(), Some(&Item::Shortcut(Action::Pen)), "{r:?}");
}

#[test]
fn ctrl_p_opens_the_palette_by_default() {
    assert_eq!(Action::Palette.default_binding().label(), "Ctrl+P");
    for a in Action::ALL {
        if a != Action::Palette {
            assert_ne!(a.default_binding(), Action::Palette.default_binding(), "{a:?}");
        }
    }
}
