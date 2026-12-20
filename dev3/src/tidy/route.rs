use super::{
    Relation, Span,
    edges::{Borders, Edge},
};
use crate::{
    cable::{Coord, SAMPLES},
    cords::Cords,
    draw::{Point, Rect},
    fanout,
    pane::Pane,
    split::Axis,
    trace::{Ink, Trace},
};

pub(super) struct Route {
    path: Vec<Coord>,
    tails: Vec<Vec<Coord>>,
    leader: Option<Coord>,
    pub badge: Coord,
}

impl Route {
    pub fn arrange(c: &Cords, i: usize, groups: &[Relation]) -> Vec<Option<Self>> {
        let pane = &c.panes[i];
        let camera = &pane.camera;
        let scale = camera.scale();
        let layout = c.studio.layout(pane.side);
        let borders = Borders::new(c.studio, pane.side);
        let mut edges = Vec::new();
        let mut spans = Vec::new();
        for g in groups {
            let mut tails = Vec::new();
            let start = edges.len();
            let [a, b] = g.nodes.map(|d| layout.rect(d));
            for m in g.members.iter().filter(|m| m.span == Span::Across) {
                let (x, y) = c.split.unwrap().seam(c.view, m.seam);
                let p = (x as f64, y as f64);
                if !tails.contains(&p) {
                    tails.push(p);
                }
            }
            let local = g
                .members
                .iter()
                .any(|m| m.span == Span::Local || m.ends[0].device() != g.nodes[0]);
            if local {
                edges.push(borders.facing(a, b, &edges));
                edges.push(if a == b {
                    edges[start]
                } else {
                    borders.facing(b, a, &edges)
                });
            } else if !tails.is_empty() {
                let split = c.split.unwrap();
                let (x, y) = fanout::center(tails.iter().copied());
                let (dx, dy) = match split.axis {
                    Axis::Columns => (1 - 2 * i as i32, 0),
                    Axis::Rows => (0, 1 - 2 * i as i32),
                };
                let inset = if tails.len() > 1 { 36 } else { 0 };
                let end = (x.round() as i32 - dx * inset, y.round() as i32 - dy * inset);
                let (u, v) = camera.logical_pixel(end);
                edges.push(borders.facing(a, Rect::new(u, v, 0, 0), &edges));
                edges.push(Edge::seam(end, (-dx, -dy)));
                if tails.len() == 1 {
                    tails.clear();
                }
            }
            spans.push((start..edges.len(), tails, local));
        }
        let anchors: Vec<_> = edges
            .iter()
            .enumerate()
            .map(|(n, e)| e.anchor(&edges, n, camera))
            .collect();
        let devices: Vec<_> = borders.devices.iter().map(|&r| camera.project(r)).collect();
        let mut occupied: Vec<_> = layout.jacks().map(|(_, r)| camera.project(r)).collect();
        for &(x, y) in &anchors {
            occupied.push(Rect::new(
                x.round() as i32 - 7,
                y.round() as i32 - 7,
                14,
                14,
            ));
        }
        spans
            .into_iter()
            .zip(groups)
            .map(|((range, tails, local), group)| {
                if range.is_empty() {
                    return None;
                }
                let k = range.start;
                let (a, b) = (anchors[k], anchors[k + 1]);
                let (u, v) = (edges[k].normal, edges[k + 1].normal);
                let gap = (a.0 - b.0).hypot(a.1 - b.1);
                let control = |p: Coord, n: Point| {
                    let d = if u == v {
                        72. * scale
                    } else {
                        (gap * 0.47).min(146. * scale)
                    };
                    (p.0 + n.0 as f64 * d, p.1 + n.1 as f64 * d)
                };
                let curve = fanout::bezier(a, control(a, u), control(b, v), b);
                let path = if curve[1..SAMPLES - 1]
                    .iter()
                    .any(|&p| devices.iter().any(|r| inside(*r, p)))
                {
                    detour(a, b, &devices, scale).unwrap_or_else(|| curve.to_vec())
                } else {
                    curve.to_vec()
                };
                let count = group.members.len();
                let length = |w: &[Coord]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
                let half = path.windows(2).map(length).sum::<f64>() / 2.;
                let mut distance = 0.;
                let mid = path
                    .windows(2)
                    .position(|w| {
                        distance += length(w);
                        distance >= half
                    })
                    .unwrap_or(0);
                let clear = |p| {
                    let r = Trace::badge_rect(p, count);
                    pane.view.intersect(r) == r
                        && occupied.iter().all(|other| {
                            let overlap = r.intersect(*other);
                            overlap.w == 0 || overlap.h == 0
                        })
                };
                let center = path[mid];
                let fork = if local { center } else { b };
                let tails = tails
                    .into_iter()
                    .map(|p| detour(fork, p, &devices, scale).unwrap_or_else(|| vec![fork, p]))
                    .collect();
                let direct = (0..path.len())
                    .flat_map(|d| {
                        [
                            mid.checked_sub(d).and_then(|k| path.get(k)),
                            path.get(mid + d),
                        ]
                    })
                    .flatten()
                    .copied()
                    .find(|&p| clear(p));
                let badge = direct
                    .or_else(|| {
                        [26., -26., 38., -38.]
                            .into_iter()
                            .map(|d| {
                                if u.0 == 0 {
                                    (center.0 + d, center.1)
                                } else {
                                    (center.0, center.1 + d)
                                }
                            })
                            .find(|&p| clear(p))
                    })
                    .unwrap_or(center);
                occupied.push(Trace::badge_rect(badge, count));
                Some(Self {
                    badge,
                    path,
                    tails,
                    leader: direct.is_none().then_some(center),
                })
            })
            .collect()
    }

    pub fn trace(&self, out: &mut Trace, pane: &Pane, ink: Ink) {
        let scale = pane.camera.scale();
        for tail in &self.tails {
            out.path(pane.view, tail, scale, ink);
        }
        out.path(pane.view, &self.path, 1.78 * scale, ink);
        if let Some(p) = self.leader {
            out.path(pane.view, &[p, self.badge], 0.6, ink);
        }
    }
}

fn inside(r: Rect, p: Coord) -> bool {
    p.0 > r.x as f64 + 0.5
        && p.0 < r.right() as f64 - 0.5
        && p.1 > r.y as f64 + 0.5
        && p.1 < r.bottom() as f64 - 0.5
}

// Only when the direct cubic is obstructed: shortest visible chain via
// padded corners, then round the turns inside their clearance.
fn detour(a: Coord, b: Coord, devices: &[Rect], scale: f64) -> Option<Vec<Coord>> {
    let pad = 6. * scale;
    let mut points = vec![a, b];
    for r in devices {
        for x in [r.x as f64 - pad, r.right() as f64 + pad] {
            for y in [r.y as f64 - pad, r.bottom() as f64 + pad] {
                points.push((x, y));
            }
        }
    }
    let mut costs = vec![f64::INFINITY; points.len()];
    let mut prev = vec![0; points.len()];
    let mut done = vec![false; points.len()];
    costs[0] = 0.;
    loop {
        let i = (0..points.len())
            .filter(|&i| !done[i] && costs[i].is_finite())
            .min_by(|&i, &j| costs[i].total_cmp(&costs[j]))?;
        if i == 1 {
            break;
        }
        done[i] = true;
        let (x, y) = points[i];
        for (j, &(u, v)) in points.iter().enumerate() {
            let d = (u - x).hypot(v - y);
            if done[j] || costs[j] <= costs[i] + d {
                continue;
            }
            if devices.iter().any(|r| intersects(*r, (x, y), (u, v))) {
                continue;
            }
            prev[j] = i;
            costs[j] = costs[i] + d;
        }
    }
    let mut chain = vec![b];
    let mut i = 1;
    while i != 0 {
        i = prev[i];
        chain.push(points[i]);
    }
    chain.reverse();
    let mut path = vec![a];
    for w in chain.windows(3) {
        let p = w[1];
        let near = |q: Coord| {
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let t = (pad / dx.hypot(dy)).min(0.45);
            (p.0 + dx * t, p.1 + dy * t)
        };
        path.extend(
            fanout::bezier(near(w[0]), p, p, near(w[2]))
                .into_iter()
                .step_by(4),
        );
    }
    path.push(b);
    // Sample by distance for badge placement and bounded stroke boxes.
    let mut sampled = vec![a];
    for w in path.windows(2) {
        let (x, y) = w[0];
        let (dx, dy) = (w[1].0 - x, w[1].1 - y);
        let n = (dx.hypot(dy) / (6. * scale)).ceil().clamp(1., 256.) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            sampled.push((x + dx * t, y + dy * t));
        }
    }
    Some(sampled)
}

fn intersects(r: Rect, a: Coord, b: Coord) -> bool {
    let (mut lo, mut hi) = (0_f64, 1_f64);
    for (p, q, min, max) in [(a.0, b.0, r.x, r.right()), (a.1, b.1, r.y, r.bottom())] {
        let (min, max) = (min as f64 + 0.5, max as f64 - 0.5);
        if p == q {
            if p <= min || p >= max {
                return false;
            }
        } else {
            let (s, t) = ((min - p) / (q - p), (max - p) / (q - p));
            lo = lo.max(s.min(t));
            hi = hi.min(s.max(t));
        }
    }
    lo < hi
}

#[test]
fn rounded_detour_clears_the_intervening_face() {
    let obstacle = Rect::new(90, 20, 200, 80);
    let p = detour((0., 60.), (400., 50.), &[obstacle], 1.).unwrap();
    assert!(p.windows(2).all(|w| !intersects(obstacle, w[0], w[1])));
}
