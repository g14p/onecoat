//! Text while zooming: laid out at a few sizes and scaled, so a pinch does not rasterize every
//! glyph again at a new size each frame (egui's font atlas then refills and uploads every frame).

use onecoat_viewer::zoomtext::layout_size;

#[test]
fn at_rest_text_is_laid_out_at_its_size() {
    for s in [7.3f32, 12.0, 26.0, 104.7] {
        assert_eq!(layout_size(s, false), s);
    }
}

#[test]
fn while_zooming_only_a_few_sizes_are_used() {
    let mut sizes: Vec<u32> = (0..400).map(|i| layout_size(10.0 * 1.0035f32.powi(i), true).to_bits()).collect();
    sizes.dedup();
    // 10 → 40 is two octaves: in eighth-octave steps 17 sizes at most, not 400.
    assert!(sizes.len() <= 17, "{} sizes", sizes.len());
}

#[test]
fn the_size_used_is_close_to_the_one_shown() {
    for i in 0..400 {
        let s = 5.0 * 1.01f32.powi(i);
        let q = layout_size(s, true);
        let r = s / q;
        assert!((2f32.powf(-1.0 / 16.0) - 1e-4..=2f32.powf(1.0 / 16.0) + 1e-4).contains(&r), "{s} → {q}");
    }
}

#[test]
fn odd_sizes_pass_through() {
    assert_eq!(layout_size(0.0, true), 0.0);
    assert!(layout_size(f32::NAN, true).is_nan());
}
