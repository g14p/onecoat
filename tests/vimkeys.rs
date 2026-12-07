//! Vim keys while typing (INTENTIONS 64), on plain text (a text box). The caret is shown as
//! `|` before the character it is on.

use onecoat_viewer::vimkeys::{keys, Mode, Outcome, PlainText, Vim, VimText};

/// [text] with `|` where the caret is, after typing [typed] in normal mode.
fn run(text: &str, typed: &str) -> (String, Vim<String>) {
    let caret = text.chars().position(|c| c == '|').expect("a caret");
    let mut t = PlainText::new(&text.replacen('|', "", 1), caret);
    let mut v = Vim::new();
    v.normal_mode(&mut t);
    for k in keys(typed) {
        v.key(&mut t, k);
    }
    (show(&t), v)
}

fn show(t: &PlainText) -> String {
    let mut s: String = t.text.clone();
    let b = s.char_indices().nth(t.caret).map_or(s.len(), |(b, _)| b);
    s.insert(b, '|');
    s
}

fn after(text: &str, typed: &str) -> String {
    run(text, typed).0
}

#[test]
fn hjkl_move_the_caret() {
    assert_eq!(after("|abc\ndef", "l"), "a|bc\ndef");
    assert_eq!(after("|abc\ndef", "ll"), "ab|c\ndef");
    assert_eq!(after("|abc\ndef", "lllll"), "ab|c\ndef", "l stops on the last character");
    assert_eq!(after("ab|c\ndef", "h"), "a|bc\ndef");
    assert_eq!(after("a|bc\ndef", "j"), "abc\nd|ef");
    assert_eq!(after("abc\nd|ef", "k"), "a|bc\ndef");
    assert_eq!(after("|abc", "k"), "|abc", "k on the first line stays");
}

#[test]
fn counts_repeat_a_motion() {
    assert_eq!(after("|abcdef", "3l"), "abc|def");
    assert_eq!(after("|1\n2\n3\n4\n5\n6\n7", "5j"), "1\n2\n3\n4\n5\n|6\n7");
    assert_eq!(after("|1\n2\n3", "9j"), "1\n2\n|3", "a count too large goes to the last line");
}

#[test]
fn j_and_k_keep_the_column_over_short_lines() {
    assert_eq!(after("abc|def\nx\nabcdef", "j"), "abcdef\n|x\nabcdef");
    assert_eq!(after("abc|def\nx\nabcdef", "jj"), "abcdef\nx\nabc|def");
    assert_eq!(after("a|bc\nabcdefg", "$j"), "abc\nabcdef|g", "after $ the line's end");
}

#[test]
fn word_motions() {
    assert_eq!(after("|one two three", "w"), "one |two three");
    assert_eq!(after("|one two three", "2w"), "one two |three");
    assert_eq!(after("|one.two three", "w"), "one|.two three", "punctuation is a word of its own");
    assert_eq!(after("|one.two three", "W"), "one.two |three");
    assert_eq!(after("one two |three", "b"), "one |two three");
    assert_eq!(after("one t|wo three", "b"), "one |two three");
    assert_eq!(after("|one two", "e"), "on|e two");
    assert_eq!(after("on|e two", "e"), "one tw|o");
    assert_eq!(after("on|e\n\ntwo", "w"), "one\n|\ntwo", "an empty line is a stop");
    assert_eq!(after("one |two\nthree", "w"), "one two\n|three");
}

#[test]
fn line_motions() {
    assert_eq!(after("  ab|cd", "0"), "|  abcd");
    assert_eq!(after("  ab|cd", "^"), "  |abcd");
    assert_eq!(after("|  abcd", "$"), "  abc|d");
    assert_eq!(after("a\nb\n|c", "gg"), "|a\nb\nc");
    assert_eq!(after("|a\nb\nc", "G"), "a\nb\n|c");
    assert_eq!(after("|a\nb\nc", "2G"), "a\n|b\nc");
    assert_eq!(after("|a\nb\n\nc\nd", "}"), "a\nb\n|\nc\nd");
}

#[test]
fn find_on_the_line() {
    assert_eq!(after("|a,b,c", "f,"), "a|,b,c");
    assert_eq!(after("|a,b,c", "2f,"), "a,b|,c");
    assert_eq!(after("|a,b,c", "f,;"), "a,b|,c");
    assert_eq!(after("|a,b,c", "t,"), "|a,b,c", "t stops before: already there");
    assert_eq!(after("|ab,c", "t,"), "a|b,c");
    assert_eq!(after("a,b,|c", "F,"), "a,b|,c");
    assert_eq!(after("|abc", "fz"), "|abc", "not found: stays");
}

#[test]
fn dd_deletes_lines_and_5jdd_works() {
    assert_eq!(after("a\n|b\nc", "dd"), "a\n|c");
    assert_eq!(after("a\nb\n|c", "dd"), "a\n|b", "the last line: the caret goes up");
    assert_eq!(after("|a", "dd"), "|", "one empty line stays");
    assert_eq!(after("|1\n2\n3\n4\n5\n6\n7\n8", "5jdd"), "1\n2\n3\n4\n5\n|7\n8");
    assert_eq!(after("|1\n2\n3\n4", "2dd"), "|3\n4");
    assert_eq!(after("|1\n2\n3\n4", "dj"), "|3\n4");
    assert_eq!(after("1\n2\n|3\n4", "dk"), "1\n|4");
    assert_eq!(after("1\n|2\n3\n4", "dG"), "|1");
    assert_eq!(after("1\n2\n|3\n4", "dgg"), "|4");
}

#[test]
fn delete_with_motions() {
    assert_eq!(after("|one two three", "dw"), "|two three");
    assert_eq!(after("|one two three", "d2w"), "|three");
    assert_eq!(after("|one two three", "2dw"), "|three");
    assert_eq!(after("one |two\nthree", "dw"), "one| \nthree", "the line's last word: not the line break");
    assert_eq!(after("|one two", "de"), "| two");
    assert_eq!(after("one t|wo", "db"), "one |wo");
    assert_eq!(after("ab|cdef", "d$"), "a|b");
    assert_eq!(after("ab|cdef", "D"), "a|b");
    assert_eq!(after("ab|cdef", "d0"), "|cdef");
    assert_eq!(after("|a,b,c", "df,"), "|b,c");
    assert_eq!(after("|a,b,c", "dt,"), "|,b,c");
    assert_eq!(after("|abc", "x"), "|bc");
    assert_eq!(after("|abc", "2x"), "|c");
    assert_eq!(after("ab|c", "x"), "a|b", "the last character: the caret steps back");
    assert_eq!(after("ab|c", "X"), "a|c");
    assert_eq!(after("one t|wo three", "diw"), "one | three");
    assert_eq!(after("one t|wo three", "daw"), "one |three");
}

#[test]
fn change_goes_to_insert_mode() {
    let (s, v) = run("one t|wo three", "ciw");
    assert_eq!(s, "one | three");
    assert_eq!(v.mode, Mode::Insert);
    assert_eq!(after("|one two", "cw"), "| two", "cw changes to the word's end");
    assert_eq!(after("ab|cd", "C"), "ab|");
    assert_eq!(after("a\n  |bc\nd", "cc"), "a\n|\nd");
    assert_eq!(after("|abc", "s"), "|bc");
}

#[test]
fn insert_commands_and_escape() {
    let mut t = PlainText::new("abc", 1);
    let mut v: Vim<String> = Vim::new();
    v.normal_mode(&mut t);
    v.key(&mut t, keys("a")[0]);
    assert_eq!(v.mode, Mode::Insert);
    assert_eq!(show(&t), "ab|c", "a: after the character");
    assert_eq!(v.key(&mut t, keys("x")[0]), Outcome::Pass, "insert mode types as usual");
    t.insert(t.cursor(), "X");
    t.caret += 1;
    assert_eq!(v.key(&mut t, keys("<Esc>")[0]), Outcome::Done);
    assert_eq!(v.mode, Mode::Normal);
    assert_eq!(show(&t), "ab|Xc", "Escape steps back onto the character typed");
    assert_eq!(v.key(&mut t, keys("<Esc>")[0]), Outcome::Leave, "Escape in normal mode stops typing");

    assert_eq!(after("a|bc", "I"), "|abc");
    assert_eq!(after("a|bc", "A"), "abc|");
    assert_eq!(after("a|bc\nd", "o"), "abc\n|\nd");
    assert_eq!(after("abc\n|d", "O"), "abc\n|\nd");
    assert_eq!(after("a|bc", "i"), "a|bc");
}

#[test]
fn yank_and_put() {
    assert_eq!(after("|a\nb", "yyp"), "a\n|a\nb");
    assert_eq!(after("|a\nb", "yyP"), "|a\na\nb");
    assert_eq!(after("a\n|b", "yyp"), "a\nb\n|b", "put below the last line");
    assert_eq!(after("|a\nb\nc", "2yyGp"), "a\nb\nc\n|a\nb");
    assert_eq!(after("|a\nb\nc", "ddp"), "b\n|a\nc", "dd then p swaps lines");
    assert_eq!(after("|one two", "yw$p"), "one twoone| ");
    assert_eq!(after("|ab", "xp"), "b|a", "xp swaps characters");
    assert_eq!(after("|ab", "x3p"), "baa|a");
    assert_eq!(after("|ab", "yl"), "|ab", "a yank moves nothing");
}

#[test]
fn join_replace_and_indent() {
    assert_eq!(after("|a\n  b\nc", "J"), "a| b\nc");
    assert_eq!(after("|a\nb\nc", "3J"), "a b| c");
    assert_eq!(after("|abc", "rx"), "|xbc");
    assert_eq!(after("|abc", "2rx"), "x|xc");
    assert_eq!(after("|abc", "5rx"), "|abc", "not enough characters: nothing");
    assert_eq!(after("|a\nb", ">>"), "    |a\nb");
    assert_eq!(after("    |a\nb", "<<"), "|a\nb");
    assert_eq!(after("|a\nb", ">j"), "    |a\n    b");
}

#[test]
fn undo_and_redo_are_the_callers() {
    let mut t = PlainText::new("abc", 0);
    let mut v: Vim<String> = Vim::new();
    v.normal_mode(&mut t);
    assert_eq!(v.key(&mut t, keys("u")[0]), Outcome::Undo(1));
    v.key(&mut t, keys("3")[0]);
    assert_eq!(v.key(&mut t, keys("u")[0]), Outcome::Undo(3));
    assert_eq!(v.key(&mut t, keys("<C-r>")[0]), Outcome::Redo(1));
}

#[test]
fn visual_mode_selects_and_operates() {
    let mut t = PlainText::new("one two three", 0);
    let mut v: Vim<String> = Vim::new();
    v.normal_mode(&mut t);
    for k in keys("vl") {
        v.key(&mut t, k);
    }
    assert_eq!(v.mode, Mode::Visual);
    assert_eq!((t.anchor, t.caret), (Some(0), 2), "both characters selected");
    assert_eq!(after("|one two three", "ved"), "| two three");
    assert_eq!(after("|one two three", "veyP"), "on|eone two three");
    assert_eq!(after("a\n|b\nc\nd", "Vjd"), "a\n|d");
    assert_eq!(after("a\n|b\nc\nd", "VjJ"), "a\nb| c\nd");
    assert_eq!(after("|abc", "vlrx"), "|xxc");
    assert_eq!(after("|abc", "vl<Esc>"), "a|bc", "Escape leaves visual mode on its end");
    assert_eq!(after("ab|c", "vhh<Esc>"), "|abc");
    assert_eq!(after("ab|c", "vhho<Esc>"), "ab|c", "o goes to the other end");
    let (_, v) = run("|abc", "vlc");
    assert_eq!(v.mode, Mode::Insert);
}

#[test]
fn unknown_keys_and_partial_commands_do_no_harm() {
    let (s, v) = run("|abc", "d");
    assert_eq!(s, "|abc");
    assert_eq!(v.pending(), 1, "d waits for its motion");
    let (s, v) = run("|abc", "dQ");
    assert_eq!(s, "|abc");
    assert_eq!(v.pending(), 0, "a key that fits nothing drops the command");
    assert_eq!(after("|abc", "Zqm!%"), "|abc");
    assert_eq!(after("|abc", "d<Esc>x"), "|bc", "Escape drops a half command");
    assert_eq!(after("|", "xdddwp$jkJ~"), "|", "on an empty text nothing breaks");
    assert_eq!(after("|αβγ δ", "dw"), "|δ", "characters, not bytes");
    assert_eq!(after("|a", "99999999999j"), "|a");
}

/// Vim keys on the flow: a paragraph is a line, and formatting stays with the text.
mod flow {
    use onecoat_viewer::flow::{CharStyle, ListKind, Paragraph, Run, TextFlow};
    use onecoat_viewer::flowedit::FlowPos;
    use onecoat_viewer::flowtype::{FlowClip, FlowTyping};
    use onecoat_viewer::vimkeys::{keys, Mode, Vim};

    fn para(text: &str) -> Paragraph {
        Paragraph { runs: vec![Run { text: text.into(), style: CharStyle::default() }], ..Default::default() }
    }

    fn typing(paras: Vec<Paragraph>, caret: (usize, usize)) -> (FlowTyping, Vim<FlowClip>) {
        let mut t = FlowTyping::new(TextFlow { paragraphs: paras, ..Default::default() });
        t.set_caret(FlowPos::new(caret.0, caret.1));
        let mut v = Vim::new();
        v.normal_mode(&mut t);
        (t, v)
    }

    fn press(t: &mut FlowTyping, v: &mut Vim<FlowClip>, typed: &str) {
        for k in keys(typed) {
            v.key(t, k);
        }
    }

    fn texts(t: &FlowTyping) -> Vec<String> {
        t.flow.paragraphs.iter().map(Paragraph::plain_text).collect()
    }

    #[test]
    fn five_j_dd_deletes_the_sixth_paragraph() {
        let (mut t, mut v) = typing((1..=8).map(|i| para(&i.to_string())).collect(), (0, 0));
        press(&mut t, &mut v, "5jdd");
        assert_eq!(texts(&t), ["1", "2", "3", "4", "5", "7", "8"]);
        assert_eq!(t.caret, FlowPos::new(5, 0));
        assert!(t.take_changed(), "the note is told");
    }

    #[test]
    fn hjkl_move_over_paragraphs() {
        let (mut t, mut v) = typing(vec![para("abc"), para("defg")], (0, 0));
        press(&mut t, &mut v, "llj");
        assert_eq!(t.caret, FlowPos::new(1, 2));
        press(&mut t, &mut v, "$k");
        assert_eq!(t.caret, FlowPos::new(0, 2), "the end of the shorter line");
        assert!(!t.take_changed(), "moving changes nothing");
    }

    #[test]
    fn yanked_lines_keep_their_kind_and_words_their_formatting() {
        let mut item = para("buy milk");
        item.list = ListKind::Bullet;
        let bold = CharStyle { bold: true, ..Default::default() };
        let mixed = Paragraph { runs: vec![Run { text: "big".into(), style: bold.clone() }, Run { text: " deal".into(), style: CharStyle::default() }], ..Default::default() };
        let (mut t, mut v) = typing(vec![item, mixed, para("end")], (0, 0));
        press(&mut t, &mut v, "yyGp");
        assert_eq!(texts(&t), ["buy milk", "big deal", "end", "buy milk"]);
        assert_eq!(t.flow.paragraphs[3].list, ListKind::Bullet, "a list item stays one");
        press(&mut t, &mut v, "ggjywG$p");
        assert_eq!(texts(&t)[3], "buy milkbig ");
        assert!(t.flow.paragraphs[3].runs.iter().any(|r| r.text.contains("big") && r.style.bold), "the word stays bold");
    }

    #[test]
    fn dd_on_a_heading_and_cc_keeps_the_line_kind() {
        let mut h = para("Title");
        h.heading_level = 1;
        let (mut t, mut v) = typing(vec![h, para("body")], (0, 0));
        press(&mut t, &mut v, "cc");
        assert_eq!(v.mode, Mode::Insert);
        assert_eq!(texts(&t), ["", "body"]);
        assert_eq!(t.flow.paragraphs[0].heading_level, 1, "what is typed now is still the heading");
        let (mut t, mut v) = typing(vec![para("a"), para("b")], (0, 0));
        press(&mut t, &mut v, "dddd");
        assert!(t.flow.paragraphs.is_empty() || texts(&t) == [""], "everything deleted: an empty flow");
        press(&mut t, &mut v, "xpPdwJo");
    }

    #[test]
    fn indent_with_angle_brackets_and_o_opens_a_line() {
        let mut item = para("one");
        item.list = ListKind::Bullet;
        let (mut t, mut v) = typing(vec![item, para("two")], (0, 0));
        press(&mut t, &mut v, ">j");
        assert_eq!([t.flow.paragraphs[0].indent, t.flow.paragraphs[1].indent], [1, 1]);
        press(&mut t, &mut v, "<<");
        assert_eq!(t.flow.paragraphs[0].indent, 0);
        press(&mut t, &mut v, "o");
        assert_eq!(v.mode, Mode::Insert);
        assert_eq!(texts(&t), ["one", "", "two"]);
        assert_eq!(t.flow.paragraphs[1].list, ListKind::Bullet, "o in a list goes on with the list");
        assert_eq!(t.caret, FlowPos::new(1, 0));
        t.type_text("x");
        assert_eq!(texts(&t), ["one", "x", "two"]);
    }

    #[test]
    fn visual_line_selection_shows_as_the_flows_selection() {
        let (mut t, mut v) = typing(vec![para("ab"), para("cd"), para("ef")], (0, 1));
        press(&mut t, &mut v, "Vj");
        assert_eq!(t.selection(), Some((FlowPos::new(0, 0), FlowPos::new(1, 2))));
        press(&mut t, &mut v, "d");
        assert_eq!(texts(&t), ["ef"]);
        assert_eq!(t.selection(), None);
    }
}
