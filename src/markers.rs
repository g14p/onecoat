//! Page markers at the top of a note, like stick-on markers from a copy shop (INTENTIONS 128):
//! which show and in what order, and how one bends under the pointer. Drawn in app.rs.

/// A marker's width, the gap between two, and the room one takes.
pub const W: f32 = 38.0;
pub const GAP: f32 = 8.0;
pub const SLOT: f32 = W + GAP;
/// How far a marker sticks out above the page, and how much of it lies on the page.
pub const FREE: f32 = 52.0;
pub const FOOT: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Makes a new marker.
    Plus,
    /// The [n] own markers that did not fit; a click lists them.
    More(usize),
    /// The owner's own marker, by its place among them.
    Own(usize),
    /// "Most Recent Edit": a pen.
    Edit,
    /// "Most Recent View": an eye, on the far right.
    View,
}

/// The markers from left to right for [own] own markers in [width] of room: the plus, the
/// "+N" when some do not fit, the own markers, the pen, the eye. Also which own markers went
/// into the list.
pub fn row(own: usize, edit: bool, view: bool, width: f32) -> (Vec<Kind>, Vec<usize>) {
    let slots = ((width + GAP) / SLOT).floor().max(0.0) as usize;
    let fixed = 1 + edit as usize + view as usize;
    let shown = if fixed + own <= slots { own } else { slots.saturating_sub(fixed + 1).min(own) };
    let mut r = vec![Kind::Plus];
    if shown < own {
        r.push(Kind::More(own - shown));
    }
    r.extend((0..shown).map(Kind::Own));
    if edit {
        r.push(Kind::Edit);
    }
    if view {
        r.push(Kind::View);
    }
    (r, (shown..own).collect())
}

/// How far a marker's side has moved sideways [s] above the page edge, for [free] length and
/// [amount] of hover (0 to 1): the owner's curve x(y) = 0.04 y² − 0.001 y³ on y = 0…10, upright
/// at the page and with the tangent (1, 2) at the top.
pub fn bend(s: f32, free: f32, amount: f32) -> f32 {
    let y = 10.0 * s.clamp(0.0, free) / free;
    amount * free * (0.04 * y * y - 0.001 * y * y * y) / 10.0
}

/// Seconds a marker takes to bend under the pointer.
pub const BEND_IN_S: f32 = 0.18;
/// Seconds it takes to snap back when the pointer leaves: four times faster (owner: "the snap back
/// of a page marker should be much faster … at least 4times shorter").
pub const BEND_OUT_S: f32 = BEND_IN_S / 4.0;

/// One frame of the bend's progress [p] (0 straight, 1 bent, linear in time; drawn eased):
/// towards 1 over [BEND_IN_S] while [hovered], back to 0 over [BEND_OUT_S] otherwise, from
/// wherever it is.
pub fn bend_step(p: f32, hovered: bool, dt: f32) -> f32 {
    if hovered {
        (p + dt / BEND_IN_S).min(1.0)
    } else {
        (p - dt / BEND_OUT_S).max(0.0)
    }
}

/// The room for the top row, from the middle of the page ([page] = its left and right x, cut by
/// the pane's left edge [area_left]) to the row's right end [right]: the markers never reach
/// further left, so they leave the note's title and date free (owner).
pub fn room(page: [f32; 2], area_left: f32, right: f32) -> f32 {
    (right - ((page[0] + page[1]) / 2.0).max(area_left)).max(0.0)
}

/// How far a press may slide and still be a tap on a marker or the fold arrow (screen px).
pub const TAP_SLIDE: f32 = 12.0;

/// Whether a press on a marker or the fold arrow was a tap: egui's click ([clicked]), or let go
/// ([released]) on it ([inside]) after sliding no more than [TAP_SLIDE] ([slide]), as touchpad
/// taps and quick clicks in the hand tool do (owner).
pub fn tapped(clicked: bool, released: bool, inside: bool, slide: f32) -> bool {
    clicked || (released && inside && slide <= TAP_SLIDE)
}

/// Room above the first page for the note's title and date, at zoom 1.
pub const HEADER: f32 = 96.0;

/// Where the first page's white paper starts on screen, in a pane whose top is [area_top],
/// scrolled down by [offset_y] at [zoom]. The pages are drawn from here, and the markers stand here.
pub fn first_paper_top(area_top: f32, offset_y: f32, zoom: f32) -> f32 {
    area_top - offset_y + HEADER * zoom
}

/// Where the markers stand: exactly on the first page's top edge [paper_top], scrolling with it;
/// none once their foot has gone out of the pane above ([area_top]).
pub fn stand(paper_top: f32, area_top: f32) -> Option<f32> {
    (paper_top + FOOT > area_top).then_some(paper_top)
}

/// A marker standing on the page edge [page_top]: its free part and its foot, as [top, bottom].
/// They meet on the page edge.
pub fn parts(page_top: f32) -> ([f32; 2], [f32; 2]) {
    ([page_top - FREE, page_top], [page_top, page_top + FOOT])
}

/// The reduced markers in the gaps between pages (owner's sketch): for each gap between two
/// papers ([top, bottom] on screen, in order) the markers of [kinds] but the plus and the "+N",
/// as [x0, y0, x1, y1], filling the gap from the paper above to the paper below (both papers seem
/// to lie over it), as wide as on the first page and
/// in the same columns: the last (the eye) ends at [right], where the top row ends.
pub fn between(papers: &[[f32; 2]], right: f32, kinds: &[Kind]) -> Vec<Vec<(Kind, [f32; 4])>> {
    let small: Vec<Kind> = kinds.iter().copied().filter(|k| matches!(k, Kind::Plus | Kind::Own(_) | Kind::Edit | Kind::View)).collect();
    papers.windows(2).map(|w| {
        let (above, below) = (w[0][1], w[1][0]);
        let (wd, step) = (W, SLOT);
        let n = small.len();
        small.iter().enumerate().map(|(i, &k)| {
            let x1 = right - (n - 1 - i) as f32 * step;
            (k, [x1 - wd, above, x1, below])
        }).collect()
    }).collect()
}
