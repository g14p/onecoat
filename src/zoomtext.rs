// SPDX-License-Identifier: GPL-3.0-or-later
//! Text while zooming. egui rasterizes each glyph once per font size into its font atlas; a pinch
//! that changes the size every frame made it rasterize and upload the atlas every frame, which
//! dropped the frame rate to 20–30 fps on a page with only text. While the zoom moves, text is laid
//! out at the nearest of a few sizes and scaled to the one shown; at rest, at its own size again.

/// The font size to lay out text of [size] at: [size] itself at rest, while [zooming] the nearest
/// eighth-octave step (at most 4.4 % off, scaled the rest of the way when drawn).
pub fn layout_size(size: f32, zooming: bool) -> f32 {
    if !zooming || !(size.is_finite() && size > 0.0) {
        return size;
    }
    2f32.powf((size.log2() * 8.0).round() / 8.0)
}
