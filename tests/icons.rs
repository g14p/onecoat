//! The toolbar's icons: the xnotes app's line icons (Feather/Lucide, 24 × 24, round 2 px lines),
//! drawn as alpha masks for egui. Every icon parses, draws ink, and keeps inside its square.

use onecoat_viewer::icons::{mask, Icon};

#[test]
fn every_icon_draws_inside_its_square() {
    for icon in Icon::ALL {
        let px = 40;
        let m = mask(icon, px);
        assert_eq!(m.len(), (px * px) as usize, "{icon:?}");
        let ink = m.iter().filter(|&&a| a > 128).count();
        assert!(ink > 30, "{icon:?} draws next to nothing ({ink} px)");
        // The 24-unit box has a 1-unit margin in these designs: the outermost pixel ring stays clear.
        let edge = (0..px).flat_map(|i| [(i, 0), (i, px - 1), (0, i), (px - 1, i)]).filter(|&(x, y)| m[(y * px + x) as usize] > 128).count();
        assert_eq!(edge, 0, "{icon:?} touches the edge");
    }
}

#[test]
fn an_icon_scales_with_the_screen() {
    let small = mask(Icon::Undo, 20).iter().filter(|&&a| a > 128).count();
    let big = mask(Icon::Undo, 40).iter().filter(|&&a| a > 128).count();
    assert!(big > small * 3 && big < small * 5, "four times the area: {small} → {big}");
}

#[test]
fn icons_are_told_apart() {
    let all: Vec<Vec<u8>> = Icon::ALL.iter().map(|&i| mask(i, 24)).collect();
    for i in 0..all.len() {
        for j in i + 1..all.len() {
            assert_ne!(all[i], all[j], "{:?} and {:?} look the same", Icon::ALL[i], Icon::ALL[j]);
        }
    }
}
