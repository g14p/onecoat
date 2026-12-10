//! The window's icons (INTENTIONS 89): each an SVG file in the icon folder, written there when it
//! is missing and never overwritten or deleted, so anyone can change one. `currentColor` is the
//! toolbar's line colour, magenta (#ff00ff) the colour the pen draws in.

use onecoat_viewer::icons::{default_svg, ensure_dir, render, svg_for, Icon, INK_MARK};

const GREY: [u8; 3] = [60, 60, 60];
const RED: [u8; 3] = [220, 20, 30];

fn alpha(icon: Icon, px: u32) -> Vec<u8> {
    render(&default_svg(icon), px, GREY, RED).expect("the default draws").iter().map(|p| p[3]).collect()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("onecoat-icons-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn every_icon_draws_inside_its_square() {
    for icon in Icon::ALL {
        let px = 40;
        let m = alpha(icon, px);
        assert_eq!(m.len(), (px * px) as usize, "{icon:?}");
        let ink = m.iter().filter(|&&a| a > 128).count();
        assert!(ink > 30, "{icon:?} draws next to nothing ({ink} px)");
        let edge = (0..px).flat_map(|i| [(i, 0), (i, px - 1), (0, i), (px - 1, i)]).filter(|&(x, y)| m[(y * px + x) as usize] > 128).count();
        assert_eq!(edge, 0, "{icon:?} touches the edge");
    }
}

#[test]
fn an_icon_scales_with_the_screen() {
    let small = alpha(Icon::Undo, 20).iter().filter(|&&a| a > 128).count();
    let big = alpha(Icon::Undo, 40).iter().filter(|&&a| a > 128).count();
    assert!(big > small * 3 && big < small * 5, "four times the area: {small} → {big}");
}

#[test]
fn icons_are_told_apart() {
    let all: Vec<Vec<u8>> = Icon::ALL.iter().map(|&i| alpha(i, 24)).collect();
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            assert_ne!(all[i], all[j], "{:?} and {:?} look the same", Icon::ALL[i], Icon::ALL[j]);
        }
    }
    let names: std::collections::HashSet<&str> = Icon::ALL.iter().map(|i| i.name()).collect();
    assert_eq!(names.len(), Icon::ALL.len(), "each its own file name");
}

/// The pen, the pencil and the highlighter show the colour they draw in; the line icons do not.
#[test]
fn the_drawing_tools_show_their_colour() {
    let reddish = |p: &[u8; 4]| p[3] > 200 && p[0] > 150 && p[1] < 80 && p[2] < 80;
    for icon in [Icon::Pen, Icon::Pencil, Icon::Highlighter] {
        assert!(default_svg(icon).contains(INK_MARK), "{icon:?}");
        let px = render(&default_svg(icon), 40, GREY, RED).unwrap();
        assert!(px.iter().filter(|p| reddish(p)).count() > 12, "{icon:?} shows red");
        let blue = render(&default_svg(icon), 40, GREY, [20, 40, 220]).unwrap();
        assert!(!blue.iter().any(reddish), "{icon:?}: the colour follows the pen's");
    }
    for icon in [Icon::Undo, Icon::Hand, Icon::Sort] {
        assert!(!render(&default_svg(icon), 40, GREY, RED).unwrap().iter().any(reddish), "{icon:?}");
    }
}

/// The pencil is a hexagonal prism: its paint and its lead in the drawing colour, the wood between.
#[test]
fn the_pencil_has_paint_wood_and_lead() {
    let px = render(&default_svg(Icon::Pencil), 48, GREY, RED).unwrap();
    let at = |x: u32, y: u32| px[(y * 48 + x) as usize];
    let red = |p: [u8; 4]| p[0] > 150 && p[1] < 80;
    let wood = |p: [u8; 4]| p[0] > 200 && p[1] > 160 && p[2] < 190 && p[2] > 90;
    let rows = |f: &dyn Fn([u8; 4]) -> bool| (0..48).filter(|&y| (0..48).any(|x| f(at(x, y)))).collect::<Vec<u32>>();
    let (r, w) = (rows(&red), rows(&wood));
    assert!(!r.is_empty() && !w.is_empty());
    let paint_top = r[0];
    let lead_bottom = *r.last().unwrap();
    assert!(paint_top < w[0] && lead_bottom > *w.last().unwrap(), "paint above the wood, the lead below it: red {r:?}, wood {w:?}");
}

#[test]
fn missing_icons_are_written_and_kept_after() {
    let d = tmp("write");
    let written = ensure_dir(&d).unwrap();
    assert_eq!(written.len(), Icon::ALL.len());
    for icon in Icon::ALL {
        let f = d.join(format!("{}.svg", icon.name()));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), default_svg(icon));
    }
    assert!(d.join("README.txt").exists(), "a word on how to change them");
    assert!(ensure_dir(&d).unwrap().is_empty(), "nothing written twice");
    std::fs::remove_file(d.join("pen.svg")).unwrap();
    assert_eq!(ensure_dir(&d).unwrap(), vec![d.join("pen.svg")], "only the missing one");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_icon_changed_in_the_folder_is_used_and_never_overwritten() {
    let d = tmp("own");
    ensure_dir(&d).unwrap();
    let mine = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" fill="#0000ff"/></svg>"##;
    std::fs::write(d.join("undo.svg"), mine).unwrap();
    ensure_dir(&d).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("undo.svg")).unwrap(), mine);
    let (svg, own) = svg_for(Some(&d), Icon::Undo);
    assert!(own);
    let px = render(&svg, 24, GREY, RED).unwrap();
    assert_eq!(px[12 * 24 + 12], [0, 0, 255, 255]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_broken_icon_file_falls_back_to_the_default_and_stays() {
    let d = tmp("broken");
    ensure_dir(&d).unwrap();
    std::fs::write(d.join("pen.svg"), "<svg oops").unwrap();
    let (svg, own) = svg_for(Some(&d), Icon::Pen);
    assert!(!own);
    assert_eq!(svg, default_svg(Icon::Pen));
    ensure_dir(&d).unwrap();
    assert_eq!(std::fs::read_to_string(d.join("pen.svg")).unwrap(), "<svg oops", "the owner's file is theirs");
    assert_eq!(svg_for(None, Icon::Pen).0, default_svg(Icon::Pen), "no folder: the defaults");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_pens_stay_sharp_and_fill_the_height_when_drawn_large() {
    // The toolbar shows them tall (INTENTIONS 108): drawn from the SVG at that size, not scaled up.
    for icon in [Icon::Pen, Icon::Pencil, Icon::Highlighter] {
        let px = 108; // 54 points at 2 pixels per point
        let img = render(&default_svg(icon), px, [60, 60, 60], [200, 30, 30]).unwrap();
        assert_eq!(img.len(), (px * px) as usize);
        let rows: Vec<u32> = (0..px).filter(|y| (0..px).any(|x| img[(y * px + x) as usize][3] > 128)).collect();
        let (top, bottom) = (rows[0], *rows.last().unwrap());
        assert!(bottom - top > px * 3 / 4, "{icon:?} fills {}..{} of {px}", top, bottom);
        // Sharp: mostly fully opaque or clear pixels, few half-covered ones along the edges.
        let partial = img.iter().filter(|p| p[3] > 20 && p[3] < 235).count();
        let solid = img.iter().filter(|p| p[3] >= 235).count();
        assert!(partial * 3 < solid, "{icon:?}: {partial} soft pixels to {solid} solid");
    }
}
