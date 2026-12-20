//! All coordinates belong to one camera. A crossing uses the fixed seam
//! instead of any projected point from the other camera.
use crate::cable::{Coord, Path, SAMPLES};

pub fn center(points: impl Iterator<Item = Coord>) -> Coord {
    let (x, y, n) = points.fold((0., 0., 0.), |(x, y, n), p| (x + p.0, y + p.1, n + 1.));
    (x / n, y / n)
}

fn bezier(a: Coord, b: Coord, c: Coord, d: Coord) -> Path {
    std::array::from_fn(|i| {
        let t = i as f64 / (SAMPLES - 1) as f64;
        let s = 1. - t;
        let axis = |a, b, c, d| a * s * s * s + 3. * s * t * (s * b + t * c) + d * t * t * t;
        (axis(a.0, b.0, c.0, d.0), axis(a.1, b.1, c.1, d.1))
    })
}

// Let each fan hang below its plugs before the heavier jacket turns.
pub fn trunk(a: Coord, b: Coord, scale: f64) -> Path {
    let (a, b, flip) = if a.1 <= b.1 {
        (a, b, false)
    } else {
        (b, a, true)
    };
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let slack = (dx.hypot(dy) * 0.25).clamp(34. * scale, 112. * scale);
    let bow = (dy * 0.36).min(100. * scale) * (1. - dx.abs() / (dy + scale * 100.)).max(0.);
    let start = (a.0 + dx * 0.14 + bow, a.1 + dy * 0.25 + slack * 0.68);
    // Keep the last joint alongside vertically spaced sockets, so the
    // upper branches don't run across the plugs on the lower device.
    let end = (b.0 - dx * 0.43 + bow * 0.9, b.1 + slack * 0.27 - dy * 0.13);
    let mut path = bezier(
        start,
        (start.0 + bow * 0.44, start.1 + dy * 0.36 + slack * 0.22),
        (end.0 - dx * 0.28 + bow * 0.35, end.1 + slack * 0.13),
        end,
    );
    if flip {
        path.reverse();
    }
    path
}

pub fn join(a: Coord, b: Coord, scale: f64) -> Coord {
    let sag = ((a.0 - b.0).abs() * 0.16).clamp(12. * scale, 60. * scale);
    ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5 + sag)
}

pub fn branch(p: Coord, join: Coord, scale: f64) -> Path {
    let (dx, dy) = (join.0 - p.0, join.1 - p.1);
    let slack = (dx.hypot(dy) * 0.33).clamp(12. * scale, 56. * scale);
    // On wide fans, sweep along the row of plugs before turning towards
    // the joint. Blend the controls as devices move past one another.
    let wide = ((dx.abs() - dy.abs() - 70. * scale) / (75. * scale)).clamp(0., 1.);
    let horizontal = (0.5 + (dx.abs() - dy.abs()) / (60. * scale)).clamp(0., 1.);
    let mix = |a: Coord, b: Coord, t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let drop = slack.min(32. * scale);
    let first = mix(
        (p.0, p.1 + dy.max(0.) * 0.36 + slack),
        (p.0, p.1 + drop),
        wide,
    );
    let bend = mix(
        (join.0, join.1 - dy * 0.27),
        (join.0 - dx * 0.43, join.1 + slack * 0.52),
        horizontal,
    );
    let sweep = mix(
        (join.0, p.1 + slack),
        (join.0 - dx * 0.18, p.1 + drop * 0.85),
        (0.5 + dy / (64. * scale)).clamp(0., 1.),
    );
    bezier(p, first, mix(bend, sweep, wide), join)
}
