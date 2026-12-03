//! Local routes for unfolded relations. All guides are in document coordinates.
use super::{
    rear::segment_distance,
    rear_lanes::{separate, LanePath},
    rear_stability::{repair, valid_path, Terminals},
    App,
};
use crate::instance::UnitId;
use crate::{
    layout::{p, P},
    selection::Rect,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};
use wirebay::document::project::RouteKey;

const LANE: f64 = 5.;
const EXIT: f64 = 9.;
const CLEAR: f64 = 5.;
const RAILS: usize = 14;
const BRIDGES: usize = 512;

#[derive(Default, Clone)]
pub(crate) struct WorldCache {
    stamp: Option<u64>,
    blocks: BTreeMap<UnitId, Rect>,
    paths: BTreeMap<RouteKey, WorldPath>,
}

#[derive(Clone)]
struct WorldPath {
    terminals: Terminals,
    lane: f64,
    guide_stamp: u64,
    points: Vec<P>,
    valid: bool,
}

#[derive(Default)]
pub(crate) struct RearGeometry {
    pub paths: Vec<RearTrace>,
    pub jumps: Vec<Jump>,
}

pub(crate) struct RearTrace {
    pub id: u32,
    pub ret: bool,
    pub points: Vec<P>,
    pub degraded: bool,
}

pub(crate) struct Jump {
    pub at: P,
    pub over: usize,
    pub vertical: bool,
}

impl RearTrace {
    pub fn key(&self) -> RouteKey {
        (self.id, self.ret)
    }

    pub fn nearest(&self, at: P, inside: bool) -> Option<(P, bool, f64)> {
        let segments = self.points.len().saturating_sub(1);
        self.points
            .windows(2)
            .enumerate()
            .filter(|(index, _)| !inside || (*index != 0 && *index + 1 != segments))
            .map(|(_, line)| {
                let (a, b) = (line[0], line[1]);
                let clamp = |v: f64, a: f64, b: f64| v.clamp(a.min(b), a.max(b));
                (
                    p(clamp(at.x, a.x, b.x), clamp(at.y, a.y, b.y)),
                    a.x == b.x,
                    segment_distance(at, a, b),
                )
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
    }
}

fn elbow(a: P, b: P, axis: f64, vertical: bool) -> [P; 4] {
    if vertical {
        [a, p(axis, a.y), p(axis, b.y), b]
    } else {
        [a, p(a.x, axis), p(b.x, axis), b]
    }
}

fn length(points: &[P]) -> f64 {
    points
        .windows(2)
        .map(|w| (w[1].x - w[0].x).abs() + (w[1].y - w[0].y).abs())
        .sum()
}

fn append(points: &mut Vec<P>, next: impl IntoIterator<Item = P>) {
    for point in next {
        let Some(&last) = points.last() else {
            points.push(point);
            continue;
        };
        if last == point {
            continue;
        }
        if let Some(previous) = points.len().checked_sub(2).map(|index| points[index]) {
            if (previous.x == last.x
                && last.x == point.x
                && (last.y - previous.y) * (point.y - last.y) >= 0.)
                || (previous.y == last.y
                    && last.y == point.y
                    && (last.x - previous.x) * (point.x - last.x) >= 0.)
            {
                *points.last_mut().unwrap() = point;
                continue;
            }
        }
        points.push(point);
    }
}

fn leg(a: P, b: P, lane: f64, obstacles: &[Rect]) -> Vec<P> {
    let preferred_vertical = (a.x - b.x).abs() >= (a.y - b.y).abs();
    let middle = (a + b) * 0.5;
    let preferred = elbow(
        a,
        b,
        if preferred_vertical {
            middle.x + lane
        } else {
            middle.y + lane
        },
        preferred_vertical,
    );
    let crossings = |path: &[P]| {
        path.windows(2)
            .filter(|segment| segment[0] != segment[1])
            .map(|w| {
                obstacles
                    .iter()
                    .filter(|rect| rect.intersects_segment(w[0], w[1]))
                    .count()
            })
            .sum::<usize>()
    };
    let hits = crossings(&preferred);
    if hits == 0 {
        return preferred.to_vec();
    }
    let mut best = (hits, length(&preferred), preferred.to_vec());
    let consider = |best: &mut (_, _, Vec<P>), candidate: &[P]| {
        let candidate_score = (crossings(candidate), length(candidate));
        if candidate_score < (best.0, best.1) {
            *best = (candidate_score.0, candidate_score.1, candidate.to_vec());
        }
    };
    let mut rails = [Vec::new(), Vec::new()];
    let margin = 1. + lane.abs().min(20.);
    for obstacle in obstacles {
        rails[0].extend([obstacle.a.x - margin, obstacle.b.x + margin]);
        rails[1].extend([obstacle.a.y - margin, obstacle.b.y + margin]);
    }
    for (axis, values) in rails.iter_mut().enumerate() {
        let center = if axis == 0 { middle.x } else { middle.y };
        values.sort_by(|x, y| (x - center).abs().total_cmp(&(y - center).abs()));
        values.dedup();
        for &rail in values.iter().take(RAILS) {
            consider(&mut best, &elbow(a, b, rail, axis == 0));
        }
    }
    // A small number of double turns can escape a module on the side of a pin.
    for &x in rails[0].iter().take(6) {
        for &y in rails[1].iter().take(6) {
            consider(&mut best, &[a, p(x, a.y), p(x, y), p(b.x, y), b]);
            consider(&mut best, &[a, p(a.x, y), p(x, y), p(x, b.y), b]);
        }
    }
    if best.0 != 0 {
        // The nearest rails may all end inside a tall module's span.
        // Try the four outside rails even when they fall beyond that budget.
        for (axis, values) in rails.iter().enumerate() {
            if let Some(low) = values.iter().copied().min_by(f64::total_cmp) {
                consider(&mut best, &elbow(a, b, low, axis == 0));
            }
            if let Some(high) = values.iter().copied().max_by(f64::total_cmp) {
                consider(&mut best, &elbow(a, b, high, axis == 0));
            }
        }
    }
    best.2
}

fn jumps(paths: &[RearTrace], bounds: Rect) -> Vec<Jump> {
    type Segment = (usize, P, P);
    let mut horizontal = Vec::<Segment>::new();
    let mut vertical = BTreeMap::<i32, Vec<Segment>>::new();
    for (index, route) in paths.iter().enumerate() {
        if route.degraded {
            continue;
        }
        for w in route.points.windows(2) {
            let [a, b] = [
                p(w[0].x.round(), w[0].y.round()),
                p(w[1].x.round(), w[1].y.round()),
            ];
            if !bounds.intersects_segment(a, b) {
                continue;
            }
            if a.y == b.y && (a.x - b.x).abs() >= 14. {
                horizontal.push((index, p(a.x.min(b.x), a.y), p(a.x.max(b.x), a.y)));
            } else if a.x == b.x && (a.y - b.y).abs() >= 14. {
                vertical.entry(a.x as i32).or_default().push((
                    index,
                    p(a.x, a.y.min(b.y)),
                    p(a.x, a.y.max(b.y)),
                ));
            }
        }
    }
    let mut found = Vec::new();
    let mut stamps = BTreeSet::new();
    let mut budget = 32_768;
    for (h, a, b) in horizontal {
        for (&x, lines) in vertical.range(a.x as i32 + 6..=b.x as i32 - 6) {
            for &(v, top, bottom) in lines {
                if budget == 0 || found.len() == BRIDGES {
                    return found;
                }
                budget -= 1;
                if paths[v].id == paths[h].id || a.y <= top.y + 6. || a.y >= bottom.y - 6. {
                    continue;
                }
                let y = a.y as i32;
                // One mark per small tile, even if several lanes crowd the crossing.
                if stamps.insert((x.div_euclid(9), y.div_euclid(9))) {
                    found.push(Jump {
                        at: p(f64::from(x), a.y),
                        over: v.max(h),
                        vertical: v > h,
                    });
                }
            }
        }
    }
    found
}

fn route_points(
    terminals: Terminals,
    step: f64,
    lane: f64,
    guides: &[([f64; 2], bool)],
    obstacles: &[Rect],
) -> Vec<P> {
    let Terminals { a, b, da, db } = terminals;
    let mut out = a + da * step;
    let incoming = b + db * step;
    let mut points = vec![a, out];
    for &([x, y], vertical) in guides {
        let center = p(x, y);
        let direction = if vertical {
            p(0., if center.y >= out.y { 12. } else { -12. })
        } else {
            p(if center.x >= out.x { 12. } else { -12. }, 0.)
        };
        append(&mut points, leg(out, center - direction, lane, obstacles));
        out = center + direction;
        append(&mut points, [out]);
    }
    append(&mut points, leg(out, incoming, lane, obstacles));
    append(&mut points, [b]);
    points
}

fn checked_route(
    terminals: Terminals,
    step: f64,
    lane: f64,
    guides: &[([f64; 2], bool)],
    outlines: &[Rect],
    clearance: &[Rect],
) -> (Vec<P>, bool) {
    let valid = |points: &[P]| valid_path(points, terminals, outlines.iter().copied());
    let first = route_points(terminals, step, lane, guides, clearance);
    if valid(&first) {
        return (first, true);
    }

    // In a narrow gap the requested port exit can reach a neighbour.
    // Try the minimum stub against the physical outlines before marking it blocked.
    let short = route_points(terminals, 3., lane, guides, outlines);
    if valid(&short) {
        return (short, true);
    }
    (first, false)
}

impl App {
    pub(crate) fn invalidate_rear_paths(&mut self) {
        self.rear_world.get_mut().stamp = None;
        self.rear_geometry_cache.get_mut().take();
    }

    pub(crate) fn rear_geometry(&self) -> Rc<RearGeometry> {
        if self.open_relations.is_empty() {
            return Rc::default();
        }
        let camera = self.camera;
        let area = camera.viewport;
        let mut world_hash = DefaultHasher::new();
        self.open_relations.hash(&mut world_hash);
        for (&id, block) in &self.layout.blocks {
            id.hash(&mut world_hash);
            self.folded_owner(id).hash(&mut world_hash);
            block.horizontal.hash(&mut world_hash);
            for coord in [block.pos.x, block.pos.y, block.size.x, block.size.y] {
                coord.to_bits().hash(&mut world_hash);
            }
        }
        let world_stamp = world_hash.finish();
        let mut hash = DefaultHasher::new();
        world_stamp.hash(&mut hash);
        self.shown_multipair.hash(&mut hash);
        for coord in [area.x, area.y, area.width, area.height] {
            coord.hash(&mut hash);
        }
        for coord in [camera.origin.x, camera.origin.y, camera.zoom] {
            coord.to_bits().hash(&mut hash);
        }
        let key = hash.finish();
        if let Some((_, cached)) = self
            .rear_geometry_cache
            .borrow()
            .as_ref()
            .filter(|(stamp, _)| *stamp == key)
        {
            return Rc::clone(cached);
        }
        let bounds = Rect {
            a: p(area.x.into(), area.y.into()),
            b: p(area.right().into(), area.bottom().into()),
        };
        let mut world = self.rear_world.borrow_mut();
        if world.stamp != Some(world_stamp) {
            *world = self.route_world(world_stamp, std::mem::take(&mut *world));
        }
        let hidden_members: BTreeSet<_> = self
            .shown_multipair
            .and_then(|id| self.doc.multipairs().get(&id))
            .into_iter()
            .flat_map(|pair| pair.member_ids())
            .collect();
        let paths: Vec<_> = world
            .paths
            .iter()
            .filter(|((id, _), _)| !hidden_members.contains(id))
            .filter_map(|(&(id, ret), path)| {
                let points: Vec<_> = path.points.iter().map(|&at| camera.screen(at)).collect();
                points
                    .windows(2)
                    .any(|line| bounds.intersects_segment(line[0], line[1]))
                    .then_some(RearTrace {
                        id,
                        ret,
                        points,
                        degraded: !path.valid,
                    })
            })
            .collect();
        let bridges = jumps(&paths, bounds);
        let geometry = Rc::new(RearGeometry {
            paths,
            jumps: bridges,
        });
        self.rear_geometry_cache
            .replace(Some((key, Rc::clone(&geometry))));
        geometry
    }

    pub(crate) fn invalid_rear_drawing(&self, key: RouteKey) -> bool {
        self.rear_geometry();
        self.rear_world
            .borrow()
            .paths
            .get(&key)
            .is_some_and(|path| !path.valid)
    }

    fn route_world(&self, stamp: u64, mut previous: WorldCache) -> WorldCache {
        let blocks: BTreeMap<_, _> = self
            .layout
            .blocks
            .iter()
            .filter(|(u, _)| self.folded_owner(**u).is_none())
            .map(|(&id, b)| {
                (
                    id,
                    Rect {
                        a: b.pos,
                        b: b.pos + b.size,
                    },
                )
            })
            .collect();
        let moved: Vec<_> = blocks
            .iter()
            .filter(|(id, b)| previous.blocks.get(id) != Some(b))
            .map(|(_, b)| *b)
            .collect();
        let outlines: Vec<_> = blocks.values().copied().collect();
        let obstacles: Vec<_> = outlines
            .iter()
            .map(|b| Rect {
                a: b.a - p(CLEAR, CLEAR),
                b: b.b + p(CLEAR, CLEAR),
            })
            .collect();
        let mut paths = BTreeMap::new();
        let mut movable = BTreeSet::new();
        for pair in &self.open_relations {
            if self.folded_owner(pair.0).is_some() || self.folded_owner(pair.1).is_some() {
                continue;
            }
            let Some(ids) = self.rear_links.get(pair) else {
                continue;
            };
            for (lane, &id) in ids.iter().enumerate() {
                let cable = &self.doc.cables[&id];
                let lane_width = (lane as f64 - (ids.len() - 1) as f64 * 0.5) * LANE;
                for (ret, to) in std::iter::once((false, &cable.b))
                    .chain(cable.insert_y.iter().map(|y| (true, &y.return_end)))
                {
                    let from = &cable.a;
                    if (from.unit.min(to.unit), from.unit.max(to.unit)) != *pair {
                        continue;
                    }
                    let (a, da) = self.layout.terminal(from);
                    let (b, db) = self.layout.terminal(to);
                    let terminals = Terminals { a, b, da, db };
                    let route_key = (id, ret);
                    let drawing = self
                        .route_draft(route_key)
                        .or_else(|| self.routes.get(&route_key));
                    let mut guides_hash = DefaultHasher::new();
                    for &([x, y], vertical) in drawing.into_iter().flat_map(|d| &d.guides) {
                        x.to_bits().hash(&mut guides_hash);
                        y.to_bits().hash(&mut guides_hash);
                        vertical.hash(&mut guides_hash);
                    }
                    let guide_stamp = guides_hash.finish();
                    if let Some(mut old) = previous.paths.remove(&route_key).filter(|old| {
                        old.valid && old.guide_stamp == guide_stamp && old.lane == lane_width
                    }) {
                        if old.terminals == terminals
                            && !old.points.windows(2).any(|line| {
                                moved
                                    .iter()
                                    .any(|b| b.intersects_interior(line[0], line[1]))
                            })
                        {
                            paths.insert(route_key, old);
                            continue;
                        }
                        if drawing.is_none_or(|d| d.guides.is_empty()) {
                            if let Some(points) = repair(&old.points, old.terminals, terminals)
                                .filter(|points| {
                                    valid_path(points, terminals, blocks.values().copied())
                                })
                            {
                                old.points = points;
                                old.terminals = terminals;
                                paths.insert(route_key, old);
                                continue;
                            }
                        }
                    }
                    let step = EXIT + (lane % 12) as f64 * LANE;
                    let (points, valid) = checked_route(
                        terminals,
                        step,
                        lane_width,
                        drawing.map_or(&[], |d| d.guides.as_slice()),
                        &outlines,
                        &obstacles,
                    );
                    if valid && drawing.is_none_or(|d| d.guides.is_empty()) {
                        movable.insert(route_key);
                    }
                    paths.insert(
                        route_key,
                        WorldPath {
                            terminals,
                            lane: lane_width,
                            guide_stamp,
                            points,
                            valid,
                        },
                    );
                }
            }
        }
        if !movable.is_empty() {
            let mut tracks: Vec<_> = paths
                .iter_mut()
                .filter(|(_, path)| path.valid)
                .map(|(key, path)| LanePath {
                    points: &mut path.points,
                    terminals: path.terminals,
                    movable: movable.contains(key),
                })
                .collect();
            separate(&mut tracks, &outlines, LANE);
        }
        WorldCache {
            stamp: Some(stamp),
            blocks,
            paths,
        }
    }
}

#[test]
fn local_leg_avoids_a_module_without_diagonals() {
    let obstacle = Rect {
        a: p(30., -10.),
        b: p(70., 30.),
    };
    let points = leg(p(0., 0.), p(100., 0.), 0., &[obstacle]);
    assert!(points.windows(2).all(
        |s| (s[0].x == s[1].x || s[0].y == s[1].y) && !obstacle.intersects_segment(s[0], s[1])
    ));
}

#[test]
fn outer_rail_reaches_beyond_the_nearest_candidates() {
    let mut blocks = vec![Rect {
        a: p(35., 42.),
        b: p(70., 183.),
    }];
    blocks.extend((48..165).step_by(7).map(|y| Rect {
        a: p(95., f64::from(y)),
        b: p(195., f64::from(y + 5)),
    }));
    let terminals = Terminals {
        a: p(35., 50.),
        b: p(143., 165.),
        da: p(-1., 0.),
        db: p(0., 1.),
    };
    let points = route_points(terminals, 3., -0.5, &[], &blocks);
    assert!(valid_path(&points, terminals, blocks.into_iter()));
}

#[test]
fn narrow_gap_uses_a_shorter_stub_before_showing_a_blocked_trace() {
    let outline = Rect {
        a: p(10., -5.),
        b: p(30., 20.),
    };
    let terminals = Terminals {
        a: p(0., 0.),
        b: p(0., 40.),
        da: p(1., 0.),
        db: p(1., 0.),
    };
    assert!(!valid_path(
        &route_points(terminals, 19., 0., &[], &[outline]),
        terminals,
        [outline].into_iter(),
    ));
    let (path, valid) = checked_route(terminals, 19., 0., &[], &[outline], &[outline]);
    assert!(valid);
    assert!(valid_path(&path, terminals, [outline].into_iter()));
}

#[test]
fn crossings_create_one_ordered_jump_and_parallel_routes_create_none() {
    let bounds = Rect {
        a: p(0., 0.),
        b: p(200., 200.),
    };
    let mut paths = vec![
        RearTrace {
            id: 1,
            ret: false,
            degraded: false,
            points: vec![p(10., 50.), p(100., 50.)],
        },
        RearTrace {
            id: 2,
            ret: false,
            degraded: false,
            points: vec![p(65., 10.), p(65., 100.)],
        },
    ];
    let marks = jumps(&paths, bounds);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].at, p(65., 50.));
    assert_eq!(marks[0].over, 1);
    assert!(marks[0].vertical);
    paths[1].points = vec![p(10., 54.), p(100., 54.)];
    assert!(jumps(&paths, bounds).is_empty());
}

impl App {
    pub(crate) fn detailed_route(&self, id: u32) -> Option<RouteKey> {
        let geometry = self.rear_geometry();
        let routes = geometry.paths.iter().filter(|path| path.id == id);
        if let Some(at) = self.cable_cursor {
            routes
                .min_by(|a, b| {
                    let d =
                        |route: &RearTrace| route.nearest(at, false).map_or(f64::INFINITY, |p| p.2);
                    d(a).total_cmp(&d(b))
                })
                .map(RearTrace::key)
        } else {
            routes.map(RearTrace::key).next()
        }
    }

    pub(crate) fn guide_hit(&self, key: RouteKey, at: P) -> Option<usize> {
        self.routes
            .get(&key)?
            .guides
            .iter()
            .enumerate()
            .find_map(|(i, &([x, y], _))| {
                let mark = self.camera.screen(p(x, y));
                ((mark.x - at.x).abs() <= 7. && (mark.y - at.y).abs() <= 7.).then_some(i)
            })
    }

    pub(crate) fn label_fraction(&self, path: &RearTrace) -> f64 {
        self.route_draft(path.key())
            .or_else(|| self.routes.get(&path.key()))
            .and_then(|route| route.label)
            .unwrap_or(0.55)
    }

    pub(crate) fn route_draft(
        &self,
        key: RouteKey,
    ) -> Option<&wirebay::document::project::RouteDrawing> {
        match &self.drag {
            Some(
                super::Drag::Guide {
                    key: active, draft, ..
                }
                | super::Drag::CableLabel { key: active, draft },
            ) if *active == key => Some(draft),
            _ => None,
        }
    }

    pub(super) fn gesture_on_drawing(&mut self, at: P, on_axis: bool) -> bool {
        if self.view != super::View::Rear {
            return false;
        }
        let super::Selection::Cable(id) = self.sel else {
            return false;
        };
        let geometry = self.rear_geometry();
        for path in geometry.paths.iter().filter(|path| path.id == id) {
            let key = path.key();
            let draft = self.routes.get(&key).cloned().unwrap_or_default();
            if let Some(index) = self.guide_hit(key, at) {
                self.drag = Some(super::Drag::Guide {
                    key,
                    index,
                    draft,
                    on_axis,
                });
                return true;
            }
            let (_, run) = super::on_path(&path.points, 0., false);
            let (mark, _) = super::on_path(&path.points, run * self.label_fraction(path), false);
            if !on_axis && (mark.x - at.x).abs() < 15. && (mark.y - at.y).abs() < 8. {
                self.drag = Some(super::Drag::CableLabel { key, draft });
                return true;
            }
        }
        false
    }

    pub(crate) fn edit_route_action(&mut self, action: crate::commands::Command) {
        use crate::commands::Command::*;
        let ids = self.selected_ids();
        if ids.len() != 1 {
            return;
        }
        let id = *ids.first().unwrap();
        let Some(key) = self.detailed_route(id) else {
            return;
        };
        let mut drawing = self.routes.get(&key).cloned().unwrap_or_default();
        match action {
            AddCableGuide => {
                let geometry = self.rear_geometry();
                let Some(path) = geometry.paths.iter().find(|p| p.key() == key) else {
                    return;
                };
                let cursor = self.cable_cursor.unwrap_or_else(|| {
                    let (_, run) = super::on_path(&path.points, 0., false);
                    super::on_path(&path.points, run * 0.6, false).0
                });
                let Some((at, vertical, _)) = path.nearest(cursor, false) else {
                    return;
                };
                if drawing.guides.len() >= wirebay::document::project::MAX_ROUTE_GUIDES {
                    self.status = "Limite de poignées atteinte".into();
                    return;
                }
                let pos = self.camera.world(at).snap();
                let index = drawing
                    .guides
                    .iter()
                    .position(|&([x, y], _)| {
                        let before = self.camera.screen(p(x, y));
                        path_fraction(&path.points, before) > path_fraction(&path.points, at)
                    })
                    .unwrap_or(drawing.guides.len());
                drawing.guides.insert(index, ([pos.x, pos.y], vertical));
                self.status = "Poignée ajoutée / Glisser en X–Y / Maj : sur un axe".into();
            }
            RemoveCableGuide => {
                if let Some(i) = self.cable_cursor.and_then(|at| self.guide_hit(key, at)) {
                    drawing.guides.remove(i);
                }
            }
            ResetCableDrawing => {
                drawing = Default::default();
                self.rear_world.get_mut().paths.remove(&key);
                self.invalidate_rear_paths();
                self.status = "Tracé automatique recalculé".into();
            }
            _ => return,
        };
        let value = (drawing != Default::default()).then_some(drawing);
        self.edit_drawing(key, value);
    }
}

pub(super) fn path_fraction(path: &[P], at: P) -> f64 {
    let (mut closest, mut nearest, mut total) = (f64::INFINITY, 0., 0.);
    for pair in path.windows(2) {
        let delta = pair[1] - pair[0];
        let length = delta.x.hypot(delta.y);
        if length == 0. {
            continue;
        }
        let point = at - pair[0];
        let fraction = ((point.x * delta.x + point.y * delta.y) / (length * length)).clamp(0., 1.);
        let away = point - delta * fraction;
        let distance = away.x * away.x + away.y * away.y;
        if distance < closest {
            closest = distance;
            nearest = total + fraction * length;
        }
        total += length;
    }
    if total > 0. {
        (nearest / total).clamp(0.05, 0.95)
    } else {
        0.5
    }
}

#[test]
fn route_guide_label_and_rack_roundtrip_without_changing_cables() {
    use crate::{
        app::Selection,
        commands::Command,
        document::{project::Project, Document, End},
    };
    let mut doc = Document::empty();
    let a = doc.install_patchbay(4).unwrap();
    let b = doc.install_patchbay(4).unwrap();
    let id = doc
        .connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
        .unwrap();
    let mut app = App::with_document(1024, 600, doc);
    app.set_units(BTreeSet::from([a, b]));
    app.execute(Command::CreateFrame);
    app.toggle_relation((a, b));
    app.sel = Selection::Cable(id);
    app.execute(Command::AddCableGuide);
    let mut drawing = app.routes[&(id, false)].clone();
    assert_eq!(drawing.guides.len(), 1);
    drawing.label = Some(0.7);
    app.edit_drawing((id, false), Some(drawing.clone()));
    let file = std::env::temp_dir().join(format!("wirebay-gui-route-{}.json", std::process::id()));
    app.project().save(&file, true).unwrap();
    let project = Project::load(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(project.document.cables, app.doc.cables);
    assert_eq!(project.layout.frames, app.frames);
    assert_eq!(project.layout.routes, app.routes);
    app.delete();
    assert!(app.routes.is_empty());
    assert!(app.doc.cables.is_empty());
    app.undo(false);
    assert_eq!(app.routes[&(id, false)], drawing);
    app.toggle_relation((a, b));
    app.sel = Selection::Cable(id);
    app.execute(Command::ResetCableDrawing);
    assert!(app.routes.is_empty());
    app.undo(false);
    assert_eq!(app.routes[&(id, false)], drawing);
    app.undo(true);
    assert!(app.routes.is_empty());
}

#[cfg(test)]
#[path = "rear_geometry_bench.rs"]
mod bench;

#[test]
fn camera_edits_and_a_cancelled_obstacle_drag_keep_valid_paths() {
    use crate::{
        app::View,
        document::{Document, End},
    };
    let mut doc = Document::empty();
    let left = doc.install_patchbay(4).unwrap();
    let right = doc.install_patchbay(4).unwrap();
    let obstacle = doc.install_patchbay(4).unwrap();
    let cable = doc
        .connect(
            End::new(left, "rear-top-2"),
            End::new(right, "rear-bottom-2"),
        )
        .unwrap();
    let mut app = App::with_document(1024, 600, doc);
    for (id, pos) in [
        (left, p(0., 0.)),
        (right, p(500., 180.)),
        (obstacle, p(100., 520.)),
    ] {
        app.layout.blocks.get_mut(&id).unwrap().pos = pos;
    }
    app.activate(View::Rear);
    app.overview();
    app.toggle_relation((left, right));
    app.rear_geometry();
    let key = (cable, false);
    let initial = app.rear_world.borrow().paths[&key].points.clone();
    assert!(app.rear_world.borrow().paths[&key].valid);
    let stamp = app.rear_world.borrow().stamp;
    let at = app.camera.screen(p(50., 50.));
    app.camera.scale(at, app.camera.zoom * 1.2);
    app.rear_geometry();
    assert_eq!(app.rear_world.borrow().stamp, stamp);
    let old = app.layout.blocks[&obstacle].pos;
    app.begin_block_move(crate::app::Drag::Block {
        unit: obstacle,
        origin: old,
        offset: p(40., 40.),
    });
    app.layout.blocks.get_mut(&obstacle).unwrap().pos = p(238., 32.);
    app.rear_geometry();
    assert_ne!(app.rear_world.borrow().paths[&key].points, initial);
    app.abort_pointer_gesture();
    assert_eq!(app.layout.blocks[&obstacle].pos, old);
    app.rear_geometry();
    assert_eq!(app.rear_world.borrow().paths[&key].points, initial);
    app.layout.blocks.get_mut(&right).unwrap().pos.x += 8.;
    app.rear_geometry();
    let moved = app.rear_world.borrow();
    assert!(moved.paths[&key].valid);
    assert_eq!(moved.paths[&key].points[0], initial[0]);
    assert_ne!(moved.paths[&key].points.last(), initial.last());
    drop(moved);

    let block = &app.layout.blocks[&obstacle];
    let blocked = block.pos + block.size * 0.5;
    app.drag = Some(super::Drag::Guide {
        key,
        index: 0,
        draft: wirebay::document::project::RouteDrawing {
            guides: vec![([blocked.x, blocked.y], true)],
            label: None,
        },
        on_axis: false,
    });
    app.invalidate_rear_paths();
    assert!(app.invalid_rear_drawing(key));
    app.release();
    assert!(app.routes.is_empty());
    assert!(app.doc.cables.contains_key(&cable));
    assert!(!app.invalid_rear_drawing(key));
}
