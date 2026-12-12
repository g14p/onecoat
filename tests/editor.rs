//! What the editor's gestures turn into: moving and deleting a selection, inserting a picture or
//! text, reading what was pasted.

use onecoat_viewer::doc::{bbox, Doc};
use onecoat_viewer::editor::{delete_ops, image_ops, move_ops, pasted_path, to_png};
use onecoat_viewer::ops::apply_all;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn basic() -> Doc {
    Doc::from_bytes(&std::fs::read(format!("{FIX}/basic.xnote")).unwrap()).unwrap()
}

#[test]
fn moving_a_selection_moves_just_those_items_and_keeps_their_order() {
    let mut d = basic();
    let before = d.items(0).to_vec();
    let ops = move_ops(&d, 0, &[0, 2], 30.0, -10.0);
    apply_all(&mut d, &ops).unwrap();
    for (i, (old, new)) in before.iter().zip(d.items(0)).enumerate() {
        let (a, b) = (bbox(old).unwrap(), bbox(new).unwrap());
        let moved = [0, 2].contains(&i);
        assert_eq!((b[0] - a[0], b[1] - a[1]), if moved { (30.0, -10.0) } else { (0.0, 0.0) }, "item {i}");
    }
}

#[test]
fn deleting_a_selection_removes_exactly_it_and_undoes() {
    let mut d = basic();
    let before = d.clone();
    let keep = d.items(0)[1].clone();
    let ops = delete_ops(&d, 0, &[0, 2, 3]);
    apply_all(&mut d, &ops).unwrap();
    assert_eq!(d.items(0).len(), 2);
    assert_eq!(d.items(0)[0], keep);
    let undo: Vec<_> = ops.iter().rev().map(|o| o.inverse()).collect();
    apply_all(&mut d, &undo).unwrap();
    assert_eq!(d.manifest, before.manifest);
}

#[test]
fn an_inserted_picture_is_a_png_with_its_item() {
    let mut d = basic();
    let jpeg = {
        let mut buf = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(30, 20, image::Rgb([0, 128, 255])).write_to(&mut buf, image::ImageFormat::Jpeg).unwrap();
        buf.into_inner()
    };
    let (png, w, h) = to_png(&jpeg).unwrap();
    assert!(png.starts_with(b"\x89PNG"), "xnotes stores PNG (or SVG)");
    assert_eq!((w, h), (30, 20));
    assert!(to_png(b"not a picture").is_err());
    let (ops, index) = image_ops(&d, 0, png, w, h, [600.0, 400.0]);
    apply_all(&mut d, &ops).unwrap();
    assert_eq!(index, d.items(0).len() - 1, "on top");
    let it = &d.items(0)[index];
    assert_eq!(bbox(it).unwrap(), [585.0, 390.0, 30.0, 20.0]);
    let asset = it["asset"].as_str().unwrap();
    assert!(d.asset(asset).unwrap().starts_with(b"\x89PNG"));
}

#[test]
fn a_pasted_file_path_or_uri_is_recognised() {
    let d = std::env::temp_dir().join(format!("ocv-paste-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("my shot.png");
    std::fs::write(&f, b"x").unwrap();
    let uri = format!("file://{}", f.display().to_string().replace(' ', "%20"));
    assert_eq!(pasted_path(&uri), Some(f.clone()), "a file manager's copy");
    assert_eq!(pasted_path(&format!("{}\n", f.display())), Some(f.clone()), "a plain path");
    assert_eq!(pasted_path("just some words"), None);
    assert_eq!(pasted_path("/no/such/file.png"), None);
}

#[test]
fn importing_a_pdf_starts_in_the_home_folder() {
    use onecoat_viewer::editor::pdf_dialog_start;
    use std::path::{Path, PathBuf};
    let home = std::env::temp_dir();
    let vault = Path::new("/no/such/vault/folder");
    assert_eq!(pdf_dialog_start(Some(home.clone()), vault), home, "the computer's home folder");
    assert_eq!(pdf_dialog_start(None, vault), PathBuf::from(vault), "no HOME: the note folder, as before");
    assert_eq!(pdf_dialog_start(Some(PathBuf::from("/no/such/home")), vault), PathBuf::from(vault), "a HOME that is not there: the note folder");
}

#[test]
fn pasting_a_picture_switches_to_the_hand_so_it_can_be_dragged_into_place() {
    // Owner: after Ctrl+V of a picture, OneCoat is in the hand mode (V) to drag it where it belongs.
    use onecoat_viewer::draw::Kind;
    use onecoat_viewer::editor::{tool_after_paste, Tool};
    for t in [Tool::Hand, Tool::Lasso, Tool::Text, Tool::Draw(Kind::Pen), Tool::Draw(Kind::Highlighter), Tool::Erase] {
        assert_eq!(tool_after_paste(t, true), Tool::Hand, "a picture pasted with {t:?}");
        assert_eq!(tool_after_paste(t, false), t, "pasted text keeps {t:?}");
    }
}

#[test]
fn shift_e_erases_only_while_held_then_the_tool_before_comes_back() {
    // Owner: "one shortcut shift + e that toggles the eraser but only while the shortcut is
    // pressed and then returns to the tool that was active before."
    use onecoat_viewer::draw::Kind;
    use onecoat_viewer::editor::{HeldTool, Tool};
    let mut h = HeldTool::default();
    assert!(!h.active());
    let pen = Tool::Draw(Kind::Pen);
    let t = h.press(pen, Tool::Erase);
    assert_eq!(t, Tool::Erase);
    assert!(h.active());
    // The key repeats while held: the tool to go back to stays the pen.
    let t = h.press(t, Tool::Erase);
    assert_eq!(h.release(t, Tool::Erase), pen);
    assert!(!h.active());
    // A tool picked while holding it stays.
    let t = h.press(Tool::Lasso, Tool::Erase);
    let _ = t;
    assert_eq!(h.release(Tool::Hand, Tool::Erase), Tool::Hand);
    // Nothing held: nothing changes.
    assert_eq!(h.release(Tool::Text, Tool::Erase), Tool::Text);
    use onecoat_viewer::settings::{Action, Settings};
    assert_eq!(Settings::default().binding(Action::EraserHold).label(), "Shift+E");
}
