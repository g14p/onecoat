//! The rendered PDF pages kept ready, for every note (pagepool.rs): seen pages stay while there is
//! room, the least recently seen go first, pages on screen never go, and preloaded pages only take
//! room that is free.

use onecoat_viewer::pagepool::Pool;

const MB: usize = 1 << 20;

#[test]
fn a_page_put_is_found_again_with_its_width() {
    let mut p: Pool<&str> = Pool::new(100 * MB);
    p.put(7, 0, 800, 10 * MB, "a");
    assert_eq!(p.get(7, 0), Some((800, &"a")));
    assert_eq!(p.get(7, 1), None);
    assert_eq!(p.get(8, 0), None, "another note's page 0 is another page");
    assert_eq!(p.used(), 10 * MB);
}

#[test]
fn a_new_render_of_the_same_page_replaces_the_old() {
    let mut p: Pool<&str> = Pool::new(100 * MB);
    p.put(7, 0, 800, 10 * MB, "small");
    p.put(7, 0, 1600, 40 * MB, "big");
    assert_eq!(p.get(7, 0), Some((1600, &"big")));
    assert_eq!(p.used(), 40 * MB, "the old render's memory is given back");
    assert_eq!(p.len(), 1);
}

#[test]
fn over_budget_the_least_recently_seen_go_first() {
    let mut p: Pool<u32> = Pool::new(30 * MB);
    p.put(1, 0, 100, 10 * MB, 1);
    p.frame();
    p.put(2, 0, 100, 10 * MB, 2);
    p.frame();
    p.put(3, 0, 100, 10 * MB, 3);
    p.frame();
    assert!(p.get(1, 0).is_some(), "seeing note 1 again makes it the newest");
    p.frame();
    p.frame();
    p.put(4, 0, 100, 10 * MB, 4);
    assert!(p.used() <= 30 * MB);
    assert!(p.get(2, 0).is_none(), "note 2 was seen longest ago");
    assert!(p.get(1, 0).is_some() && p.get(3, 0).is_some() && p.get(4, 0).is_some());
}

#[test]
fn pages_on_screen_are_never_dropped_even_over_budget() {
    let mut p: Pool<u32> = Pool::new(15 * MB);
    p.put(1, 0, 100, 10 * MB, 1);
    p.put(1, 1, 100, 10 * MB, 2); // both drawn this frame
    assert_eq!(p.len(), 2, "a zoomed-in note may need more than the budget for a moment");
    p.frame();
    p.frame();
    p.get(1, 1);
    p.put(1, 2, 100, 10 * MB, 3);
    assert!(p.get(1, 0).is_none(), "the page scrolled away goes");
    assert_eq!(p.len(), 2);
}

#[test]
fn a_preload_takes_only_free_room() {
    let mut p: Pool<u32> = Pool::new(25 * MB);
    p.put(1, 0, 100, 10 * MB, 1);
    p.frame();
    p.frame();
    assert!(p.offer(2, 0, 100, 10 * MB, 2), "there is room");
    assert!(!p.offer(3, 0, 100, 10 * MB, 3), "no room: nothing seen is pushed out for a guess");
    assert!(p.get(1, 0).is_some() && p.get(2, 0).is_some() && p.get(3, 0).is_none());
}

#[test]
fn a_preload_never_replaces_a_page_already_kept() {
    let mut p: Pool<&str> = Pool::new(100 * MB);
    p.put(1, 0, 1600, 10 * MB, "seen");
    assert!(!p.offer(1, 0, 800, 3 * MB, "guess"));
    assert_eq!(p.get(1, 0), Some((1600, &"seen")));
}

#[test]
fn the_pages_held_are_shared_so_the_render_threads_skip_them() {
    let mut p: Pool<u32> = Pool::new(15 * MB);
    let held = p.held();
    p.put(1, 0, 100, 10 * MB, 1);
    assert!(held.lock().unwrap().contains(&(1, 0, 100)));
    p.frame();
    p.frame();
    p.put(1, 0, 200, 12 * MB, 2);
    let h = held.lock().unwrap();
    assert!(!h.contains(&(1, 0, 100)) && h.contains(&(1, 0, 200)), "{h:?}");
}

#[test]
fn a_smaller_budget_drops_pages_at_once() {
    let mut p: Pool<u32> = Pool::new(100 * MB);
    for i in 0..5 {
        p.put(i, 0, 100, 10 * MB, 0);
        p.frame();
    }
    p.frame();
    p.set_budget(20 * MB);
    assert_eq!(p.used(), 20 * MB);
    assert!(p.get(4, 0).is_some() && p.get(3, 0).is_some(), "the newest stay");
}
