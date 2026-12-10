// SPDX-License-Identifier: GPL-3.0-or-later
//! Overlapping pencil strokes composited into one image, on the processor, whichever drew the
//! strokes (processor or graphics card), so a page looks the same either way. Where two pencil
//! strokes overlap, they darken only [crate::gpupencil::BETWEEN] as much as plainly laid over each
//! other would add (the owner, Dec 5: 30 % less).
//!
//! Pencil strokes drawn directly one after another on a page form a run (anything else drawn in
//! between ends it, so the order of drawing is kept). Within a run, strokes whose images overlap,
//! directly or through others, form a cluster, drawn as one image. Every pencil image lies on whole
//! pixels of its pixel size (pencil.rs), so a cluster's strokes share one grid.

/// A pencil stroke's finished image: premultiplied RGBA, its top left corner at content point
/// ([x0], [y0]), [px] content px a pixel.
#[derive(Clone, Debug)]
pub struct PencilImage {
    pub x0: f32,
    pub y0: f32,
    pub px: f32,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<[u8; 4]>,
}

impl PencilImage {
    /// Its area in content px: [x0, y0, x1, y1].
    pub fn area(&self) -> [f32; 4] {
        [self.x0, self.y0, self.x0 + self.width as f32 * self.px, self.y0 + self.height as f32 * self.px]
    }
}

/// A page's items in drawing order, as layering sees them.
#[derive(Clone, Copy, Debug)]
pub enum Entry {
    /// A pencil stroke with its image: its item number and image area.
    Pencil(usize, [f32; 4]),
    /// A pencil stroke without an image yet: drawn plainly, neither in a cluster nor ending a run.
    Waiting,
    /// Anything else: ends the run.
    Other,
}

/// The clusters of two or more strokes (item numbers, in drawing order).
pub fn clusters(entries: &[Entry]) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut run: Vec<(usize, [f32; 4])> = Vec::new();
    let mut close = |run: &mut Vec<(usize, [f32; 4])>| {
        // Connected parts of the overlap graph, by union-find.
        let n = run.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn root(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        // Sweep along x: only pairs whose x ranges meet are compared.
        let mut by_x: Vec<usize> = (0..n).collect();
        by_x.sort_by(|&a, &b| run[a].1[0].total_cmp(&run[b].1[0]));
        for (k, &a) in by_x.iter().enumerate() {
            let ra = run[a].1;
            for &b in &by_x[k + 1..] {
                let rb = run[b].1;
                if rb[0] >= ra[2] {
                    break;
                }
                if rb[1] < ra[3] && ra[1] < rb[3] {
                    let (x, y) = (root(&mut parent, a), root(&mut parent, b));
                    parent[x.max(y)] = x.min(y);
                }
            }
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for (i, (item, _)) in run.iter().enumerate() {
            let r = root(&mut parent, i);
            groups.entry(r).or_default().push(*item);
        }
        out.extend(groups.into_values().filter(|g| g.len() > 1));
        run.clear();
    };
    for e in entries {
        match *e {
            Entry::Pencil(item, area) => run.push((item, area)),
            Entry::Waiting => {}
            Entry::Other => close(&mut run),
        }
    }
    close(&mut run);
    out
}

/// Most pixels a cluster's image may have; a larger cluster is drawn plainly.
pub const MAX_PIXELS: usize = 24_000_000;

/// The [images] (in drawing order) as one image, overlaps kept [keep] as dark as plain layering
/// adds over the darkest (see [crate::gpupencil::layered]). None when they are not on one grid,
/// or too large.
pub fn composite(images: &[&PencilImage], keep: f32) -> Option<PencilImage> {
    let first = images.first()?;
    let px = first.px;
    if images.iter().any(|i| (i.px - px).abs() > px * 1e-4) {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for i in images {
        let a = i.area();
        x0 = x0.min(a[0]);
        y0 = y0.min(a[1]);
        x1 = x1.max(a[2]);
        y1 = y1.max(a[3]);
    }
    let width = ((x1 - x0) / px).round() as usize;
    let height = ((y1 - y0) / px).round() as usize;
    if width * height > MAX_PIXELS || width == 0 || height == 0 {
        return None;
    }
    let mut over = vec![[0.0f32; 4]; width * height];
    let mut max = vec![[0u8; 4]; width * height];
    for img in images {
        let (ox, oy) = (((img.x0 - x0) / px).round() as usize, ((img.y0 - y0) / px).round() as usize);
        for j in 0..img.height {
            let row = (oy + j) * width + ox;
            for (i, s) in img.rgba[j * img.width..(j + 1) * img.width].iter().enumerate() {
                if s[3] == 0 && s[0] == 0 {
                    continue;
                }
                let (o, m) = (&mut over[row + i], &mut max[row + i]);
                let sa = s[3] as f32 / 255.0;
                for c in 0..4 {
                    o[c] = s[c] as f32 / 255.0 + o[c] * (1.0 - sa);
                    m[c] = m[c].max(s[c]);
                }
            }
        }
    }
    let rgba = over
        .iter()
        .zip(&max)
        .map(|(o, m)| std::array::from_fn(|c| {
            let m = m[c] as f32 / 255.0;
            ((m + keep * (o[c] - m)) * 255.0).round().clamp(0.0, 255.0) as u8
        }))
        .collect();
    Some(PencilImage { x0, y0, px, width, height, rgba })
}

/// After an edit, which old item each of [new] is, when it did not change: `Some(old index)` for
/// an item equal to one of [old] (each old item used once, in order), None for one that is new or
/// changed. What the window carries finished ink over by, so deleting or adding an item draws no
/// other item again (the items after it only moved up or down the list).
pub fn carried<T: PartialEq>(old: &[T], new: &[T]) -> Vec<Option<usize>> {
    let mut out = vec![None; new.len()];
    // The common case is one spot edited: the same start and end, checked cheaply first.
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..].iter().rev().zip(new[head..].iter().rev()).take_while(|(a, b)| a == b).count();
    for (i, o) in out.iter_mut().enumerate().take(head) {
        *o = Some(i);
    }
    for k in 0..tail {
        out[new.len() - 1 - k] = Some(old.len() - 1 - k);
    }
    // In between: each new item takes the first unused equal old one, looking on from the last
    // match first (strokes erased here and there keep their order).
    let (lo, hi) = (head, old.len() - tail);
    let mut used = vec![false; hi - lo];
    let mut next = lo;
    for (i, item) in new.iter().enumerate().take(new.len() - tail).skip(head) {
        let found = (next..hi).chain(lo..next).find(|&j| !used[j - lo] && old[j] == *item);
        if let Some(j) = found {
            used[j - lo] = true;
            out[i] = Some(j);
            next = j + 1;
        }
    }
    out
}
