use super::{Relation, Span};
use crate::{
    cable::{Coord, Path, SAMPLES},
    cords::Cords,
    draw::{Point, Rect},
    fanout,
    pane::Pane,
    split::Axis,
    trace::{Ink, Trace},
};

#[derive(Clone, Copy)]
struct Edge {
    rect: Rect,
    normal: Point,
    order: i32,
}

impl Edge {
    fn facing(rect: Rect, other: Rect) -> Self {
        let (x, y) = rect.center();
        let (u, v) = other.center();
        // Compare free space between borders. An exact corner tie is
        // vertical; adjacent wide racks thus keep their horizontal rails.
        let horizontal =
            2 * (u - x).abs() - rect.w - other.w > 2 * (v - y).abs() - rect.h - other.h;
        let (normal, order) = if horizontal {
            ((if u < x { -1 } else { 1 }, 0), v)
        } else {
            ((0, if v < y { -1 } else { 1 }), u)
        };
        Self {
            rect,
            normal,
            order,
        }
    }

    fn anchor(self, peers: &[Self], index: usize, scale: f64) -> (Coord, f64) {
        let mut rank = 0;
        let mut count = 0;
        for (n, p) in peers.iter().enumerate() {
            if p.rect == self.rect && p.normal == self.normal {
                count += 1;
                rank += usize::from((p.order, n) < (self.order, index));
            }
        }
        let r = self.rect;
        let len = if self.normal.0 == 0 { r.w } else { r.h };
        let step = (len as f64 / count as f64).min(128. * scale);
        let delta = (rank as f64 - (count - 1) as f64 * 0.5) * step;
        let (x, y) = (r.x as f64 + r.w as f64 / 2., r.y as f64 + r.h as f64 / 2.);
        let point = match self.normal {
            (0, dy) => (x + delta, y + dy as f64 * r.h as f64 / 2.),
            (dx, _) => (x + dx as f64 * r.w as f64 / 2., y + delta),
        };
        (point, step)
    }
}

pub(super) struct Route {
    path: Path,
    tails: Vec<Coord>,
    pub badge: Coord,
}

impl Route {
    pub fn arrange(c: &Cords, i: usize, groups: &[Relation]) -> Vec<Option<Self>> {
        let scale = c.panes[i].camera.scale();
        let mut edges = Vec::new();
        let mut spans = Vec::new();
        for g in groups {
            let mut tails = Vec::new();
            let start = edges.len();
            let a = g.nodes[0].rect(c, i);
            match g.span {
                Span::Local => {
                    let b = g.nodes[1].rect(c, i);
                    edges.push(Edge::facing(a, b));
                    edges.push(Edge::facing(b, a));
                }
                Span::Across => {
                    // Fan into the same fixed crossings as the physical
                    // view. Never sample the opposite camera.
                    let split = c.split.unwrap();
                    for m in &g.members {
                        let (x, y) = split.seam(c.view, m.seam);
                        let p = (x as f64, y as f64);
                        if !tails.contains(&p) {
                            tails.push(p);
                        }
                    }
                    let (x, y) = fanout::center(tails.iter().copied());
                    let (dx, dy) = match split.axis {
                        Axis::Columns => (1 - 2 * i as i32, 0),
                        Axis::Rows => (0, 1 - 2 * i as i32),
                    };
                    let inset = if tails.len() > 1 { 36 } else { 0 };
                    let end = Rect::new(
                        x.round() as i32 - dx * inset,
                        y.round() as i32 - dy * inset,
                        0,
                        0,
                    );
                    edges.push(Edge::facing(a, end));
                    edges.push(Edge {
                        rect: end,
                        normal: (-dx, -dy),
                        order: 0,
                    });
                    if tails.len() == 1 {
                        tails.clear();
                    }
                }
                Span::HiddenEnd => {}
            }
            spans.push((start..edges.len(), tails));
        }
        let pane = &c.panes[i];
        let mut occupied: Vec<_> = c
            .studio
            .layout(pane.side)
            .jacks()
            .map(|(_, rect)| pane.camera.project(rect))
            .collect();
        let anchors: Vec<_> = edges
            .iter()
            .enumerate()
            .map(|(n, e)| e.anchor(&edges, n, scale))
            .collect();
        for &((x, y), _) in &anchors {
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
            .map(|((range, tails), group)| {
                if range.is_empty() {
                    return None;
                }
                let (mut a, step_a) = anchors[range.start];
                let (mut b, step_b) = anchors[range.start + 1];
                let [u, v] = [edges[range.start].normal, edges[range.start + 1].normal];
                // Leave jacket visible on both sides of the fixed-size badge
                // even between adjacent rails. Stay inside each anchor's slot.
                if group.span == Span::Local && u != v {
                    let shift = ((52. - (a.0 - b.0).hypot(a.1 - b.1)) / 2.)
                        .clamp(0., step_a.min(step_b) * 0.4);
                    let (p, q) = if u.0 == 0 {
                        (&mut a.0, &mut b.0)
                    } else {
                        (&mut a.1, &mut b.1)
                    };
                    let delta = if *p <= *q { shift } else { -shift };
                    *p -= delta;
                    *q += delta;
                }
                let length = (a.0 - b.0).hypot(a.1 - b.1);
                let bend = if u == v {
                    72. * scale
                } else {
                    (length * 0.47).min(146. * scale)
                };
                let control = |p: Coord, n: Point| {
                    let gap = if n.0 == 0 {
                        (a.1 - b.1).abs()
                    } else {
                        (a.0 - b.0).abs()
                    };
                    let d = if u == v {
                        bend
                    } else {
                        bend.min(gap * 0.6 + 6. * scale)
                    };
                    (p.0 + n.0 as f64 * d, p.1 + n.1 as f64 * d)
                };
                let path = fanout::bezier(a, control(a, u), control(b, v), b);
                let count = group.members.len();
                let mid = SAMPLES / 2;
                let badge = (0..=mid / 2)
                    .step_by(2)
                    .flat_map(|d| [path[mid - d], path[mid + d]])
                    .find(|&p| {
                        let r = Trace::badge_rect(p, count);
                        occupied.iter().all(|other| {
                            let overlap = r.intersect(*other);
                            overlap.w == 0 || overlap.h == 0
                        })
                    })
                    .unwrap_or(path[mid]);
                occupied.push(Trace::badge_rect(badge, count));
                Some(Self { badge, path, tails })
            })
            .collect()
    }

    pub fn trace(&self, out: &mut Trace, pane: &Pane, ink: Ink) {
        let scale = pane.camera.scale();
        for &p in &self.tails {
            out.path(pane.view, &[self.path[SAMPLES - 1], p], scale, ink);
        }
        out.path(pane.view, &self.path, 1.78 * scale, ink);
    }
}
