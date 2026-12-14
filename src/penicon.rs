//! The short stroke the pencil in use has just drawn in the toolbar (INTENTIONS 114, 170). It is
//! drawn by the pencil itself (pencil.rs), so it looks like a real pencil line: graphite caught on
//! the paper's tooth, speckled and a little uneven, not a smooth grey line.

/// The stroke's picture: [width] × [height] premultiplied pixels whose top left lies at
/// ([x0], [y0]) on the icon's 24 × 24 grid, [scale] pixels a grid unit.
pub struct IconStroke {
    pub x0: f32,
    pub y0: f32,
    pub scale: f32,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<[u8; 4]>,
}

/// The squiggle under the pencil's tip, on the icon's grid: a cubic curve.
const CURVE: [[f32; 2]; 4] = [[3.6, 21.2], [5.6, 19.6], [8.2, 23.0], [12.0, 21.8]];
/// Content px a grid unit: the line [WIDTH] wide comes out about 1.4 units (3 points) wide, and the paper's
/// grain is coarse enough to show at the icon's size (finer, it averages to a smooth grey).
const CONTENT: f32 = 2.5;
/// The lead's width, in content px (the pencil's own middle width).
const WIDTH: f64 = 3.5;

/// The squiggle drawn with a pencil in [rgb] at [scale] screen pixels a grid unit.
pub fn pencil_stroke(rgb: [u8; 3], scale: f32) -> Option<IconStroke> {
    let n = 24;
    let samples: Vec<[f64; 3]> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let x: f32 = (0..4).map(|k| w[k] * CURVE[k][0]).sum();
            let y: f32 = (0..4).map(|k| w[k] * CURVE[k][1]).sum();
            // Pressed a little harder in the middle, lighter where the pencil lands and lifts.
            [(x * CONTENT) as f64, (y * CONTENT) as f64, 0.5 + 0.35 * (t * std::f32::consts::PI).sin() as f64]
        })
        .collect();
    let brush = crate::draw::Brush { kind: crate::draw::Kind::Pencil, rgba: [rgb[0], rgb[1], rgb[2], 255], width: WIDTH, speed: Default::default() };
    let item = crate::draw::stroke(&brush, &samples);
    let note = crate::note::Note::from_parts(&serde_json::json!({"format": "xnote", "pages": [{"width": 1.0, "height": 1.0, "items": [item]}]}), Default::default()).ok()?;
    let crate::note::Item::Stroke(st) = note.pages.into_iter().next()?.items.into_iter().next()? else { return None };
    let cov = crate::pencil::pencil_coverage(&crate::ink::ribbon(&st), CONTENT / scale)?;
    let rgba = crate::pencil::pencil_rgba(&cov, rgb, crate::pencil::shown_opacity(st.rgba[3]));
    Some(IconStroke { x0: cov.x0 / CONTENT, y0: cov.y0 / CONTENT, scale, width: cov.width, height: cov.height, rgba })
}
