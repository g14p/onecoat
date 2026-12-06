//! Taking a stroke from the pointer (INTENTIONS 54). Every pointer sample is kept (all the moves
//! of a frame, not one per frame), and where two samples are farther apart than a gap (a fast
//! stroke), the stroke is curved through them with a centripetal Catmull–Rom spline, so a fast
//! circle stays round instead of turning into a polygon. The curve between two samples is
//! known once the sample after them arrives; the last stretch is curved when the stroke ends.

/// The samples of the stroke being drawn.
#[derive(Debug, Default, Clone)]
pub struct Capture {
    samples: Vec<[f64; 3]>,
}

impl Capture {
    /// A stroke starts at [p] (its first point, already in the stroke's points).
    pub fn start(&mut self, p: [f64; 3]) {
        self.samples = vec![p];
    }

    /// A new sample [p]: [points] gets the curve between the two samples before it (where they
    /// are more than [gap] apart), then [p].
    pub fn add(&mut self, points: &mut Vec<[f64; 3]>, p: [f64; 3], gap: f64) {
        self.samples.push(p);
        let n = self.samples.len();
        if n >= 3 {
            let s = &self.samples;
            let p0 = if n >= 4 { s[n - 4] } else { beyond(s[n - 3], s[n - 2], p) };
            insert_before_last(points, curve(p0, s[n - 3], s[n - 2], p, gap));
        }
        points.push(p);
    }

    /// The stroke ends: the last stretch is curved too.
    pub fn finish(&mut self, points: &mut Vec<[f64; 3]>, gap: f64) {
        let s = &self.samples;
        let n = s.len();
        if n >= 2 {
            let (p0, p3) = if n >= 3 {
                (s[n - 3], beyond(s[n - 1], s[n - 2], s[n - 3]))
            } else {
                (beyond(s[0], s[1], s[1]), beyond(s[1], s[0], s[0]))
            };
            insert_before_last(points, curve(p0, s[n - 2], s[n - 1], p3, gap));
        }
        self.samples.clear();
    }
}

/// The point one sample past [a], going on from [b] and [c] (the next two samples inward) on
/// the parabola through them: what the curve aims for at a stroke's end, so the first and last
/// stretch bend as the samples near them do.
fn beyond(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    [3.0 * a[0] - 3.0 * b[0] + c[0], 3.0 * a[1] - 3.0 * b[1] + c[1], a[2]]
}

fn insert_before_last(points: &mut Vec<[f64; 3]>, mid: Vec<[f64; 3]>) {
    if mid.is_empty() || points.is_empty() {
        return;
    }
    let last = points.pop().unwrap();
    points.extend(mid);
    points.push(last);
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The points strictly between [p1] and [p2] on the centripetal Catmull–Rom curve through
/// [p0]..[p3], at most [gap] apart; none when p1 and p2 are that close already. Pressure goes
/// evenly from p1's to p2's.
pub fn curve(p0: [f64; 3], p1: [f64; 3], p2: [f64; 3], p3: [f64; 3], gap: f64) -> Vec<[f64; 3]> {
    let d = dist(p1, p2);
    if gap.is_nan() || gap <= 0.0 || d <= gap {
        return Vec::new();
    }
    // Knot spacing: the square root of each stretch's length (centripetal: no loops or cusps).
    let knot = |a: [f64; 3], b: [f64; 3]| dist(a, b).sqrt().max(1e-6);
    let (t0, t1) = (0.0, knot(p0, p1));
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let lerp = |a: [f64; 2], b: [f64; 2], ta: f64, tb: f64, t: f64| -> [f64; 2] {
        let (wa, wb) = ((tb - t) / (tb - ta), (t - ta) / (tb - ta));
        [wa * a[0] + wb * b[0], wa * a[1] + wb * b[1]]
    };
    let (q0, q1, q2, q3) = ([p0[0], p0[1]], [p1[0], p1[1]], [p2[0], p2[1]], [p3[0], p3[1]]);
    // Enough steps that no two points are more than [gap] apart, the curve being a little
    // longer than the chord.
    let steps = (d * 1.3 / gap).ceil() as usize;
    let mut out = Vec::with_capacity(steps);
    for k in 1..steps {
        let u = k as f64 / steps as f64;
        let t = t1 + (t2 - t1) * u;
        let a1 = lerp(q0, q1, t0, t1, t);
        let a2 = lerp(q1, q2, t1, t2, t);
        let a3 = lerp(q2, q3, t2, t3, t);
        let b1 = lerp(a1, a2, t0, t2, t);
        let b2 = lerp(a2, a3, t1, t3, t);
        let c = lerp(b1, b2, t1, t2, t);
        if c[0].is_finite() && c[1].is_finite() {
            out.push([c[0], c[1], p1[2] + (p2[2] - p1[2]) * u]);
        }
    }
    out
}
