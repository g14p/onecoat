//! Keys inside the colour menu (INTENTIONS 95): C5 = width 5, CR3 = red and width 3, …
use onecoat_viewer::colorkeys::{closes, hint, press, Step};
use onecoat_viewer::draw::{Brush, Kind};

fn typed(kind: Kind, keys: &str) -> (Brush, bool) {
    let mut b = kind.default_brush();
    let (mut color, mut width) = (false, false);
    let mut closed = false;
    for ch in keys.chars() {
        match press(kind, ch) {
            Some(Step::Color(c)) => {
                b.rgba = [c[0], c[1], c[2], 255];
                color = true;
            }
            Some(Step::Width(w)) => {
                b.width = w;
                width = true;
            }
            None => {}
        }
        closed |= closes(kind, color, width);
    }
    (b, closed)
}

#[test]
fn a_digit_sets_the_width_and_closes_the_menu() {
    let (b, closed) = typed(Kind::Pen, "5");
    assert_eq!(b.width, 5.0);
    assert_eq!(b.rgba, [0, 0, 0, 255]);
    assert!(closed);
}

#[test]
fn a_letter_then_a_digit_sets_colour_and_width() {
    for (keys, rgb, w) in [
        ("r3", [0xe7, 0x12, 0x24], 3.0),
        ("g3", [0x16, 0xc6, 0x0c], 3.0),
        ("y3", [0xff, 0xb9, 0x00], 3.0),
        ("o4", [0xf7, 0x63, 0x0c], 4.0),
        ("b9", [0, 0, 0], 9.0),
        ("w1", [0xff, 0xff, 0xff], 1.0),
    ] {
        let (b, closed) = typed(Kind::Pen, keys);
        assert_eq!([b.rgba[0], b.rgba[1], b.rgba[2]], rgb, "{keys}");
        assert_eq!(b.width, w, "{keys}");
        assert!(closed, "{keys}");
    }
}

#[test]
fn a_letter_alone_keeps_the_menu_open_and_other_keys_do_nothing() {
    let (b, closed) = typed(Kind::Pen, "r");
    assert_eq!([b.rgba[0], b.rgba[1], b.rgba[2]], [0xe7, 0x12, 0x24]);
    assert!(!closed);
    assert_eq!(press(Kind::Pen, 'x'), None);
    assert_eq!(press(Kind::Pen, '0'), None);
    // Upper case is the same key.
    assert_eq!(press(Kind::Pen, 'R'), press(Kind::Pen, 'r'));
}

#[test]
fn the_highlighter_takes_its_own_colours_and_the_pencil_keeps_its_greys() {
    assert_eq!(press(Kind::Highlighter, 'y'), Some(Step::Color([0xff, 0xff, 0x00])));
    assert_eq!(press(Kind::Highlighter, 'g'), Some(Step::Color([0x66, 0xff, 0x00])));
    assert!(press(Kind::Highlighter, 'r').is_some(), "the highlighter has a red");
    assert_eq!(press(Kind::Pencil, 'r'), None);
    assert_eq!(press(Kind::Pencil, '2'), Some(Step::Width(2.0)));
}

#[test]
fn the_palette_shows_the_letter_of_a_colour() {
    assert_eq!(hint(Kind::Pen, [0xe7, 0x12, 0x24]), Some('R'));
    assert_eq!(hint(Kind::Pen, [0, 0, 0]), Some('B'));
    assert_eq!(hint(Kind::Pen, [0x00, 0x63, 0xb1]), None, "blue has no letter (B is black)");
}

#[test]
fn the_highlighter_takes_size_then_colour_in_tens() {
    // The owner: "c1r does the highlighter in pensize 10 in a low opacity red. and c2g in
    // pensize 20 low opacity green". Low opacity: every highlighter stroke is 35 % strong.
    let (b, closed) = typed(Kind::Highlighter, "1r");
    assert_eq!(b.width, 10.0);
    assert_eq!(Some(Step::Color([b.rgba[0], b.rgba[1], b.rgba[2]])), press(Kind::Highlighter, 'r'));
    assert!(closed);
    let (b, closed) = typed(Kind::Highlighter, "2g");
    assert_eq!(b.width, 20.0);
    assert_eq!([b.rgba[0], b.rgba[1], b.rgba[2]], [0x66, 0xff, 0x00]);
    assert!(closed);
    // A digit alone waits for the colour; the other order works too.
    assert!(!typed(Kind::Highlighter, "3").1);
    let (b, closed) = typed(Kind::Highlighter, "y4");
    assert_eq!((b.width, closed), (40.0, true));
    const { assert!(onecoat_viewer::draw::HIGHLIGHTER_ALPHA < 0.5, "low opacity") };
}
