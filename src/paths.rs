//! Polylines shared by drawing and picking, in document coordinates.
use crate::layout::{p, P};

fn mix(a: P, b: P, t: f64) -> P {
    p(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}
fn distance(a: P, b: P) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub fn rounded(corners: &[P]) -> Vec<P> {
    let mut clean = Vec::new();
    for &pt in corners {
        if clean.last() != Some(&pt) {
            clean.push(pt)
        }
    }
    let mut out = vec![clean[0]];
    for w in clean.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let ab = distance(a, b);
        let bc = distance(b, c);
        let radius = 80_f64.min(ab * 0.49).min(bc * 0.49);
        let start = mix(b, a, radius / ab);
        let end = mix(b, c, radius / bc);
        out.push(start);
        for n in 1..=8 {
            let t = n as f64 / 8.;
            out.push(mix(mix(start, b, t), mix(b, end, t), t));
        }
    }
    out.push(*clean.last().unwrap());
    out
}

pub fn bundle_curve(a: P, b: P) -> Vec<P> {
    let mid = (a.x + b.x) * 0.5;
    let c = p(mid, a.y);
    let d = p(mid, b.y);
    (0..=32)
        .map(|i| {
            let t = f64::from(i) / 32.;
            mix(
                mix(mix(a, c, t), mix(c, d, t), t),
                mix(mix(c, d, t), mix(d, b, t), t),
                t,
            )
        })
        .collect()
}

pub fn distance_sq(path: &[P], q: P) -> f64 {
    path.windows(2)
        .map(|w| {
            let v = w[1] - w[0];
            let d = q - w[0];
            let len = v.x * v.x + v.y * v.y;
            let t = if len == 0. {
                0.
            } else {
                ((d.x * v.x + d.y * v.y) / len).clamp(0., 1.)
            };
            (d.x - v.x * t).powi(2) + (d.y - v.y * t).powi(2)
        })
        .fold(f64::INFINITY, f64::min)
}

pub fn closest_with_progress(path: &[P], q: P) -> (P, f64) {
    let mut traversed = 0.;
    let mut best = (path[0], 0., f64::INFINITY);
    for segment in path.windows(2) {
        let vector = segment[1] - segment[0];
        let delta = q - segment[0];
        let length_sq = vector.x * vector.x + vector.y * vector.y;
        let t = if length_sq == 0. {
            0.
        } else {
            ((delta.x * vector.x + delta.y * vector.y) / length_sq).clamp(0., 1.)
        };
        let point = p(segment[0].x + vector.x * t, segment[0].y + vector.y * t);
        let distance = (q.x - point.x).powi(2) + (q.y - point.y).powi(2);
        let segment_length = length_sq.sqrt();
        if distance < best.2 {
            best = (point, traversed + segment_length * t, distance);
        }
        traversed += segment_length;
    }
    (best.0, best.1)
}
