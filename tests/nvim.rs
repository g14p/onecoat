//! The embedded Neovim of the developer's Markdown + vim editing: it starts, shows the note's
//! Markdown, takes keys, and its colour macros (Ctrl+C then a digit, Ctrl+H then a digit) put
//! OneNote's colours in as HTML tags. These run a real Neovim (`ONECOAT_NVIM` or `nvim`); without
//! one they say so and pass.

use eframe::egui::{Key, Modifiers as M};
use onecoat_viewer::markdown::{from_markdown, ONENOTE_HIGHLIGHT_COLORS, ONENOTE_TEXT_COLORS, hex};
use onecoat_viewer::nvim::{key_notation, program, text_notation, Nvim};
use std::time::Duration;

fn nvim() -> Option<Nvim> {
    if std::process::Command::new(program()).arg("--version").output().is_err() {
        eprintln!("no Neovim ({}): skipped", program());
        return None;
    }
    Some(Nvim::start(60, 12, None).expect("Neovim starts"))
}

/// Send [keys] and let Neovim work them off.
fn keys(n: &mut Nvim, keys: &str) {
    n.input(keys).unwrap();
    // A request after the keys returns once they were taken.
    n.cursor().unwrap();
    n.pump(Duration::from_millis(20));
}

#[test]
fn keys_are_written_as_neovim_reads_them() {
    assert_eq!(key_notation(Key::Escape, M::NONE).as_deref(), Some("<Esc>"));
    assert_eq!(key_notation(Key::Enter, M::NONE).as_deref(), Some("<CR>"));
    assert_eq!(key_notation(Key::ArrowLeft, M::SHIFT).as_deref(), Some("<S-Left>"));
    assert_eq!(key_notation(Key::C, M::CTRL).as_deref(), Some("<C-c>"));
    assert_eq!(key_notation(Key::Num1, M::CTRL).as_deref(), Some("<C-1>"));
    assert_eq!(key_notation(Key::H, M::CTRL).as_deref(), Some("<C-h>"));
    assert_eq!(key_notation(Key::X, M::ALT).as_deref(), Some("<A-x>"));
    assert_eq!(key_notation(Key::F5, M::NONE).as_deref(), Some("<F5>"));
    assert_eq!(key_notation(Key::A, M::NONE), None, "typed text comes as text");
    assert_eq!(key_notation(Key::Q, M::CTRL | M::ALT), None, "AltGr types");
    assert_eq!(text_notation("a<b"), "a<lt>b");
}

#[test]
fn neovim_shows_the_markdown_and_takes_keys() {
    let Some(mut n) = nvim() else { return };
    n.set_text("# Title\nsome text", 1).unwrap();
    n.pump(Duration::from_millis(200));
    assert!(n.grid.text().contains("# Title"), "{}", n.grid.text());
    assert_eq!(n.buffer_if_changed().unwrap(), None, "loading is no change");
    keys(&mut n, "Ahere<Esc>");
    assert_eq!(n.buffer_if_changed().unwrap().as_deref(), Some("# Title\nsome texthere"));
    assert_eq!(n.cursor().unwrap().0, 1);
    keys(&mut n, "u");
    assert_eq!(n.buffer().unwrap(), "# Title\nsome text", "vim's undo");
    keys(&mut n, "u");
    assert_eq!(n.buffer().unwrap(), "# Title\nsome text", "undo stops at the note as loaded");
    keys(&mut n, ":w<CR>");
    assert!(n.events.contains(&"write".to_string()), ":w just says OneCoat saves by itself");
}

#[test]
fn ctrl_c_and_a_digit_colours_the_word_or_the_selection() {
    let Some(mut n) = nvim() else { return };
    n.set_text("- one two\nthree", 0).unwrap();
    // The word under the cursor ("two"), in OneNote's first colour.
    keys(&mut n, "0w w<C-c>1");
    let c1 = hex(ONENOTE_TEXT_COLORS[0]);
    assert_eq!(n.buffer().unwrap(), format!("- one <span style=\"color:{c1}\">two</span>\nthree"));
    // Two whole lines: each line's text on its own, the list marker left alone; holding Ctrl
    // for the digit works too.
    n.set_text("- one\nthree", 0).unwrap();
    keys(&mut n, "Vj<C-c><C-2>");
    let c2 = hex(ONENOTE_TEXT_COLORS[1]);
    assert_eq!(n.buffer().unwrap(), format!("- <span style=\"color:{c2}\">one</span>\n<span style=\"color:{c2}\">three</span>"));
    // So each line reads as a coloured paragraph.
    let f = from_markdown(&n.buffer().unwrap(), &Default::default()).flow;
    assert!(f.paragraphs.iter().all(|p| p.runs.iter().all(|r| r.style.color == Some(ONENOTE_TEXT_COLORS[1]))));
}

#[test]
fn ctrl_h_and_a_digit_highlights_and_in_insert_mode_opens_the_tag() {
    let Some(mut n) = nvim() else { return };
    n.set_text("abc def", 0).unwrap();
    keys(&mut n, "0lvl<C-h>3");
    let h3 = hex(ONENOTE_HIGHLIGHT_COLORS[2]);
    assert_eq!(n.buffer().unwrap(), format!("a<mark style=\"background:{h3}\">bc</mark> def"));
    n.set_text("x", 0).unwrap();
    keys(&mut n, "A<C-h>0y<Esc>");
    let h10 = hex(ONENOTE_HIGHLIGHT_COLORS[9]);
    assert_eq!(n.buffer().unwrap(), format!("x<mark style=\"background:{h10}\">y</mark>"), "typing goes between the tags");
}

#[test]
fn quitting_neovim_is_noticed() {
    let Some(mut n) = nvim() else { return };
    n.set_text("x", 0).unwrap();
    n.input(":q<CR>").unwrap();
    for _ in 0..50 {
        n.pump(Duration::from_millis(20));
        if n.gone {
            break;
        }
    }
    assert!(n.gone);
}

#[test]
fn a_prompt_in_neovim_never_holds_onecoat_up() {
    let Some(mut n) = nvim() else { return };
    n.set_text("x", 0).unwrap();
    // A message longer than the screen: Neovim waits for Enter and answers nothing else.
    n.input(":echo repeat('long message ', 40)<CR>").unwrap();
    n.pump(Duration::from_millis(200));
    let t = std::time::Instant::now();
    assert!(n.blocked());
    assert_eq!(n.buffer_if_changed().unwrap(), None);
    assert!(t.elapsed() < Duration::from_millis(500), "asked nothing that would wait");
    n.input("<CR>").unwrap();
    n.pump(Duration::from_millis(100));
    assert!(!n.blocked());
}
