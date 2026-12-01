//! Local orthogonal segment separation inspired by libavoid's nudging pass.
//!
//! Routing remains the layout module's responsibility. This pass only moves
//! internal, parallel Manhattan segments inside the free interval allowed by
//! the hardware blocks.
use crate::instance::UnitId;
use crate::layout::{Block, P};
use std::collections::{BTreeMap, BTreeSet};

const PITCH: f64 = 7.;
const BLOCK_GAP: f64 = 18.;

#[derive(Clone, Copy, Debug)]
struct Segment {
    cable: u32,
    index: usize,
    horizontal: bool,
    coord: f64,
    low: f64,
    high: f64,
    min: f64,
    max: f64,
}

pub fn separate(routes: &mut BTreeMap<u32, Vec<P>>, blocks: &BTreeMap<UnitId, Block>) {
    for path in routes.values_mut() {
        path.dedup();
    }
    let mut bands = BTreeMap::<(bool, i64), Vec<Segment>>::new();
    for (&cable, path) in routes.iter() {
        if path.len() < 4 {
            continue;
        }
        for index in 1..path.len() - 2 {
            let (a, b) = (path[index], path[index + 1]);
            let horizontal = (a.y - b.y).abs() < f64::EPSILON;
            let vertical = (a.x - b.x).abs() < f64::EPSILON;
            if !horizontal && !vertical {
                continue;
            }
            let (coord, low, high) = if horizontal {
                (a.y, a.x.min(b.x), a.x.max(b.x))
            } else {
                (a.x, a.y.min(b.y), a.y.max(b.y))
            };
            if high - low < PITCH * 2. {
                continue;
            }
            let (min, max) = free_interval(horizontal, coord, low, high, blocks);
            bands
                .entry((horizontal, (coord / PITCH).round() as i64))
                .or_default()
                .push(Segment {
                    cable,
                    index,
                    horizontal,
                    coord,
                    low,
                    high,
                    min,
                    max,
                });
        }
    }
    for segments in bands.values_mut() {
        segments.sort_by(|a, b| a.low.total_cmp(&b.low).then_with(|| a.cable.cmp(&b.cable)));
        let mut start = 0;
        while start < segments.len() {
            let mut end = start + 1;
            let mut reach = segments[start].high;
            while end < segments.len() && segments[end].low < reach {
                reach = reach.max(segments[end].high);
                end += 1;
            }
            spread(&mut segments[start..end], routes);
            start = end;
        }
    }
}

fn free_interval(
    horizontal: bool,
    coord: f64,
    low: f64,
    high: f64,
    blocks: &BTreeMap<UnitId, Block>,
) -> (f64, f64) {
    let mut min = f64::NEG_INFINITY;
    let mut max = f64::INFINITY;
    for block in blocks.values() {
        let (along_low, along_high, across_low, across_high) = if horizontal {
            (
                block.pos.x,
                block.pos.x + block.size.x,
                block.pos.y,
                block.pos.y + block.size.y,
            )
        } else {
            (
                block.pos.y,
                block.pos.y + block.size.y,
                block.pos.x,
                block.pos.x + block.size.x,
            )
        };
        if low >= along_high || high <= along_low {
            continue;
        }
        if coord <= across_low {
            max = max.min(across_low - BLOCK_GAP);
        } else if coord >= across_high {
            min = min.max(across_high + BLOCK_GAP);
        } else {
            return (coord, coord);
        }
    }
    (min, max)
}

fn spread(group: &mut [Segment], routes: &mut BTreeMap<u32, Vec<P>>) {
    let distinct: BTreeSet<_> = group.iter().map(|segment| segment.cable).collect();
    if distinct.len() < 2 || distinct.len() != group.len() {
        return;
    }
    group.sort_by(|a, b| {
        a.coord
            .total_cmp(&b.coord)
            .then_with(|| a.cable.cmp(&b.cable))
            .then_with(|| a.index.cmp(&b.index))
    });
    let centre = group.iter().map(|segment| segment.coord).sum::<f64>() / group.len() as f64;
    let first = centre - (group.len() - 1) as f64 * PITCH * 0.5;
    let mut positions = Vec::with_capacity(group.len());
    for (rank, segment) in group.iter().enumerate() {
        let wanted = first + rank as f64 * PITCH;
        let previous = positions.last().copied().unwrap_or(f64::NEG_INFINITY);
        positions.push(wanted.max(segment.min).max(previous + PITCH));
    }
    for rank in (0..group.len()).rev() {
        let next = positions.get(rank + 1).copied().unwrap_or(f64::INFINITY);
        positions[rank] = positions[rank].min(group[rank].max).min(next - PITCH);
    }
    if positions
        .iter()
        .zip(group.iter())
        .any(|(position, segment)| *position < segment.min || *position > segment.max)
    {
        return;
    }
    for (segment, position) in group.iter().zip(positions) {
        let path = &mut routes.get_mut(&segment.cable).unwrap();
        if segment.horizontal {
            path[segment.index].y = position;
            path[segment.index + 1].y = position;
        } else {
            path[segment.index].x = position;
            path[segment.index + 1].x = position;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{p, Block};

    #[test]
    fn overlapping_segments_are_spaced_and_endpoints_stay_fixed() {
        let mut routes = BTreeMap::from([
            (1, vec![p(0., 0.), p(10., 0.), p(10., 50.), p(20., 50.)]),
            (2, vec![p(0., 7.), p(10., 7.), p(10., 57.), p(20., 57.)]),
        ]);
        let endpoints: Vec<_> = routes.values().map(|path| (path[0], path[3])).collect();
        separate(&mut routes, &BTreeMap::new());
        assert!((routes[&1][1].x - routes[&2][1].x).abs() >= PITCH);
        assert_eq!(
            routes
                .values()
                .map(|path| (path[0], path[3]))
                .collect::<Vec<_>>(),
            endpoints
        );
    }

    #[test]
    fn obstacle_bound_pushes_a_group_outward() {
        let mut routes = BTreeMap::from([
            (
                1,
                vec![p(-20., -30.), p(-10., -18.), p(110., -18.), p(120., -30.)],
            ),
            (
                2,
                vec![p(-20., -40.), p(-10., -18.), p(110., -18.), p(120., -40.)],
            ),
        ]);
        let blocks = BTreeMap::from([(
            UnitId::from("DL241"),
            Block {
                pos: p(0., 0.),
                size: p(100., 80.),
                pins: vec![],
                horizontal: true,
            },
        )]);
        separate(&mut routes, &blocks);
        let ys = [routes[&1][1].y, routes[&2][1].y];
        assert!((ys[0] - ys[1]).abs() >= PITCH);
        assert!(ys.into_iter().all(|y| y <= -BLOCK_GAP));
    }
}
