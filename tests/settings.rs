//! Settings (Ctrl+,): shortcuts, sync mode, scrolling; kept as JSON, forgiving when edited by hand.

use eframe::egui::{Key, Modifiers};
use onecoat_viewer::settings::{Action, Binding, NoteKind, Settings};
use serde_json::json;

#[test]
fn the_default_shortcuts_are_the_agreed_ones() {
    let s = Settings::default();
    let b = |a| s.binding(a).label();
    assert_eq!(b(Action::Hand), "V");
    assert_eq!(b(Action::Lasso), "S");
    assert_eq!(b(Action::Text), "T");
    assert_eq!(b(Action::InsertPicture), "I");
    assert_eq!(b(Action::InsertPage), "Shift+I");
    assert_eq!([b(Action::ScrollLeft), b(Action::ScrollDown), b(Action::ScrollUp), b(Action::ScrollRight)], ["H", "J", "K", "L"]);
    assert_eq!(b(Action::Search), "Ctrl+F");
    assert_eq!(b(Action::SearchSlash), "/");
    assert_eq!(b(Action::Settings), "Ctrl+,");
    assert_eq!(b(Action::Fullscreen), "F11");
    assert_eq!([b(Action::Pen), b(Action::Pencil), b(Action::Highlighter)], ["P", "Shift+P", "Shift+H"]);
    assert_eq!(b(Action::Eraser), "E");
    assert_eq!(b(Action::Colors), "C", "the colour palette (INTENTIONS 91)");
    // No two actions that can work at the same time share a key (J scrolls on the page and
    // moves down a list: the two never meet).
    for x in Action::ALL {
        for y in Action::ALL {
            if x != y && x.meets(y) {
                assert_ne!(s.binding(x), s.binding(y), "{x:?} and {y:?}");
            }
        }
    }
}

#[test]
fn every_shortcut_can_be_changed() {
    // Owner: "please after fixing that, also make all shortcuts of onecoat variable in the settings".
    let s = Settings::default();
    let b = |a| s.binding(a).label();
    assert_eq!([b(Action::OpenVault), b(Action::OpenNote), b(Action::Quit), b(Action::RedoAlt)], ["Ctrl+O", "Ctrl+Shift+O", "Ctrl+Q", "Ctrl+Shift+Z"]);
    assert_eq!([b(Action::PaneLeft), b(Action::PaneRight), b(Action::BookmarkAdd), b(Action::CommandLine)], ["Ctrl+W H", "Ctrl+W L", "Ctrl+B A", ":"]);
    assert_eq!([b(Action::ScreenDown), b(Action::ScreenUp), b(Action::NoteStart), b(Action::NoteEnd)], ["Space", "Shift+Space", "Home", "End"]);
    assert_eq!([b(Action::ZoomIn), b(Action::ZoomOut), b(Action::ZoomReset), b(Action::FitWidth)], ["Ctrl++", "Ctrl+−", "Ctrl+0", "Ctrl+Shift++"]);
    assert_eq!([b(Action::DeleteSelection), b(Action::Deselect), b(Action::OtherPageDown), b(Action::OtherPageUp)], ["Delete", "Escape", "Shift+J", "Shift+K"]);
    assert_eq!([b(Action::ListDown), b(Action::ListUp), b(Action::ListOut), b(Action::ListIn)], ["J", "K", "H", "L"]);
    assert_eq!([b(Action::ListRename), b(Action::ListRenameVim), b(Action::ListNew), b(Action::ListAll), b(Action::ListDelete)], ["F2", "C I W", "A", "Ctrl+A", "Delete"]);
    assert_eq!([b(Action::ListIndent), b(Action::ListOutdent), b(Action::ListSplit), b(Action::ListMarkSplit), b(Action::ListMarkSelect)], ["Tab", "Shift+Tab", "V", "S", "M S"]);
    assert_eq!([b(Action::ListSelectDown), b(Action::ListSelectUp)], ["Shift+J", "Shift+K"]);
    assert_eq!([b(Action::Indent), b(Action::Outdent), b(Action::DeleteToLineStart), b(Action::DeleteToLineEnd)], ["Tab", "Shift+Tab", "Ctrl+U", "Ctrl+K"]);
    // Each is kept in settings.json and read back.
    let mut c = Settings::default();
    c.set_binding(Action::Quit, Binding::parse("Ctrl+Alt+Q").unwrap());
    c.set_binding(Action::PaneLeft, Binding::parse("Ctrl+W Left").unwrap());
    c.set_binding(Action::ListRenameVim, Binding::parse("R N").unwrap());
    let back = Settings::from_json(&c.to_json());
    assert_eq!(back.binding(Action::Quit).label(), "Ctrl+Alt+Q");
    assert_eq!(back.binding(Action::PaneLeft).label(), "Ctrl+W Left");
    assert_eq!(back.binding(Action::ListRenameVim).label(), "R N");
}

#[test]
fn a_shortcut_can_be_a_sequence_of_up_to_three_presses() {
    let b = Binding::parse("C I W").unwrap();
    assert_eq!(b.presses().len(), 3);
    assert_eq!(b.label(), "C I W");
    let c = Binding::parse("Ctrl+W Shift+H").unwrap();
    assert_eq!(c.presses().len(), 2);
    assert!(c.presses()[0].ctrl && c.presses()[1].shift);
    assert_eq!(c.label(), "Ctrl+W Shift+H");
    assert!(Binding::parse("A B C D").is_none(), "at most three");
    assert!(Binding::parse("Ctrl+W Nonsense").is_none());
    // A sequence is never a single press.
    assert!(!c.matches(Key::H, Modifiers::SHIFT));
    assert!(Binding::from_presses(&c.presses()).unwrap() == c);
}

#[test]
fn a_changed_shortcut_swaps_only_with_one_that_works_at_the_same_time() {
    let mut s = Settings::default();
    // L moves into a list on its own (ListIn), and scrolls right on the page: no swap there.
    assert_eq!(s.set_binding(Action::ListDown, Binding::parse("L").unwrap()), Some(Action::ListIn), "same mode: they swap");
    assert_eq!(s.binding(Action::ListIn).label(), "J");
    assert_eq!(s.binding(Action::ScrollRight).label(), "L", "the page's L stays");
    let mut t = Settings::default();
    assert_eq!(t.set_binding(Action::ListNew, Binding::parse("V").unwrap()), Some(Action::ListSplit));
    assert_eq!(t.binding(Action::Hand).label(), "V", "the page's V is another mode");
}

#[test]
fn shortcuts_parse_and_print_back() {
    for s in ["V", "Shift+I", "Ctrl+F", "Ctrl+,", "/", "Ctrl+Shift+Z", "Alt+F4", "Ctrl++"] {
        let b = Binding::parse(s).unwrap_or_else(|| panic!("{s}"));
        assert_eq!(Binding::parse(&b.label()), Some(b), "{s} -> {}", b.label());
    }
    assert_eq!(Binding::parse("ctrl+shift+i"), Binding::parse("Ctrl+Shift+I"));
    assert_eq!(Binding::parse("Hyper+X"), None);
    assert_eq!(Binding::parse("Ctrl+NoSuchKey"), None);
    assert_eq!(Binding::parse(""), None);
}

#[test]
fn a_key_triggers_exactly_its_action() {
    let s = Settings::default();
    assert_eq!(s.action_for(Key::I, Modifiers::NONE), Some(Action::InsertPicture));
    assert_eq!(s.action_for(Key::I, Modifiers::SHIFT), Some(Action::InsertPage), "Shift+I is not I");
    assert_eq!(s.action_for(Key::S, Modifiers::NONE), Some(Action::Lasso));
    assert_eq!(s.action_for(Key::S, Modifiers::CTRL), Some(Action::Save), "Ctrl+S is not S");
    assert_eq!(s.action_for(Key::Comma, Modifiers::CTRL), Some(Action::Settings));
    assert_eq!(s.action_for(Key::Comma, Modifiers::COMMAND), Some(Action::Settings), "Cmd on a Mac");
    // "/" is Shift+7 on a German keyboard: Shift does not stop it.
    assert_eq!(s.action_for(Key::Slash, Modifiers::SHIFT), Some(Action::SearchSlash));
    assert_eq!(s.action_for(Key::Q, Modifiers::NONE), None);
}

#[test]
fn giving_a_taken_key_swaps_the_two() {
    let mut s = Settings::default();
    let lasso = s.binding(Action::Lasso);
    let hand = s.binding(Action::Hand);
    let other = s.set_binding(Action::Hand, lasso);
    assert_eq!(other, Some(Action::Lasso));
    assert_eq!(s.binding(Action::Hand), lasso);
    assert_eq!(s.binding(Action::Lasso), hand, "the lasso takes the hand's old key");
    s.reset_keys();
    assert_eq!(s, Settings::default());
}

#[test]
fn settings_survive_a_round_trip_and_bad_files() {
    let mut s = Settings::default();
    s.smart_sync = false;
    s.scroll_speed = 1.75;
    s.debug = true;
    s.touchpad_zoom = true;
    s.set_binding(Action::Hand, Binding::parse("Ctrl+Alt+H").unwrap());
    let dir = std::env::temp_dir().join(format!("ocv-settings-{}", std::process::id()));
    let f = dir.join("settings.json");
    s.save(&f).unwrap();
    assert_eq!(Settings::load(&f), s);
    // Broken or missing values fall back; known ones are kept; out of range is clamped.
    let v = json!({"smart_sync": "yes", "scroll_speed": 99, "shortcuts": {"hand": "Nonsense+Q", "lasso": "W", "nope": "X"}});
    let t = Settings::from_json(&v);
    assert!(t.smart_sync);
    assert_eq!(t.scroll_speed, 10.0, "up to 10x (owner: \"currently maximum is 4x please make it 10\")");
    assert_eq!(Settings::from_json(&json!({"scroll_speed": 9.5})).scroll_speed, 9.5);
    assert_eq!(t.binding(Action::Hand).label(), "V");
    assert_eq!(t.binding(Action::Lasso).label(), "W");
    assert!(!t.touchpad_zoom, "touchpad zoom is off unless switched on");
    std::fs::write(&f, b"{ not json").unwrap();
    assert_eq!(Settings::load(&f), Settings::default());
    assert_eq!(Settings::load(&dir.join("missing.json")), Settings::default());
}

#[test]
fn the_language_is_kept_and_a_broken_one_falls_back() {
    use onecoat_viewer::when::Language;
    let mut s = Settings::default();
    s.language = Language::German;
    let back = Settings::from_json(&s.to_json());
    assert_eq!(back.language, Language::German);
    s.language = Language::English;
    assert_eq!(Settings::from_json(&s.to_json()).language, Language::English);
    let t = Settings::from_json(&json!({"language": "klingon"}));
    assert_eq!(t.language, Settings::default().language, "unknown: the system's");
}

#[test]
fn gpu_strokes_are_off_until_switched_on_and_kept() {
    // The owner's card may not support it: off by default, and a settings file without it stays off.
    assert!(!Settings::default().gpu_strokes);
    assert!(!Settings::from_json(&json!({"version": 1})).gpu_strokes);
    let mut s = Settings::default();
    s.gpu_strokes = true;
    assert!(Settings::from_json(&s.to_json()).gpu_strokes);
    assert!(!Settings::from_json(&json!({"gpu_strokes": "yes"})).gpu_strokes);
}

#[test]
fn formatting_shortcuts_take_the_part_of_the_line_by_default_and_the_choice_is_kept() {
    assert!(Settings::default().format_whole_part);
    let mut s = Settings::default();
    s.format_whole_part = false;
    assert!(!Settings::from_json(&s.to_json()).format_whole_part);
    assert!(Settings::from_json(&json!({})).format_whole_part, "older settings files: on");
}

#[test]
fn f1_opens_the_help() {
    assert_eq!(Settings::default().binding(Action::Help), Binding::parse("F1").unwrap());
}

#[test]
fn formatting_in_the_flow_has_shortcuts_of_its_own() {
    let s = Settings::default();
    let b = |a| s.binding(a).label();
    assert_eq!([b(Action::Heading1), b(Action::Heading2), b(Action::Heading3)], ["Ctrl+1", "Ctrl+2", "Ctrl+3"]);
    assert_eq!([b(Action::Bold), b(Action::Italic), b(Action::Underline)], ["Ctrl+B", "Ctrl+I", "Ctrl+Shift+U"]);
    assert_eq!([b(Action::BulletList), b(Action::NumberedList)], ["Ctrl+.", "Ctrl+/"]);
    assert!(Action::Bold.in_flow() && Action::Heading1.in_flow() && !Action::Pen.in_flow());
    // Only flow actions are looked up as such.
    assert_eq!(s.flow_action_for(Key::B, Modifiers::CTRL), Some(Action::Bold));
    assert_eq!(s.flow_action_for(Key::F, Modifiers::CTRL), None, "Ctrl+F is not a flow action");
}

#[test]
fn the_profile_and_the_tutorial_place_are_kept() {
    let mut s = Settings::default();
    assert_eq!(s.profile, None);
    s.profile = Some("rentner".into());
    s.tutorial = Some(("rentner".into(), 3));
    let back = Settings::from_json(&s.to_json());
    assert_eq!(back.profile.as_deref(), Some("rentner"));
    assert_eq!(back.tutorial, Some(("rentner".into(), 3)));
    let broken = Settings::from_json(&json!({"profile": 5, "tutorial": {"profile": "x"}}));
    assert_eq!((broken.profile, broken.tutorial), (None, None));
}

#[test]
fn the_two_vim_switches_are_kept_and_page_keys_follow_theirs() {
    let s = Settings::default();
    // The default is the developer's: both vim modes on (INTENTIONS 85).
    assert!(s.vim_editing, "vim keys while typing: on, as for the developer");
    assert!(s.vim_paging, "h j k l on the page: on");
    assert_eq!(s.action_for(Key::J, Modifiers::NONE), Some(Action::ScrollDown));
    let mut s = s;
    s.vim_editing = true;
    s.vim_paging = false;
    let back = Settings::from_json(&s.to_json());
    assert!(back.vim_editing && !back.vim_paging);
    for k in [Key::H, Key::J, Key::K, Key::L, Key::Slash] {
        assert_eq!(back.action_for(k, Modifiers::NONE), None, "{k:?} does nothing with vim's page keys off");
    }
    assert_eq!(back.action_for(Key::F, Modifiers::CTRL), Some(Action::Search), "Ctrl+F still searches");
    assert_eq!(back.action_for(Key::P, Modifiers::NONE), Some(Action::Pen), "the other one-key shortcuts stay");
}

mod learning {
    use eframe::egui::{Key, Modifiers as M};
    use onecoat_viewer::settings::{learnable, Binding, Unlearnable};

    #[test]
    fn a_combination_with_ctrl_or_alt_is_learnt() {
        assert_eq!(learnable(Key::Num1, M::CTRL), Ok(Binding::parse("Ctrl+1").unwrap()));
        assert_eq!(learnable(Key::H, M::CTRL | M::ALT), Ok(Binding::parse("Ctrl+Alt+H").unwrap()));
        assert_eq!(learnable(Key::B, M::ALT), Ok(Binding::parse("Alt+B").unwrap()));
        assert_eq!(learnable(Key::F5, M::NONE), Ok(Binding::parse("F5").unwrap()), "a function key alone is fine");
    }

    #[test]
    fn keys_that_type_or_are_taken_are_not() {
        assert_eq!(learnable(Key::H, M::NONE), Err(Unlearnable::Types));
        assert_eq!(learnable(Key::H, M::SHIFT), Err(Unlearnable::Types));
        for k in [Key::C, Key::X, Key::V, Key::A, Key::Z, Key::Y, Key::S, Key::F, Key::Q, Key::O] {
            assert_eq!(learnable(k, M::CTRL), Err(Unlearnable::Reserved), "{k:?}");
        }
        assert_eq!(learnable(Key::Z, M::CTRL | M::SHIFT), Err(Unlearnable::Reserved), "redo");
        for k in [Key::ArrowLeft, Key::Backspace, Key::Enter, Key::Tab, Key::Escape, Key::Home] {
            assert_eq!(learnable(k, M::CTRL), Err(Unlearnable::Editing), "{k:?}");
        }
        assert_eq!(learnable(Key::F1, M::NONE), Err(Unlearnable::Reserved), "help");
        assert_eq!(learnable(Key::F11, M::NONE), Err(Unlearnable::Reserved), "full screen");
    }

    #[test]
    fn a_modifier_key_on_its_own_is_never_learnt() {
        // Ctrl+Alt+1 arrives as Ctrl, then Alt (with Ctrl held), then 1: only the 1 counts.
        for k in [Key::AltLeft, Key::AltRight, Key::ControlLeft, Key::ControlRight, Key::ShiftLeft, Key::ShiftRight, Key::SuperLeft, Key::SuperRight] {
            assert_eq!(learnable(k, M::CTRL), Err(Unlearnable::Modifier), "{k:?}");
        }
    }
}

/// What "+ Add note", Ctrl+N and A or % in the notes list make (INTENTIONS 93, 120): A4 upright
/// until another kind is chosen; the choice is kept, a broken one falls back.
#[test]
fn the_default_note_kind_is_a4_upright_and_kept() {
    assert_eq!(Settings::default().new_note, NoteKind::Upright);
    for k in NoteKind::ALL {
        let mut s = Settings::default();
        s.new_note = k;
        assert_eq!(Settings::from_json(&s.to_json()).new_note, k);
    }
    assert_eq!(Settings::from_json(&json!({"new_note": "canvas"})).new_note, NoteKind::Canvas);
    assert_eq!(Settings::from_json(&json!({"new_note_kind": "scroll"})).new_note, NoteKind::Upright);
}

/// Settings saved before 0.38 hold the old default, A4 landscape, under "new_note": it becomes
/// upright once; another kind stays, and a choice saved since stays too (INTENTIONS 120).
#[test]
fn the_old_landscape_default_moves_to_upright_once() {
    assert_eq!(Settings::from_json(&json!({"new_note": "a4_landscape"})).new_note, NoteKind::Upright);
    assert_eq!(Settings::from_json(&json!({"new_note": "canvas"})).new_note, NoteKind::Canvas);
    assert_eq!(Settings::from_json(&json!({"new_note_kind": "a4_landscape"})).new_note, NoteKind::Landscape);
    assert_eq!(Settings::from_json(&json!({"new_note_kind": "canvas", "new_note": "a4_upright"})).new_note, NoteKind::Canvas);
}

/// The notes list's width (INTENTIONS 94): 2.8 inches (96 points each) until dragged or set
/// with the slider; kept in the settings, so nothing else changes it; a width out of range is
/// brought into it.
#[test]
fn the_notes_list_is_2_8_inches_wide_until_changed_and_keeps_its_width() {
    use onecoat_viewer::settings::NOTES_WIDTH_RANGE;
    let s = Settings::default();
    assert!((s.notes_width - 2.8 * 96.0).abs() < 0.01);
    let mut t = s.clone();
    t.notes_width = 400.0;
    assert_eq!(Settings::from_json(&t.to_json()).notes_width, 400.0);
    assert_eq!(Settings::from_json(&json!({"notes_width": 5.0})).notes_width, *NOTES_WIDTH_RANGE.start());
    assert_eq!(Settings::from_json(&json!({"notes_width": 99999.0})).notes_width, *NOTES_WIDTH_RANGE.end());
    assert!((Settings::from_json(&json!({"version": 1})).notes_width - 2.8 * 96.0).abs() < 0.01, "an older file: the default");
}

#[test]
fn drawing_after_a_tap_is_off_by_default_and_kept() {
    let s = onecoat_viewer::settings::Settings::default();
    assert!(!s.tap_drag_draw);
    let mut on = s.clone();
    on.tap_drag_draw = true;
    let back = onecoat_viewer::settings::Settings::from_json(&on.to_json());
    assert!(back.tap_drag_draw);
}

#[test]
fn g_and_shift_g_go_to_the_first_and_last_page_only_with_vim_paging() {
    let mut s = Settings::default();
    s.vim_paging = true;
    assert_eq!(s.action_for(Key::G, Modifiers::NONE), Some(Action::FirstPage));
    assert_eq!(s.action_for(Key::G, Modifiers::SHIFT), Some(Action::LastPage));
    assert!(Action::FirstPage.is_vim() && Action::LastPage.is_vim());
    s.vim_paging = false;
    assert_eq!(s.action_for(Key::G, Modifiers::NONE), None);
    assert_eq!(s.action_for(Key::G, Modifiers::SHIFT), None);
}

#[test]
fn gg_needs_g_twice_in_a_row() {
    use onecoat_viewer::settings::PressedTwice;
    let mut t = PressedTwice::default();
    assert!(!t.press(true), "one g only waits");
    assert!(t.press(true), "the second g goes");
    assert!(!t.press(true), "a third starts over");
    assert!(t.press(true));
    t.press(true);
    assert!(!t.press(false), "another key between");
    assert!(!t.press(true));
    assert!(t.press(true));
}

#[test]
fn digits_before_a_key_make_its_count() {
    use onecoat_viewer::settings::Count;
    let mut c = Count::default();
    assert!(!c.digit(0), "0 alone is no count");
    assert!(c.digit(2) && c.digit(2));
    assert_eq!(c.take(), Some(22));
    assert_eq!(c.take(), None, "used up");
    c.digit(4);
    c.digit(0);
    assert_eq!(c.peek(), Some(40));
    c.clear();
    assert_eq!(c.take(), None);
    for _ in 0..9 {
        c.digit(9);
    }
    assert_eq!(c.take(), Some(9999), "kept sane");
}

/// Ink follows the typed text unless switched off, and the choice is kept (INTENTIONS 122).
#[test]
fn ink_follows_text_by_default_and_is_kept() {
    assert!(Settings::default().ink_follows_text);
    let mut s = Settings::default();
    s.ink_follows_text = false;
    assert!(!Settings::from_json(&s.to_json()).ink_follows_text);
}

#[test]
fn smart_overflow_defaults_on_and_is_kept() {
    let s = onecoat_viewer::settings::Settings::default();
    assert!(s.smart_overflow);
    let mut off = s.clone();
    off.smart_overflow = false;
    let back = onecoat_viewer::settings::Settings::from_json(&off.to_json());
    assert!(!back.smart_overflow);
}

#[test]
fn remembering_the_place_is_on_and_bookmarks_hidden_by_default() {
    let s = onecoat_viewer::settings::Settings::default();
    assert!(s.remember_place && !s.show_bookmarks);
    let mut c = s.clone();
    c.remember_place = false;
    c.show_bookmarks = true;
    let back = onecoat_viewer::settings::Settings::from_json(&c.to_json());
    assert!(!back.remember_place && back.show_bookmarks);
}

#[test]
fn the_speed_pen_is_kept_in_settings_json_with_xnotes_names() {
    // Owner: "it should if possible be saved to my settings.json".
    use onecoat_viewer::draw::SpeedPen;
    let mut s = Settings::default();
    assert_eq!(s.speed_pen, SpeedPen::default());
    assert_eq!(s.pen_width, 3.0);
    s.speed_pen = SpeedPen { strength: 0.46, smoothing: 0.1, top: 0.9 };
    s.pen_width = 5.0;
    let v = s.to_json();
    assert_eq!(v["speed_pen"]["speed_strength"], 0.46);
    assert_eq!(v["speed_pen"]["speed_smoothing"], 0.1);
    assert_eq!(v["speed_pen"]["speed_top"], 0.9);
    assert_eq!(v["speed_pen"]["base_width"], 5.0);
    let back = Settings::from_json(&v);
    assert_eq!(back.speed_pen, s.speed_pen);
    assert_eq!(back.pen_width, 5.0);
    // Missing or broken: the defaults; out of range: kept in range.
    let broken = Settings::from_json(&serde_json::json!({"speed_pen": {"speed_strength": "x", "speed_top": -3, "speed_smoothing": 9, "base_width": 500}}));
    assert_eq!(broken.speed_pen.strength, 0.8);
    assert!(broken.speed_pen.top > 0.0 && broken.speed_pen.smoothing <= 1.0 && broken.pen_width == 20.0);
}

#[test]
fn tap_draw_is_off_and_its_delays_are_kept_in_settings_json() {
    // Owner: "make both tap-draw delays adjustable in settings and set it off per default".
    use onecoat_viewer::settings::TAP_DELAY_RANGE;
    use onecoat_viewer::tapdraw::{ARM_MS, PAUSE_MS};
    let mut s = Settings::default();
    assert!(!s.tap_drag_draw);
    assert_eq!((s.tap_arm_ms, s.tap_pause_ms), (ARM_MS, PAUSE_MS));
    s.tap_arm_ms = 900.0;
    s.tap_pause_ms = 450.0;
    let v = s.to_json();
    assert_eq!(v["tap_arm_ms"], 900.0);
    assert_eq!(v["tap_pause_ms"], 450.0);
    let back = Settings::from_json(&v);
    assert_eq!((back.tap_arm_ms, back.tap_pause_ms), (900.0, 450.0));
    assert!(!back.tap_drag_draw);
    let wild = Settings::from_json(&serde_json::json!({"tap_arm_ms": 1e9, "tap_pause_ms": -5}));
    assert_eq!((wild.tap_arm_ms, wild.tap_pause_ms), (*TAP_DELAY_RANGE.end(), *TAP_DELAY_RANGE.start()));
}

#[test]
fn arrow_keys_are_shown_by_name() {
    // The window's font has no arrow glyphs (⏴ showed as a box).
    assert_eq!(Binding::parse("Ctrl+W Left").unwrap().label(), "Ctrl+W Left");
    assert_eq!(Binding::parse("Shift+Down").unwrap().label(), "Shift+Down");
    assert_eq!(Binding::parse("Ctrl+W ⏴").unwrap(), Binding::parse("Ctrl+W Left").unwrap(), "the old way still reads");
}

/// The stroke-text overlap handler (md/stroke-text-overlap.md): on, a clearance of 2 mm kept and
/// clamped to -2..10 mm, and the debug view of the drawings off until switched on.
#[test]
fn the_stroke_text_overlap_handler_settings_are_kept_and_clamped() {
    let d = Settings::default();
    assert!(d.ink_follows_text);
    assert_eq!(d.drawing_clearance_mm, 2.0);
    assert!(!d.show_drawings);
    assert!(!d.show_parents);
    let mut s = d.clone();
    s.show_parents = true;
    assert!(Settings::from_json(&s.to_json()).show_parents, "Show parents is kept");
    s.drawing_clearance_mm = -1.5;
    s.show_drawings = true;
    s.ink_follows_text = false;
    let back = Settings::from_json(&s.to_json());
    assert_eq!((back.drawing_clearance_mm, back.show_drawings, back.ink_follows_text), (-1.5, true, false));
    assert_eq!(Settings::from_json(&json!({"drawing_clearance_mm": 40})).drawing_clearance_mm, 10.0);
    assert_eq!(Settings::from_json(&json!({"drawing_clearance_mm": -9})).drawing_clearance_mm, -2.0);
    assert_eq!(Settings::from_json(&json!({"drawing_clearance_mm": "far"})).drawing_clearance_mm, 2.0);
}

#[test]
fn this_device_gets_a_random_name_once_and_keeps_it() {
    // The lineage file's name in the vault (md/sync_concept.md §5.4): random, never the user's
    // name or address, and the same on every run.
    let mut s = Settings::default();
    assert!(s.device.is_empty());
    assert!(s.name_device(), "a name is made");
    let name = s.device.clone();
    assert_eq!(name.len(), 16);
    assert!(name.chars().all(|c| c.is_ascii_hexdigit()));
    assert!(!s.name_device(), "and kept");
    let back = Settings::from_json(&s.to_json());
    assert_eq!(back.device, name);
    let mut other = Settings::default();
    other.name_device();
    assert_ne!(other.device, name);
    // A hand-edited name that would leave the lineage folder is replaced.
    let mut bad = Settings::from_json(&json!({"device": "../x"}));
    assert!(bad.name_device());
    assert_ne!(bad.device, "../x");
}

/// His majesty found the hover help texts on notes and buttons far too much: they show only in
/// debug mode (INTENTIONS 177). Off, the tooltip delay is so long that no tooltip ever opens.
#[test]
fn hover_help_shows_only_in_debug_mode() {
    let mut s = Settings::default();
    assert!(!s.debug);
    assert!(s.tooltip_delay() > 1.0e6, "no tooltips outside debug mode");
    s.debug = true;
    assert_eq!(s.tooltip_delay(), 0.5, "egui's usual delay in debug mode");
}

#[test]
fn aliases_for_other_onecoats_are_kept_locally_and_blank_ones_dropped() {
    let mut s = Settings::default();
    s.aliases.insert("3fa94c0e1b2d7a65".into(), "Tom".into());
    s.aliases.insert("0000000000000001".into(), "  ".into());
    let back = Settings::from_json(&s.to_json());
    assert_eq!(back.aliases.get("3fa94c0e1b2d7a65").map(String::as_str), Some("Tom"));
    assert_eq!(back.aliases.len(), 1, "a blank alias is no alias");
    assert!(Settings::from_json(&serde_json::json!({})).aliases.is_empty());
}
