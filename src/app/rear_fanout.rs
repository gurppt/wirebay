//! Initial exit depths and lane order for unfolded rear connections.
use super::{App, RouteKey, Terminals, CLEAR, EXIT, LANE};
use crate::{instance::UnitId, layout::P, selection::Rect};
use std::collections::BTreeMap;

const MAX_EXTRA_DEPTH: f64 = 120.;
const PORT_CLEARANCE: f64 = 2.;

#[derive(Clone, Copy)]
pub(super) struct RoutePlan {
    pub key: RouteKey,
    pub terminals: Terminals,
    pub depths: [f64; 2],
    pub max_depths: [f64; 2],
    depth_limits: [f64; 2],
    pub lane: f64,
    reversed: bool,
}

pub(super) fn initial_routes(app: &App) -> Vec<RoutePlan> {
    let center = |u| {
        let block = &app.layout.blocks[&u];
        block.pos + block.size * 0.5
    };
    let mut plans = Vec::new();
    let mut exits = BTreeMap::<(UnitId, bool, bool, bool), Vec<(usize, usize, f64)>>::new();
    let mut ranges = Vec::new();
    for &pair in &app.open_relations {
        if app.folded_owner(pair.0).is_some() || app.folded_owner(pair.1).is_some() {
            continue;
        }
        let Some(ids) = app.rear_links.get(&pair) else {
            continue;
        };
        let start = plans.len();
        for &id in ids {
            let cable = &app.doc.cables[&id];
            let from = &cable.a;
            for (ret, to) in
                std::iter::once((false, &cable.b)).chain(cable.third_end().map(|end| (true, end)))
            {
                if (from.unit.min(to.unit), from.unit.max(to.unit)) != pair {
                    continue;
                }
                let (a, da) = app.layout.terminal(from);
                let (b, db) = app.layout.terminal(to);
                for (side, (unit, remote, at, outward)) in
                    [(from.unit, to.unit, a, da), (to.unit, from.unit, b, db)]
                        .into_iter()
                        .enumerate()
                {
                    // A Y needs one shared visible stem at the common socket.
                    if side == 0 && cable.distribution_y.is_some() {
                        continue;
                    }
                    let vertical = outward.y != 0.;
                    let along = |point: P| if vertical { point.x } else { point.y };
                    let sign = if along(center(remote)) >= along(center(unit)) {
                        1.
                    } else {
                        -1.
                    };
                    let direction = (outward.x + outward.y) > 0.;
                    exits
                        .entry((unit, vertical, direction, sign > 0.))
                        .or_default()
                        .push((plans.len(), side, -sign * along(at)));
                }
                plans.push(RoutePlan {
                    key: (id, ret),
                    terminals: Terminals { a, b, da, db },
                    depths: [EXIT; 2],
                    max_depths: [EXIT; 2],
                    depth_limits: [EXIT + MAX_EXTRA_DEPTH; 2],
                    lane: 0.,
                    reversed: from.unit != pair.0,
                });
            }
        }
        ranges.push((start..plans.len(), center(pair.0), center(pair.1)));
    }
    for ((_, _, _, positive), exits) in &mut exits {
        exits.sort_by(|a, b| a.2.total_cmp(&b.2).then((a.0, a.1).cmp(&(b.0, b.1))));
        let bias = if *positive { 0. } else { 1.5 };
        let interval =
            LANE.min((MAX_EXTRA_DEPTH - bias) / exits.len().saturating_sub(1).max(1) as f64);
        let furthest = EXIT + bias + exits.len().saturating_sub(1) as f64 * interval;
        for (rank, &(i, side, _)) in exits.iter().enumerate() {
            plans[i].depths[side] = EXIT + bias + rank as f64 * interval;
            plans[i].max_depths[side] = furthest;
        }
    }
    limit_facing_exits(&mut plans);
    for (range, origin, destination) in ranges {
        let delta = destination - origin;
        let vertical = delta.x.abs() >= delta.y.abs();
        let sense = if delta.x * delta.y > 0. { -1. } else { 1. };
        let rank = |plan: &RoutePlan| {
            let t = plan.terminals;
            let source = if plan.reversed {
                t.b + t.db * plan.depths[1]
            } else {
                t.a + t.da * plan.depths[0]
            };
            (if vertical { source.y } else { source.x }) * sense
        };
        let routes = &mut plans[range];
        routes.sort_by(|a, b| rank(a).total_cmp(&rank(b)).then(a.key.cmp(&b.key)));
        let middle = routes.len().saturating_sub(1) as f64 * 0.5;
        for (i, plan) in routes.iter_mut().enumerate() {
            plan.lane = (i as f64 - middle) * LANE;
        }
    }
    plans
}

fn limit_facing_exits(plans: &mut [RoutePlan]) {
    let mut axes = BTreeMap::<(bool, u64), Vec<(f64, bool, usize, usize)>>::new();
    for (index, plan) in plans.iter().enumerate() {
        let t = plan.terminals;
        for (side, (at, normal)) in [(t.a, t.da), (t.b, t.db)].into_iter().enumerate() {
            let vertical = normal.y != 0.;
            let (coordinate, lateral) = if vertical { (at.y, at.x) } else { (at.x, at.y) };
            axes.entry((vertical, lateral.to_bits()))
                .or_default()
                .push((coordinate, normal.x + normal.y > 0., index, side));
        }
    }
    for exits in axes.values_mut().filter(|exits| exits.len() > 1) {
        exits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in exits.windows(2) {
            let [(a, true, i, start), (b, false, j, end)] = [pair[0], pair[1]] else {
                continue;
            };
            if plans[i].key.0 != plans[j].key.0 && b - a >= 6. + PORT_CLEARANCE {
                let max = (b - a - PORT_CLEARANCE) * 0.5;
                plans[i].depth_limits[start] = max;
                plans[j].depth_limits[end] = max;
            }
        }
    }
}

impl RoutePlan {
    pub(super) fn fit_exits(self, outlines: &[Rect]) -> [f64; 2] {
        let fit = |at: P, normal: P, side: usize| {
            let requested = self.depths[side];
            let depth = self.max_depths[side];
            let axis = |p: P| if normal.x != 0. { p.x } else { p.y };
            let cross = |p: P| if normal.x != 0. { p.y } else { p.x };
            let outward = normal.x + normal.y;
            let facing = |r: &Rect| if outward > 0. { r.a } else { r.b };
            let mut available = self.depth_limits[side].min(MAX_EXTRA_DEPTH + EXIT);
            for r in outlines {
                if cross(at) <= cross(r.a) || cross(at) >= cross(r.b) {
                    continue;
                }
                let ahead = (axis(facing(r)) - axis(at)) * outward;
                if ahead >= 0. {
                    available = available.min(ahead - CLEAR);
                }
            }
            if available < EXIT {
                return available.max(3.);
            }
            if available >= depth {
                return requested;
            }
            // Compress the entire fan-out in a restricted passage, preserving
            // the order instead of placing all longer exits on the same limit.
            EXIT + (requested - EXIT) * ((available - EXIT) / (depth - EXIT))
        };
        [
            fit(self.terminals.a, self.terminals.da, 0),
            fit(self.terminals.b, self.terminals.db, 1),
        ]
    }
}
