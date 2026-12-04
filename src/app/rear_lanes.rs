//! Separation of nearby parallel segments in world coordinates.
use super::rear_stability::{valid_path, Terminals};
use crate::{layout::P, selection::Rect};

const PAIR_BUDGET: usize = 160_000;
#[cfg(test)]
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub(super) struct NudgeStats {
    pub candidates: usize,
    pub solved: usize,
    pub applied: usize,
    pub infeasible: usize,
    pub rolled_back: usize,
    pub budget_exhausted: usize,
}

#[cfg(test)]
thread_local! {
    static STATS: std::cell::Cell<Option<NudgeStats>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(super) fn measure<T>(operation: impl FnOnce() -> T) -> (T, NudgeStats) {
    STATS.set(Some(NudgeStats::default()));
    let result = operation();
    (result, STATS.take().unwrap())
}

macro_rules! count {
    ($field:ident) => {
        #[cfg(test)]
        STATS.with(|slot| {
            if let Some(mut stats) = slot.get() {
                stats.$field += 1;
                slot.set(Some(stats));
            }
        });
    };
}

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
                count!(budget_exhausted);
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

    let mut solver = LaneSolver::new(&segments, &heads, gap);
    for group in groups.iter().filter(|g| g.len() > 1) {
        if !group.iter().any(|&i| {
            heads[i]
                .iter()
                .any(|&j| segments[j].at - segments[i].at < gap)
        }) {
            continue;
        }
        count!(candidates);
        // Keep trying the original ordered constraints. A local failure anchors
        // the offending track and leaves the rest of the component solvable.
        for retry in 0..=4 {
            let failure = match solver
                .solve(group, gap, retry != 0)
                .or_else(|_| solver.solve(group, gap * 0.5, retry != 0))
            {
                Err(index) => {
                    count!(infeasible);
                    index
                }
                Ok(()) => {
                    count!(solved);
                    let axis = |p: P| if vertical { p.x } else { p.y };
                    let changed: Vec<_> = group
                        .iter()
                        .copied()
                        .filter(|&i| segments[i].at != solver.chosen[i])
                        .map(|i| (i, turn_directions(paths, &segments[i], &axis)))
                        .collect();
                    if changed.is_empty() {
                        break;
                    }
                    for &(i, _) in &changed {
                        move_segment(paths, &segments[i], solver.chosen[i], vertical);
                    }
                    let invalid = changed.iter().find(|&&(i, directions)| {
                        let path = &paths[segments[i].route];
                        directions != turn_directions(paths, &segments[i], &axis)
                            || !valid_path(path.points, path.terminals, blocks.iter().copied())
                    });
                    let Some(&(invalid, _)) = invalid else {
                        count!(applied);
                        break;
                    };
                    count!(rolled_back);
                    for &(i, _) in &changed {
                        move_segment(paths, &segments[i], segments[i].at, vertical);
                    }
                    invalid
                }
            };
            let Some(constrained) = solver.constrained_track(failure, gap * 0.5, retry != 0) else {
                break;
            };
            solver.freeze(constrained);
        }
    }
}

struct LaneSolver<'a> {
    segments: &'a [Segment],
    heads: &'a [Vec<usize>],
    frozen: Vec<bool>,
    upper: Vec<f64>,
    lower: Vec<f64>,
    chosen: Vec<f64>,
    preferred: f64,
}

impl<'a> LaneSolver<'a> {
    fn new(segments: &'a [Segment], heads: &'a [Vec<usize>], preferred: f64) -> Self {
        Self {
            segments,
            heads,
            frozen: segments.iter().map(|s| s.lo == s.hi).collect(),
            upper: vec![0.; segments.len()],
            lower: vec![0.; segments.len()],
            chosen: vec![0.; segments.len()],
            preferred,
        }
    }

    fn separation(&self, i: usize, j: usize, gap: f64, retry: bool) -> f64 {
        let distance = self.segments[j].at - self.segments[i].at;
        match (retry, self.frozen[i], self.frozen[j]) {
            (true, true, true) => 0.,
            // A fixed lane still limits its neighbour. If the original gap was
            // already too narrow, keep at least that gap, with one pixel for
            // an exact coincidence when neighbouring turns permit it.
            (true, true, _) | (true, _, true) => gap.min(distance.max(1.)),
            _ => gap.max(distance.min(self.preferred)),
        }
    }

    fn solve(&mut self, group: &[usize], gap: f64, retry: bool) -> Result<(), usize> {
        for &i in group.iter().rev() {
            let segment = &self.segments[i];
            let end = if self.frozen[i] {
                segment.at
            } else {
                segment.hi
            };
            self.upper[i] = self.heads[i].iter().fold(end, |hi, &j| {
                hi.min(self.upper[j] - self.separation(i, j, gap, retry))
            });
        }
        for &i in group {
            let segment = &self.segments[i];
            self.lower[i] = if self.frozen[i] {
                segment.at
            } else {
                segment.lo
            };
            if self.upper[i] < self.lower[i] {
                return Err(i);
            }
        }
        for &i in group {
            if self.lower[i] - self.upper[i] > 1e-8 {
                return Err(i);
            }
            self.chosen[i] = self.segments[i]
                .at
                .clamp(self.lower[i].min(self.upper[i]), self.upper[i]);
            for &j in &self.heads[i] {
                self.lower[j] =
                    self.lower[j].max(self.chosen[i] + self.separation(i, j, gap, retry));
            }
        }
        Ok(())
    }

    fn constrained_track(&self, mut i: usize, gap: f64, retry: bool) -> Option<usize> {
        // Follow the successor which reduced the available interval if the
        // failing track is already fixed. All edges follow physical lane order.
        while self.frozen[i] {
            i = *self.heads[i].iter().min_by(|&&j, &&k| {
                (self.upper[j] - self.separation(i, j, gap, retry))
                    .total_cmp(&(self.upper[k] - self.separation(i, k, gap, retry)))
            })?;
        }
        Some(i)
    }

    fn freeze(&mut self, index: usize) {
        self.frozen[index] = true;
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

    #[test]
    fn constrained_tracks_remain_boundaries_for_a_movable_subgroup() {
        let track = |at, lo, hi| Segment {
            route: 0,
            vertex: 0,
            at,
            begin: 0.,
            end: 100.,
            approach: (at, at),
            lo,
            hi,
        };
        let tracks = [
            track(39., 39., 39.),
            track(40., 38., 50.),
            track(41., 41., 41.),
            track(41.5, 41.5, 60.),
        ];
        let heads = [vec![1], vec![2, 3], vec![3], vec![]];
        let group = [0, 1, 2, 3];
        let mut solver = LaneSolver::new(&tracks, &heads, 5.);
        let failure = solver.solve(&group, 2.5, false).unwrap_err();
        let fixed = solver.constrained_track(failure, 2.5, false).unwrap();
        assert_eq!(fixed, 1);
        solver.freeze(fixed);
        solver.solve(&group, 5., true).unwrap();
        assert_eq!(solver.chosen, [39., 40., 41., 42.]);
    }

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
