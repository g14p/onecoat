//! The modes the keyboard is in (INTENTIONS 110): what decides them, and which keys reach which.
use onecoat_viewer::modes::{mode, reaches, Facts, Mode, Scope, Typing};
use onecoat_viewer::panes::Pane;

fn on(pane: Pane) -> Facts {
    Facts { pane, ..Facts::default() }
}

#[test]
fn navigation_is_where_the_keys_are_when_nothing_is_typed() {
    assert_eq!(mode(&on(Pane::Content)), Mode::Navigation(Pane::Content), "the page: paging mode");
    assert_eq!(mode(&on(Pane::Notes)), Mode::Navigation(Pane::Notes));
    assert_eq!(mode(&on(Pane::Folders)), Mode::Navigation(Pane::Folders));
}

#[test]
fn typing_comes_before_navigation_and_an_overlay_before_both() {
    let flow = Facts { flow: true, ..on(Pane::Content) };
    assert_eq!(mode(&flow), Mode::Typing(Typing::Text));
    assert_eq!(mode(&Facts { flow_vim_normal: true, ..flow }), Mode::Typing(Typing::VimNormal));
    assert_eq!(mode(&Facts { text_box: true, ..on(Pane::Content) }), Mode::Typing(Typing::Box));
    let field = Facts { field: true, flow: true, ..on(Pane::Notes) };
    assert_eq!(mode(&field), Mode::Typing(Typing::Field), "a field (a rename, a search) has the keys over the text");
    assert_eq!(mode(&Facts { overlay: true, ..field }), Mode::Overlay);
}

#[test]
fn each_scope_reaches_its_modes() {
    use Scope::{Everywhere, Lists, Page, Panes};
    let typing = Scope::Typing;
    let page = Mode::Navigation(Pane::Content);
    let notes = Mode::Navigation(Pane::Notes);
    let text = Mode::Typing(Typing::Text);
    let normal = Mode::Typing(Typing::VimNormal);
    // Paging mode's keys (j, k, G, v, p …) only on the page, not in a list.
    assert!(reaches(Page, page) && !reaches(Page, notes) && !reaches(Page, text));
    assert!(reaches(Lists, notes) && reaches(Lists, Mode::Navigation(Pane::Folders)) && !reaches(Lists, page));
    // Ctrl+W h / l from any pane, and from vim's normal mode in the text.
    assert!(reaches(Panes, page) && reaches(Panes, notes) && reaches(Panes, normal) && !reaches(Panes, text));
    assert!(reaches(typing, text) && reaches(typing, normal) && !reaches(typing, page));
    assert!(reaches(Everywhere, page) && reaches(Everywhere, notes) && reaches(Everywhere, text));
    for s in [Everywhere, Panes, Page, Lists, typing] {
        assert!(!reaches(s, Mode::Overlay), "{s:?}: an overlay keeps the keys");
    }
}
