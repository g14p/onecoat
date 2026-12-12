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
    // "pen" finds the speed fountain pen (its settings or its key) before the pencil.
    let r = search("pen");
    assert!(matches!(r.first(), Some(Item::SpeedPen | Item::Shortcut(Action::Pen))), "{r:?}");
    let at = |i: Item| r.iter().position(|x| *x == i).unwrap();
    assert!(at(Item::Shortcut(Action::Pen)) < at(Item::Shortcut(Action::Pencil)), "{r:?}");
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

#[test]
fn shortcuts_are_listed_by_the_mode_they_work_in() {
    use onecoat_viewer::modes::Scope;
    use onecoat_viewer::settingslist::Fixed;
    // The settings first, then the shortcuts mode by mode, the debug settings last.
    let modes = [Topic::Everywhere, Topic::Panes, Topic::Paging, Topic::Lists, Topic::Typing];
    let at = |t: Topic| Topic::ALL.iter().position(|x| *x == t).unwrap();
    assert!(modes.windows(2).all(|w| at(w[0]) + 1 == at(w[1])), "the modes in a row, in this order");
    assert_eq!(*Topic::ALL.last().unwrap(), Topic::Debug);
    for a in Action::ALL {
        let want = match a.scope() {
            Scope::Everywhere => Topic::Everywhere,
            Scope::Panes => Topic::Panes,
            Scope::Page => Topic::Paging,
            Scope::Lists => Topic::Lists,
            Scope::Typing => Topic::Typing,
        };
        assert_eq!(Item::Shortcut(a).topic(), want, "{a:?}");
    }
    assert_eq!(Action::Pen.scope(), Scope::Page);
    assert_eq!(Action::ScrollDown.scope(), Scope::Page);
    assert_eq!(Action::Save.scope(), Scope::Everywhere);
    assert_eq!(Action::Bold.scope(), Scope::Typing);
    // The keys that cannot be changed are listed too, so each mode's list is whole.
    let all = Item::all();
    let fixed: Vec<Fixed> = all.iter().filter_map(|i| if let Item::Fixed(f) = i { Some(*f) } else { None }).collect();
    assert_eq!(fixed.len(), Fixed::ALL.len());
    let keys_in = |t: Topic| fixed.iter().filter(|f| Item::Fixed(**f).topic() == t).map(|f| f.keys()).collect::<Vec<_>>();
    assert!(keys_in(Topic::Panes).contains(&":q") && keys_in(Topic::Panes).contains(&":qa"));
    assert!(keys_in(Topic::Paging).iter().any(|k| k.contains("4j")));
    assert_eq!(Item::Shortcut(Action::PaneLeft).topic(), Topic::Panes);
    assert_eq!(Item::Shortcut(Action::ListDown).topic(), Topic::Lists);
}

#[test]
fn only_typed_commands_and_the_systems_keys_stay_fixed() {
    // Owner: "make all shortcuts of onecoat variable in the settings". What stays: Alt alone
    // (the menu), the command line's :q and :qa, vim's counts and editing grammar, and the
    // keyboard's own PageDown/PageUp and arrows (Space and Shift+Space, Home and End can change).
    use onecoat_viewer::settingslist::Fixed;
    let keys: Vec<&str> = Fixed::ALL.iter().map(|f| f.keys()).collect();
    assert_eq!(keys, ["Alt", ":q", ":qa", "4j, 22k, 5G", "PageDown / PageUp", "Arrow keys", "Escape", "h j k l, w b e, 5jdd, ciw, yy, p, u, v V, i a o"]);
}
