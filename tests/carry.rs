//! After an edit, which items kept their finished ink (layering::carried): an item that did not
//! change keeps its picture even when items before it were deleted or added, so deleting one
//! pencil stroke draws no other stroke again.
use onecoat_viewer::layering::carried;

#[test]
fn deleting_an_item_keeps_every_other_items_picture() {
    let old = ["a", "b", "c", "d"];
    let new = ["a", "c", "d"];
    assert_eq!(carried(&old, &new), vec![Some(0), Some(2), Some(3)]);
}

#[test]
fn adding_an_item_keeps_the_others() {
    assert_eq!(carried(&["a", "b"], &["a", "x", "b"]), vec![Some(0), None, Some(1)]);
    assert_eq!(carried(&["a", "b"], &["a", "b", "x"]), vec![Some(0), Some(1), None]);
    assert_eq!(carried(&["a", "b"], &["x", "a", "b"]), vec![None, Some(0), Some(1)]);
}

#[test]
fn a_changed_item_is_drawn_again_and_only_it() {
    assert_eq!(carried(&["a", "b", "c"], &["a", "B", "c"]), vec![Some(0), None, Some(2)]);
}

#[test]
fn deleting_several_apart_keeps_the_rest() {
    // The eraser takes strokes from here and there in one go.
    let old = ["a", "b", "c", "d", "e", "f"];
    let new = ["a", "c", "e", "f"];
    assert_eq!(carried(&old, &new), vec![Some(0), Some(2), Some(4), Some(5)]);
}

#[test]
fn moved_items_are_new_and_twins_pair_in_order() {
    // Lasso-moved strokes have new points: drawn again. Two equal items pair up in order.
    assert_eq!(carried(&["a", "b", "a"], &["b", "a", "a"]), vec![Some(1), Some(0), Some(2)]);
    assert_eq!(carried::<&str>(&[], &["a"]), vec![None]);
    assert_eq!(carried(&["a"], &[]), Vec::<Option<usize>>::new());
}
