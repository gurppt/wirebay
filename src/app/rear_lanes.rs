//! Separation of nearby parallel segments in world coordinates.
use super::rear_stability::{valid_path, Terminals};
use crate::{layout::P, selection::Rect};

const PAIR_BUDGET: usize = 160_000;

pub(super) struct LanePath<'a> {
    pub points: &'a mut Vec<P>,
    pub terminals: Terminals,
    pub movable: bool,
}

struct Segment {
    route: usize,
    vertex: usize,
    at: f64,
    begin: f64,
    end: f64,
    // At a shared track, the direction of the adjacent turns breaks ties.
    approach: (f64, f64),
    lo: f64,
    hi: f64,
}

fn root(parents: &mut [usize], mut at: usize) -> usize {
    while parents[at] != at {
        parents[at] = parents[parents[at]];
        at = parents[at];
    }
    at
}

fn separate_axis(paths: &mut [LanePath<'_>], blocks: &[Rect], gap: f64, vertical: bool) {
    let axis = |p: P| if vertical { p.x } else { p.y };
    let run = |p: P| if vertical { p.y } else { p.x };
    let span = |a: P, b: P| (run(a).min(run(b)), run(a).max(run(b)));
    let parallel = |a: P, b: P| a != b && axis(a) == axis(b);
    let overlaps = |l: f64, h: f64, begin: f64, end: f64| l.max(begin) < h.min(end);
    let travel = gap * 3.;
    let mut segments = Vec::new();
    for (route, path) in paths.iter().enumerate() {
        for (vertex, segment) in path.points.windows(2).enumerate() {
            if !parallel(segment[0], segment[1]) {
                continue;
            }
            let at = axis(segment[0]);
            let (begin, end) = span(segment[0], segment[1]);
            let (mut lo, mut hi, mut approach) = (at, at, (at, at));
            if let (true, Some(before), Some(after)) = (
                path.movable,
                vertex.checked_sub(1).map(|i| path.points[i]),
                path.points.get(vertex + 2).copied(),
            ) {
                let left = axis(before);
                let right = axis(after);
                if left != at && right != at {
                    approach = (left.min(right), left.max(right));
                    (lo, hi) = (at - travel, at + travel);
                    for turn in [left, right] {
                        if turn < at {
                            lo = lo.max((turn + 1.).min(at));
                        } else {
                            hi = hi.min((turn - 1.).max(at));
                        }
                    }
                    for block in blocks {
                        let (a, b) = span(block.a, block.b);
                        if overlaps(begin, end, a, b) {
                            if axis(block.b) <= at {
                                lo = lo.max(axis(block.b));
                            } else if axis(block.a) >= at {
                                hi = hi.min(axis(block.a));
                            }
                        }
                    }
                }
            }
            segments.push(Segment {
                route,
                vertex,
                at,
                begin,
                end,
                approach,
                lo,
                hi,
            });
        }
    }
    segments.sort_by(|a, b| {
        a.at.total_cmp(&b.at)
            .then(a.approach.0.total_cmp(&b.approach.0))
            .then(a.approach.1.total_cmp(&b.approach.1))
            .then(a.route.cmp(&b.route))
            .then(a.vertex.cmp(&b.vertex))
    });
    let count = segments.len();
    let mut parents: Vec<_> = (0..count).collect();
    let mut heads = vec![Vec::new(); count];
    let mut budget = PAIR_BUDGET;
    for (j, b) in segments.iter().enumerate() {
        for i in (0..j).rev() {
            let a = &segments[i];
            if b.at - a.at >= 2. * travel + gap {
                break;
            }
            if budget == 0 {
                return;
            }
            budget -= 1;
            if a.route == b.route || !overlaps(a.begin, a.end, b.begin, b.end) {
                continue;
            }
            if a.lo == a.hi && b.lo == b.hi {
                continue;
            }
            heads[i].push(j);
            let ri = root(&mut parents, i);
            let rj = root(&mut parents, j);
            parents[rj] = ri;
        }
    }
    let mut groups = vec![Vec::new(); count];
    for at in 0..count {
        let leader = root(&mut parents, at);
        groups[leader].push(at);
    }

    let mut upper: Vec<_> = segments.iter().map(|s| s.hi).collect();
    let mut lower: Vec<_> = segments.iter().map(|s| s.lo).collect();
    let mut chosen: Vec<_> = segments.iter().map(|s| s.at).collect();
    for group in groups.iter().filter(|g| g.len() > 1) {
        if !group.iter().any(|&i| {
            heads[i]
                .iter()
                .any(|&j| segments[j].at - segments[i].at < gap)
        }) {
            continue;
        }
        let mut solved = false;
        for separation in [gap, gap * 0.5] {
            for &i in group.iter().rev() {
                let s = &segments[i];
                upper[i] = heads[i]
                    .iter()
                    .fold(s.hi, |hi, &j| hi.min(upper[j] - separation));
            }
            if group.iter().any(|&i| upper[i] < segments[i].lo) {
                continue;
            }
            for &i in group {
                lower[i] = segments[i].lo;
            }
            for &i in group {
                chosen[i] = segments[i].at.clamp(lower[i], upper[i]);
                for &j in &heads[i] {
                    lower[j] = lower[j].max(chosen[i] + separation);
                }
            }
            solved = true;
            break;
        }
        if !solved {
            continue;
        }

        let changed: Vec<_> = group
            .iter()
            .copied()
            .filter(|&i| segments[i].at != chosen[i])
            .map(|i| (i, turn_directions(paths, &segments[i], &axis)))
            .collect();
        // The shifted segments keep their intervals. The adjacent turns must
        // still point the same way after all lanes in the group have moved.
        for &(i, _) in &changed {
            move_segment(paths, &segments[i], chosen[i], vertical);
        }
        if changed.iter().any(|&(i, directions)| {
            let path = &paths[segments[i].route];
            directions != turn_directions(paths, &segments[i], &axis)
                || !valid_path(path.points, path.terminals, blocks.iter().copied())
        }) {
            for &(i, _) in &changed {
                move_segment(paths, &segments[i], segments[i].at, vertical);
            }
        }
    }
}

fn turn_directions(
    paths: &[LanePath<'_>],
    segment: &Segment,
    axis: &impl Fn(P) -> f64,
) -> [f64; 2] {
    let points = &paths[segment.route].points;
    let i = segment.vertex;
    [
        (axis(points[i]) - axis(points[i - 1])).signum(),
        (axis(points[i + 2]) - axis(points[i + 1])).signum(),
    ]
}

fn move_segment(paths: &mut [LanePath<'_>], segment: &Segment, at: f64, vertical: bool) {
    let points = &mut paths[segment.route].points;
    for p in &mut points[segment.vertex..=segment.vertex + 1] {
        if vertical {
            p.x = at;
        } else {
            p.y = at;
        }
    }
}

pub(super) fn separate(paths: &mut [LanePath<'_>], blocks: &[Rect], gap: f64) {
    if paths.iter().any(|path| path.movable) {
        separate_axis(paths, blocks, gap, true);
        separate_axis(paths, blocks, gap, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::p;

    fn cable(top: f64, bottom: f64) -> (Terminals, Vec<P>) {
        let terminals = Terminals {
            a: p(0., top),
            b: p(0., bottom),
            da: p(1., 0.),
            db: p(1., 0.),
        };
        (
            terminals,
            vec![terminals.a, p(40., top), p(40., bottom), terminals.b],
        )
    }

    #[test]
    fn separates_coincident_tracks_in_order_without_moving_the_fixed_route() {
        let (a, mut first) = cable(10., 60.);
        let (b, mut second) = cable(20., 80.);
        let (c, mut fixed) = cable(5., 95.);
        let original = fixed.clone();
        let mut paths = [
            LanePath {
                points: &mut first,
                terminals: a,
                movable: true,
            },
            LanePath {
                points: &mut second,
                terminals: b,
                movable: true,
            },
            LanePath {
                points: &mut fixed,
                terminals: c,
                movable: false,
            },
        ];
        separate(&mut paths, &[], 5.);
        assert_eq!(fixed, original);
        assert!(first[1].x + 5. <= second[1].x);
        assert!(second[1].x + 5. <= fixed[1].x);
        assert!(valid_path(&first, a, std::iter::empty()));
        assert!(valid_path(&second, b, std::iter::empty()));
    }

    #[test]
    fn narrow_passage_keeps_valid_routes_when_the_track_cannot_slide() {
        let (a, mut first) = cable(10., 60.);
        let (b, mut second) = cable(20., 80.);
        let original = [first.clone(), second.clone()];
        let blocks = [
            Rect {
                a: p(25., 30.),
                b: p(40., 50.),
            },
            Rect {
                a: p(40., 30.),
                b: p(55., 50.),
            },
        ];
        let mut paths = [
            LanePath {
                points: &mut first,
                terminals: a,
                movable: true,
            },
            LanePath {
                points: &mut second,
                terminals: b,
                movable: true,
            },
        ];
        separate(&mut paths, &blocks, 5.);
        assert_eq!([first, second], original);
    }
}
