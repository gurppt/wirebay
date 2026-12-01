use crate::document::Cable;
use crate::document::{Document, End, Role, BAYS};
use crate::instance::UnitId;
use crate::paths;
use crate::selection::Rect;
use std::collections::{BTreeMap, BTreeSet};

pub const GLYPH: f64 = 6.;
pub const REAR_BAY_HEIGHT: f64 = 148.;
const CABLE_PITCH: f64 = 7.;
const CORRIDOR_GAP: f64 = 28.;
const FAN_GROUP_GAP: usize = 3;
const BUNDLE_GAP: f64 = 84.;
pub const SIDEBAR: i32 = 174;
pub const HEADER: i32 = 62;
pub const FOOT: i32 = 26;
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct P {
    pub x: f64,
    pub y: f64,
}
pub fn p(x: f64, y: f64) -> P {
    P { x, y }
}
impl P {
    pub fn snap(self) -> Self {
        p((self.x / 8.).round() * 8., (self.y / 8.).round() * 8.)
    }
}
impl std::ops::Add for P {
    type Output = P;
    fn add(self, b: P) -> P {
        p(self.x + b.x, self.y + b.y)
    }
}
impl std::ops::Sub for P {
    type Output = P;
    fn sub(self, b: P) -> P {
        p(self.x - b.x, self.y - b.y)
    }
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub origin: P,
    pub zoom: f64,
}
impl Camera {
    pub fn screen(&self, w: P) -> P {
        p(
            f64::from(SIDEBAR) + (w.x - self.origin.x) * self.zoom,
            f64::from(HEADER) + (w.y - self.origin.y) * self.zoom,
        )
    }
    pub fn world(&self, s: P) -> P {
        p(
            (s.x - f64::from(SIDEBAR)) / self.zoom + self.origin.x,
            (s.y - f64::from(HEADER)) / self.zoom + self.origin.y,
        )
    }
    pub fn scale(&mut self, anchor: P, z: f64) {
        let before = self.world(anchor);
        self.zoom = z.clamp(0.06, 3.);
        self.origin = self.origin + (before - self.world(anchor));
    }
}
pub struct Pin {
    pub end: End,
    pub offset: P,
    pub far_side: bool,
    pub slot: usize,
    pub count: usize,
}
pub struct Block {
    pub pos: P,
    pub size: P,
    pub pins: Vec<Pin>,
    pub horizontal: bool,
}
impl Block {
    fn new(doc: &Document, u: UnitId, pos: P, horizontal: bool) -> Self {
        let bay = u.is_bay();
        let dev = doc.device(u);
        let visible = || dev.sockets.iter().filter(|s| !s.id.starts_with("front-"));
        // Far side means bottom in rack orientation, right when a bay is rotated.
        let far = |s: &crate::document::Socket| {
            if bay {
                s.id.starts_with("rear-bottom-")
            } else {
                s.role == Role::Input
            }
        };
        let mut totals = [0_usize; 2];
        for s in visible() {
            totals[far(s) as usize] += 1;
        }
        let mut pitch = [24_f64; 2];
        for s in visible() {
            let row = far(s) as usize;
            pitch[row] = pitch[row].max(s.label.len() as f64 * GLYPH + 12.);
        }
        let title = if bay {
            format!("{u} / S-PATCH PLUS")
        } else {
            doc.name(u).to_uppercase()
        };
        let width = (title.len() as f64 * GLYPH + 24.).max(
            (0..2)
                .map(|row| totals[row] as f64 * pitch[row] + 16.)
                .fold(0., f64::max),
        );
        let size = if horizontal {
            p(width, if bay { REAR_BAY_HEIGHT } else { 80. })
        } else {
            let heading = (title.len() as f64 * GLYPH + 24.).max(20. * GLYPH + 24.);
            p(
                heading.max(pitch.iter().sum::<f64>() + 16.),
                64. + 16. * totals.into_iter().max().unwrap_or(0) as f64,
            )
        };
        let mut rows = [0; 2];
        let mut pins = Vec::new();
        for s in visible() {
            let side = far(s);
            let row = side as usize;
            let slot = rows[row];
            rows[row] += 1;
            let count = totals[row];
            let step = (size.x - 16.) / count.max(1) as f64;
            let offset = if horizontal {
                p(
                    8. + (slot as f64 + 0.5) * step,
                    if side { size.y } else { 0. },
                )
            } else {
                p(if side { size.x } else { 0. }, 52. + 16. * slot as f64)
            };
            pins.push(Pin {
                end: End::new(u, &s.id),
                offset,
                far_side: side,
                slot,
                count,
            });
        }
        Self {
            pos,
            size,
            pins,
            horizontal,
        }
    }
}
pub type Pair = (UnitId, UnitId);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteLeg {
    Main,
    Return,
}

#[derive(Clone, Default, PartialEq)]
pub struct Waypoints {
    pub main: Vec<P>,
    pub return_leg: Vec<P>,
}

impl Waypoints {
    pub fn points(&self, leg: RouteLeg) -> &[P] {
        match leg {
            RouteLeg::Main => &self.main,
            RouteLeg::Return => &self.return_leg,
        }
    }

    pub fn points_mut(&mut self, leg: RouteLeg) -> &mut Vec<P> {
        match leg {
            RouteLeg::Main => &mut self.main,
            RouteLeg::Return => &mut self.return_leg,
        }
    }

    pub fn handles(&self) -> impl Iterator<Item = (RouteLeg, usize, P)> + '_ {
        [RouteLeg::Main, RouteLeg::Return]
            .into_iter()
            .flat_map(|leg| {
                self.points(leg)
                    .iter()
                    .copied()
                    .enumerate()
                    .map(move |(index, point)| (leg, index, point))
            })
    }
}
pub fn pair(c: &Cable) -> Pair {
    if c.a.unit <= c.b.unit {
        (c.a.unit, c.b.unit)
    } else {
        (c.b.unit, c.a.unit)
    }
}
#[derive(Clone)]
pub struct Bundle {
    pub key: Pair,
    pub count: usize,
    pub path: Vec<P>,
}
impl Bundle {
    pub fn caption(&self) -> P {
        let n = self.path.len();
        self.path[if self.key.0.is_bay() {
            n * 7 / 8
        } else {
            n / 8
        }]
    }
}
pub struct Layout {
    pub blocks: BTreeMap<UnitId, Block>,
    corridor_lanes: BTreeMap<u32, f64>,
    fan_clearances: BTreeMap<(u32, UnitId), f64>,
    pub conflicts: BTreeSet<u32>,
    pub routes: BTreeMap<u32, Vec<P>>,
    pub branches: BTreeMap<u32, Vec<P>>,
    pub bundles: Vec<Bundle>,
    pub lanes: BTreeMap<u32, f64>,
    pub waypoints: BTreeMap<u32, Waypoints>,
}
impl Layout {
    pub fn studio(doc: &Document) -> Self {
        let mut blocks = BTreeMap::new();
        for (u, y) in BAYS.into_iter().zip([384., 1312., 2016.]) {
            blocks.insert(u.into(), Block::new(doc, u.into(), p(0., y), true));
        }
        for (i, u) in [
            "PRE73",
            "5050",
            "231SP",
            "MICROVERB",
            "112MK2",
            "SVP01",
            "DL241",
            "DPR404",
            "3630",
            "DPR504",
            "UMC1820",
            "OCTOPRE",
            "CR1604",
        ]
        .into_iter()
        .enumerate()
        {
            blocks.insert(
                u.into(),
                Block::new(doc, u.into(), p(1512., 192. * i as f64), true),
            );
        }
        for u in doc.units().filter(|u| u.serial != 0) {
            Self::place_hardware(&mut blocks, doc, u);
        }
        let mut l = Self {
            blocks,
            lanes: BTreeMap::new(),
            routes: BTreeMap::new(),
            branches: BTreeMap::new(),
            conflicts: BTreeSet::new(),
            corridor_lanes: BTreeMap::new(),
            fan_clearances: BTreeMap::new(),
            bundles: Vec::new(),
            waypoints: BTreeMap::new(),
        };
        l.refresh(doc, doc.cables.keys().copied());
        l
    }
    pub fn append_hardware(&mut self, doc: &Document, u: UnitId) {
        Self::place_hardware(&mut self.blocks, doc, u);
        for &id in doc.cables.keys() {
            self.check_obstacles(id);
        }
    }
    fn place_hardware(blocks: &mut BTreeMap<UnitId, Block>, doc: &Document, u: UnitId) {
        let bottom = blocks
            .values()
            .map(|b| b.pos.y + b.size.y)
            .fold(0., f64::max);
        blocks.insert(u, Block::new(doc, u, p(1512., bottom + 112.).snap(), true));
    }
    pub fn refresh(&mut self, doc: &Document, ids: impl IntoIterator<Item = u32>) {
        let changed: Vec<_> = ids.into_iter().collect();
        for id in changed {
            if !doc.cables.contains_key(&id) {
                self.routes.remove(&id);
                self.branches.remove(&id);
                self.conflicts.remove(&id);
                self.lanes.remove(&id);
                self.waypoints.remove(&id);
            }
        }
        self.allocate_corridors(doc);
        let original: BTreeMap<_, _> = doc
            .cables
            .keys()
            .map(|&id| (id, self.compute_corners(doc, id)))
            .collect();
        let mut separated = original.clone();
        crate::nudging::separate(&mut separated, &self.blocks);
        for (&id, corners) in &separated {
            let candidate = paths::rounded(corners);
            let route = if self.obstructed(&candidate) {
                paths::rounded(&original[&id])
            } else {
                candidate
            };
            self.routes.insert(id, route);
            self.refresh_branch(doc, id);
            self.check_obstacles(id);
        }
        self.bundles = self.build_bundles(doc);
    }

    fn allocate_corridors(&mut self, doc: &Document) {
        struct Group {
            ids: Vec<u32>,
            low: f64,
            high: f64,
            band: usize,
        }
        let mut pairs = BTreeMap::<Pair, Vec<u32>>::new();
        for (&id, cable) in &doc.cables {
            pairs.entry(pair(cable)).or_default().push(id);
        }
        let mut groups: Vec<Group> = pairs
            .into_values()
            .map(|mut ids| {
                ids.sort_by(|a, b| {
                    let center = |id: u32| {
                        let cable = &doc.cables[&id];
                        (self.anchor(&cable.a).x + self.anchor(&cable.b).x) * 0.5
                    };
                    center(*a).total_cmp(&center(*b)).then(a.cmp(b))
                });
                let (low, high) =
                    ids.iter()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), id| {
                            let cable = &doc.cables[id];
                            let ay = self.anchor(&cable.a).y;
                            let by = self.anchor(&cable.b).y;
                            (low.min(ay.min(by) - 24.), high.max(ay.max(by) + 24.))
                        });
                Group {
                    ids,
                    low,
                    high,
                    band: 0,
                }
            })
            .collect();
        groups.sort_by(|a, b| {
            a.low
                .total_cmp(&b.low)
                .then_with(|| a.high.total_cmp(&b.high))
        });

        let mut band_ends = Vec::<f64>::new();
        let mut band_widths = Vec::<f64>::new();
        for group in &mut groups {
            let band = band_ends
                .iter()
                .position(|end| *end + CORRIDOR_GAP < group.low)
                .unwrap_or_else(|| {
                    band_ends.push(f64::NEG_INFINITY);
                    band_widths.push(0.);
                    band_ends.len() - 1
                });
            group.band = band;
            band_ends[band] = group.high;
            band_widths[band] = band_widths[band].max(group.ids.len() as f64 * CABLE_PITCH);
        }
        let passage = self
            .blocks
            .iter()
            .filter(|(u, _)| u.is_bay())
            .map(|(_, block)| block.pos.x + block.size.x)
            .fold(0., f64::max)
            + 48.;
        let mut offsets = Vec::with_capacity(band_widths.len());
        let mut cursor = passage;
        for width in band_widths {
            offsets.push(cursor);
            cursor += width + CORRIDOR_GAP;
        }
        self.corridor_lanes.clear();
        for group in groups {
            let start = offsets[group.band];
            for (rank, id) in group.ids.into_iter().enumerate() {
                self.corridor_lanes
                    .insert(id, start + (rank as f64 + 0.5) * CABLE_PITCH);
            }
        }
        self.allocate_fans(doc);
    }

    fn allocate_fans(&mut self, doc: &Document) {
        let mut by_side = BTreeMap::<(UnitId, bool), BTreeMap<UnitId, Vec<(usize, u32)>>>::new();
        for (&id, cable) in &doc.cables {
            for (end, peer) in [(&cable.a, cable.b.unit), (&cable.b, cable.a.unit)] {
                let block = &self.blocks[&end.unit];
                let pin = block.pins.iter().find(|pin| pin.end == *end).unwrap();
                by_side
                    .entry((end.unit, pin.far_side))
                    .or_default()
                    .entry(peer)
                    .or_default()
                    .push((pin.slot, id));
            }
        }
        self.fan_clearances.clear();
        for ((unit, _), peers) in by_side {
            let mut peers: Vec<_> = peers.into_iter().collect();
            peers.sort_by(|(a, _), (b, _)| self.blocks[a].pos.y.total_cmp(&self.blocks[b].pos.y));
            let mut rank = 0;
            for (_, mut cables) in peers {
                rank += FAN_GROUP_GAP;
                cables.sort();
                for (_, id) in cables {
                    self.fan_clearances
                        .insert((id, unit), 24. + rank as f64 * CABLE_PITCH);
                    rank += 1;
                }
            }
        }
    }
    pub fn rebuild_device(&mut self, doc: &Document, u: UnitId) {
        let old = &self.blocks[&u];
        self.blocks
            .insert(u, Block::new(doc, u, old.pos, old.horizontal));
        self.refresh_unit(doc, u);
    }
    pub fn refresh_unit(&mut self, doc: &Document, u: UnitId) {
        let attached: Vec<_> = doc
            .cables
            .iter()
            .filter(|(_, cable)| cable.ends().any(|end| end.unit == u))
            .map(|(&id, _)| id)
            .collect();
        for id in attached {
            self.refresh_route(doc, id);
        }
        self.bundles = self.build_bundles(doc);
        for (&id, c) in &doc.cables {
            if !c.ends().any(|end| end.unit == u) {
                self.check_obstacles(id);
            }
        }
    }
    fn check_obstacles(&mut self, id: u32) {
        let path = &self.routes[&id];
        let obstructed = self.obstructed(path)
            || self
                .branches
                .get(&id)
                .is_some_and(|branch| self.obstructed(branch));
        if obstructed {
            self.conflicts.insert(id);
        } else {
            self.conflicts.remove(&id);
        }
    }
    fn obstructed(&self, path: &[P]) -> bool {
        self.blocks.values().any(|b| {
            Rect {
                a: b.pos + p(1., 1.),
                b: b.pos + b.size - p(1., 1.),
            }
            .intersects(path)
        })
    }
    pub fn refresh_route(&mut self, doc: &Document, id: u32) {
        let r = self.compute_route(doc, id);
        self.routes.insert(id, r);
        self.refresh_branch(doc, id);
        self.check_obstacles(id);
    }
    pub fn refresh_waypoints(&mut self, doc: &Document, id: u32, leg: RouteLeg) {
        match leg {
            RouteLeg::Main => {
                self.routes.insert(id, self.compute_route(doc, id));
            }
            RouteLeg::Return => self.refresh_branch(doc, id),
        }
        self.check_obstacles(id);
    }
    pub fn cable_paths(&self, id: u32) -> impl Iterator<Item = (RouteLeg, &[P])> + '_ {
        std::iter::once((RouteLeg::Main, self.routes[&id].as_slice())).chain(
            self.branches
                .get(&id)
                .map(|path| (RouteLeg::Return, path.as_slice())),
        )
    }

    fn refresh_branch(&mut self, doc: &Document, id: u32) {
        if let Some(y) = &doc.cables[&id].insert_y {
            let cable = &doc.cables[&id];
            self.branches.insert(
                id,
                self.route_between(id, RouteLeg::Return, &y.return_end, &cable.a),
            );
        } else {
            self.branches.remove(&id);
        }
    }
    pub fn rotate(&mut self, doc: &Document, u: UnitId) {
        let old = &self.blocks[&u];
        let mut rotated = Block::new(doc, u, old.pos, !old.horizontal);
        let delta = old.size - rotated.size;
        rotated.pos = (old.pos + p(delta.x / 2., delta.y / 2.)).snap();
        self.blocks.insert(u, rotated);
        self.refresh_unit(doc, u);
    }
    pub fn anchor(&self, e: &End) -> P {
        let b = &self.blocks[&e.unit];
        b.pos + b.pins.iter().find(|pin| pin.end == *e).unwrap().offset
    }
    pub fn lane(&self, d: &Document, id: u32) -> f64 {
        let c = &d.cables[&id];
        self.cable_lane(id, &c.a, &c.b)
    }
    fn cable_lane(&self, id: u32, start: &End, finish: &End) -> f64 {
        if let Some(&lane) = self.lanes.get(&id) {
            return lane;
        }
        let a = &self.blocks[&start.unit];
        let b = &self.blocks[&finish.unit];
        let (left, right) = if a.pos.x <= b.pos.x { (a, b) } else { (b, a) };
        let lo = left.pos.x + left.size.x;
        let hi = right.pos.x;
        if hi - lo < 48. {
            return lo.max(right.pos.x + right.size.x) + 40. + (id % 23) as f64 * 5.;
        }
        self.corridor_lanes
            .get(&id)
            .copied()
            .unwrap_or(lo + 24. + (id % 23) as f64 * CABLE_PITCH)
            .clamp(lo + 24., hi - 24.)
    }
    fn compute_route(&self, d: &Document, id: u32) -> Vec<P> {
        paths::rounded(&self.compute_corners(d, id))
    }
    fn compute_corners(&self, d: &Document, id: u32) -> Vec<P> {
        let c = &d.cables[&id];
        self.route_corners(id, RouteLeg::Main, &c.a, &c.b)
    }
    pub fn route_between(&self, id: u32, leg: RouteLeg, start: &End, finish: &End) -> Vec<P> {
        paths::rounded(&self.route_corners(id, leg, start, finish))
    }
    fn route_corners(&self, id: u32, leg: RouteLeg, start: &End, finish: &End) -> Vec<P> {
        let lane = self.cable_lane(id, start, finish);
        let escape = |e: &End| {
            let block = &self.blocks[&e.unit];
            let pin = block.pins.iter().find(|pin| pin.end == *e).unwrap();
            let at = block.pos + pin.offset;
            let sign = if pin.far_side { 1. } else { -1. };
            let clearance = self
                .fan_clearances
                .get(&(id, e.unit))
                .copied()
                .unwrap_or(24. + pin.slot as f64 * CABLE_PITCH);
            if block.horizontal {
                let bend = at + p(0., sign * clearance);
                return [at, bend, bend];
            }
            let stub = at + p(sign * clearance, 0.);
            let edge = if (lane - at.x) * sign >= 0. {
                stub
            } else {
                p(stub.x, block.pos.y - clearance)
            };
            [at, stub, edge]
        };
        let [a, sa, ea] = escape(start);
        let [b, sb, eb] = escape(finish);
        let mut corners = vec![a, sa, ea];
        for &waypoint in self
            .waypoints
            .get(&id)
            .map_or(&[][..], |points| points.points(leg))
        {
            let previous = *corners.last().unwrap();
            corners.push(p(waypoint.x, previous.y));
            corners.push(waypoint);
        }
        let previous = *corners.last().unwrap();
        corners.extend([p(lane, previous.y), p(lane, eb.y), eb, sb, b]);
        self.avoid_obstacles(corners, start.unit, finish.unit)
    }

    fn avoid_obstacles(&self, mut path: Vec<P>, start: UnitId, finish: UnitId) -> Vec<P> {
        const CLEARANCE: f64 = 16.;
        for (&unit, block) in &self.blocks {
            if unit == start || unit == finish {
                continue;
            }
            let low = block.pos - p(CLEARANCE, CLEARANCE);
            let high = block.pos + block.size + p(CLEARANCE, CLEARANCE);
            let mut detoured = vec![path[0]];
            for segment in path.windows(2) {
                let [a, b] = [segment[0], segment[1]];
                if (a.y - b.y).abs() < f64::EPSILON
                    && a.y > low.y
                    && a.y < high.y
                    && a.x.min(b.x) < high.x
                    && a.x.max(b.x) > low.x
                {
                    let forward = b.x >= a.x;
                    let (before, after) = if forward {
                        (low.x, high.x)
                    } else {
                        (high.x, low.x)
                    };
                    let detour = if (a.y - low.y).abs() <= (high.y - a.y).abs() {
                        low.y
                    } else {
                        high.y
                    };
                    detoured.extend([
                        p(before, a.y),
                        p(before, detour),
                        p(after, detour),
                        p(after, a.y),
                    ]);
                } else if (a.x - b.x).abs() < f64::EPSILON
                    && a.x > low.x
                    && a.x < high.x
                    && a.y.min(b.y) < high.y
                    && a.y.max(b.y) > low.y
                {
                    let forward = b.y >= a.y;
                    let (before, after) = if forward {
                        (low.y, high.y)
                    } else {
                        (high.y, low.y)
                    };
                    let detour = if (a.x - low.x).abs() <= (high.x - a.x).abs() {
                        low.x
                    } else {
                        high.x
                    };
                    detoured.extend([
                        p(a.x, before),
                        p(detour, before),
                        p(detour, after),
                        p(a.x, after),
                    ]);
                }
                detoured.push(b);
            }
            path = detoured;
        }
        path
    }

    pub fn corridor_ids(&self, doc: &Document, id: u32) -> Vec<u32> {
        let key = pair(&doc.cables[&id]);
        doc.cables
            .iter()
            .filter_map(|(&other, cable)| (pair(cable) == key).then_some(other))
            .collect()
    }

    pub fn corridor_handle(&self, doc: &Document, id: u32) -> P {
        let ids = self.corridor_ids(doc, id);
        let x = ids.iter().map(|id| self.lane(doc, *id)).sum::<f64>() / ids.len() as f64;
        let route = &self.routes[&id];
        route
            .iter()
            .copied()
            .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            .unwrap_or(route[route.len() / 2])
    }
    fn build_bundles(&self, d: &Document) -> Vec<Bundle> {
        let mut groups = BTreeMap::<Pair, usize>::new();
        for c in d.cables.values() {
            *groups.entry(pair(c)).or_default() += 1;
        }
        let mut neighbors = BTreeMap::<UnitId, Vec<UnitId>>::new();
        for &(a, b) in groups.keys() {
            neighbors.entry(a).or_default().push(b);
            if a != b {
                neighbors.entry(b).or_default().push(a);
            }
        }
        for peers in neighbors.values_mut() {
            peers.sort_by(|a, b| self.blocks[a].pos.y.total_cmp(&self.blocks[b].pos.y));
        }
        let mut bundles: Vec<Bundle> = groups
            .into_iter()
            .map(|(key, count)| {
                let end = |u: UnitId, v: UnitId, right: bool| {
                    let block = &self.blocks[&u];
                    let peers = &neighbors[&u];
                    let rank = peers.iter().position(|p| *p == v).unwrap();
                    block.pos
                        + p(
                            if right { block.size.x } else { 0. },
                            block.size.y * (rank + 1) as f64 / (peers.len() + 1) as f64,
                        )
                };
                let (a, b) = key;
                let forward = self.blocks[&a].pos.x <= self.blocks[&b].pos.x;
                let start = end(a, b, forward);
                let finish = end(b, a, !forward);
                let path = if a != b && self.blocks[&a].pos.x == self.blocks[&b].pos.x {
                    let start = end(a, b, true);
                    let finish = end(b, a, true);
                    let lane = start.x.max(finish.x) + 80.;
                    paths::rounded(&[start, p(lane, start.y), p(lane, finish.y), finish])
                } else if a == b {
                    paths::rounded(&[
                        start,
                        start + p(40., 0.),
                        start + p(40., -90.),
                        finish + p(-40., -90.),
                        finish + p(-40., 0.),
                        finish,
                    ])
                } else {
                    paths::bundle_curve(start, finish)
                };
                Bundle { key, count, path }
            })
            .collect();
        bundles.sort_by(|x, y| {
            x.path[16.min(x.path.len() - 1)]
                .y
                .total_cmp(&y.path[16.min(y.path.len() - 1)].y)
        });
        let mut previous = f64::NEG_INFINITY;
        for b in &mut bundles {
            if self.blocks[&b.key.0].pos.x == self.blocks[&b.key.1].pos.x {
                continue;
            }
            let start = b.path[0];
            let end = *b.path.last().unwrap();
            let y = ((start.y + end.y) / 2.).max(previous + BUNDLE_GAP);
            previous = y;
            let mid = p((start.x + end.x) / 2., y);
            b.path = paths::bundle_curve(start, mid);
            b.path
                .extend(paths::bundle_curve(mid, end).into_iter().skip(1));
        }
        bundles
    }
    pub fn fit(&self, doc: &Document, c: &mut Camera, width: i32, height: i32) {
        let mut lo = p(f64::INFINITY, f64::INFINITY);
        let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for b in self.blocks.values() {
            lo = p(lo.x.min(b.pos.x), lo.y.min(b.pos.y));
            let end = b.pos + b.size;
            hi = p(hi.x.max(end.x), hi.y.max(end.y));
        }
        for &id in doc.cables.keys() {
            for point in &self.routes[&id] {
                lo = p(lo.x.min(point.x), lo.y.min(point.y));
                hi = p(hi.x.max(point.x), hi.y.max(point.y));
            }
            if let Some(branch) = self.branches.get(&id) {
                for point in branch {
                    lo = p(lo.x.min(point.x), lo.y.min(point.y));
                    hi = p(hi.x.max(point.x), hi.y.max(point.y));
                }
            }
        }
        let w = f64::from((width - SIDEBAR - 24).max(1));
        let h = f64::from((height - HEADER - FOOT - 24).max(1));
        c.zoom = (w / (hi.x - lo.x)).min(h / (hi.y - lo.y)).clamp(0.06, 2.);
        c.origin = p(
            (lo.x + hi.x - w / c.zoom) / 2. - 12. / c.zoom,
            (lo.y + hi.y - h / c.zoom) / 2. - 12. / c.zoom,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_keeps_anchor() {
        let mut c = Camera {
            origin: p(-43., 55.),
            zoom: 0.73,
        };
        let s = p(417., 289.);
        let w = c.world(s);
        c.scale(s, 1.3);
        let e = c.screen(w) - s;
        assert!(e.x.abs() + e.y.abs() < 1e-8);
    }
    #[test]
    fn studio_routes_leave_the_modules_clear() {
        let d = Document::studio();
        let l = Layout::studio(&d);
        for (&u, b) in &l.blocks {
            assert!(b.horizontal);
            for pin in &b.pins {
                let s = d.socket(&pin.end).unwrap();
                let bottom = if u.is_bay() {
                    s.id.starts_with("rear-bottom-")
                } else {
                    s.role == Role::Input
                };
                assert_eq!(pin.offset.y, if bottom { b.size.y } else { 0. });
            }
        }
        for (&id, cable) in &d.cables {
            for &pt in &l.routes[&id] {
                for (u, b) in &l.blocks {
                    let q = pt - b.pos;
                    assert!(
                        !(q.x > 0.01
                            && q.y > 0.01
                            && q.x < b.size.x - 0.01
                            && q.y < b.size.y - 0.01),
                        "C{id} crosses {u}"
                    );
                }
            }
            let span = |cable: &Cable| {
                let a = l.anchor(&cable.a).y;
                let b = l.anchor(&cable.b).y;
                (a.min(b) - 24., a.max(b) + 24.)
            };
            let (low, high) = span(cable);
            for (&other, peer) in d.cables.range((id + 1)..) {
                let (peer_low, peer_high) = span(peer);
                if low <= peer_high && peer_low <= high {
                    assert!(
                        (l.lane(&d, id) - l.lane(&d, other)).abs() >= CABLE_PITCH - 0.1,
                        "C{id} and C{other} share an overlapping corridor"
                    );
                }
            }
        }
    }
    #[test]
    fn dense_console_draws_every_input_and_keeps_reference_intact() {
        let doc = Document::dense_console();
        let layout = Layout::studio(&doc);
        assert_eq!(doc.cables.len(), 116);
        assert!(layout.conflicts.is_empty(), "{:?}", layout.conflicts);
        assert_eq!(
            doc.device("CR1604")
                .sockets
                .iter()
                .filter(|s| s.role == Role::Input && doc.occupied(&End::new("CR1604", &s.id)))
                .count(),
            30
        );
        assert_eq!(
            doc.cables
                .values()
                .filter(|c| c.origin == crate::document::Origin::Stress)
                .count(),
            14
        );
        assert_eq!(Document::demo().cables.len(), 102);
        let tracks: std::collections::BTreeSet<_> = layout
            .corridor_lanes
            .values()
            .map(|lane| lane.round() as i32)
            .collect();
        assert!(
            tracks.len() < doc.cables.len(),
            "independent vertical spans should reuse a corridor"
        );
    }
    #[test]
    fn rotation_and_drag_preserve_links() {
        let d = Document::studio();
        let mut l = Layout::studio(&d);
        l.lanes.insert(1, 320.);
        for _ in 0..2 {
            let old = l.anchor(&d.cables[&1].a);
            l.rotate(&d, "PB-03".into());
            let route = &l.routes[&1];
            assert_ne!(old, route[0]);
            assert!(route.iter().any(|p| p.x == 320.));
            assert_eq!(*route.last().unwrap(), l.anchor(&d.cables[&1].b));
        }
    }

    #[test]
    fn narrow_passage_falls_back_without_panicking() {
        let d = Document::studio();
        let mut l = Layout::studio(&d);
        let bay: UnitId = "PB-02".into();
        let unit: UnitId = "DL241".into();
        let right = l.blocks[&bay].pos.x + l.blocks[&bay].size.x;
        l.blocks.get_mut(&unit).unwrap().pos.x = right + 44.;
        l.refresh_unit(&d, unit);
        for (&id, cable) in &d.cables {
            if cable.a.unit == unit || cable.b.unit == unit {
                assert!(l.lane(&d, id).is_finite());
                assert!(!l.routes[&id].iter().any(|point| !point.x.is_finite()));
            }
        }
    }

    #[test]
    fn released_module_gets_a_local_route_around_it() {
        let d = Document::studio();
        let mut l = Layout::studio(&d);
        let unit: UnitId = "DL241".into();
        let id = 1;
        let crossing = l.routes[&id][l.routes[&id].len() / 2];
        let size = l.blocks[&unit].size;
        l.blocks.get_mut(&unit).unwrap().pos = crossing - p(size.x / 2., size.y / 2.);
        l.refresh(&d, d.cables.keys().copied());
        assert!(!l.conflicts.contains(&id));
    }
}
