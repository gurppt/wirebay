//! A pane-local projection of occupied connections. No synthetic cable IDs.
mod route;

use crate::{
    cable::{self, MIXED},
    cords::Cords,
    draw::{Bitmap, Point, Rect},
    geometry::Studio,
    interaction::Wiring,
    model::{Bay, Device, Jack, Row, Side},
    tools::Target,
    trace::{Ink, Trace},
};
use route::Route;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Node {
    Unit(Device),
    Strip(Side, usize),
}

impl Node {
    fn of(studio: &Studio, jack: Jack) -> Self {
        match jack {
            Jack::Unit(d, _) => Self::Unit(d),
            Jack::Bay(side, row, n) => {
                let l = studio.layout(side);
                let x = l.x(n);
                let index = l
                    .sections
                    .iter()
                    .position(|s| s.row == row && (s.rect.x..s.rect.right()).contains(&x))
                    .unwrap();
                Self::Strip(side, index)
            }
        }
    }

    fn rect(self, c: &Cords, i: usize) -> Rect {
        let pane = &c.panes[i];
        let layout = c.studio.layout(pane.side);
        pane.camera.project(match self {
            Self::Unit(d) => layout.rect(d),
            Self::Strip(_, n) => layout.sections[n]
                .rect
                .translated((layout.bay.x, layout.bay.y)),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Member {
    ends: [Jack; 2],
    target: Target,
    color: usize,
    seam: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Span {
    Local,
    Across,
    HiddenEnd,
}

#[derive(PartialEq, Eq, Debug)]
pub struct Relation {
    nodes: [Node; 2],
    span: Span,
    members: Vec<Member>,
}

impl Relation {
    fn color(&self) -> usize {
        let color = self.members[0].color;
        if self.members.iter().all(|m| m.color == color) {
            color
        } else {
            MIXED
        }
    }

    pub fn hint(&self, bay: &Bay) -> String {
        let [a, b] = self.members[0].ends.map(|j| match j {
            Jack::Unit(d, _) => bay.names[d as usize].clone(),
            Jack::Bay(_, row, n) => {
                let d = bay.rows[row as usize][n - 1].device;
                let row = if row == Row::Top { "Top" } else { "Bot" };
                format!("{row}:{}", bay.names[d as usize])
            }
        });
        let y = if self
            .members
            .iter()
            .any(|m| matches!(m.target, Target::Assembly(_)))
        {
            "  Y whole"
        } else {
            ""
        };
        format!("x{}  {a} - {b}{y}", self.members.len())
    }

    pub fn targets(&self) -> Vec<Target> {
        let mut targets = Vec::new();
        for m in &self.members {
            if !targets.contains(&m.target) {
                targets.push(m.target);
            }
        }
        targets
    }
}

impl Wiring {
    // Keep an active physical gesture visible, once, in either representation.
    pub fn previewing(&self, id: u64) -> bool {
        (self.tools.y.is_some() && self.next_id == id)
            || self
                .tools
                .preview
                .as_ref()
                .is_some_and(|p| p.id == id || p.lane(id).is_some())
            || self
                .drag
                .is_some_and(|d| d.id == id || self.patch.bundle(d.id).is_some_and(|p| p.id == id))
    }
}

impl Cords<'_> {
    fn relations(&self, i: usize) -> Vec<Relation> {
        let side = self.panes[i].side;
        let other = self.panes.get(1 - i).map(|p| p.side);
        let mut groups: Vec<Relation> = Vec::new();
        let mut add = |mut m: Member, panels: Option<[usize; 2]>| {
            let [a, b] = m.ends.map(Jack::side);
            // Orient split relations local end first. A lone face shows only
            // its plug, just as in the detailed view.
            let span = if a != b {
                if a != side {
                    m.ends.swap(0, 1);
                }
                if other == Some(side.opposite()) {
                    Span::Across
                } else {
                    Span::HiddenEnd
                }
            } else if a != side {
                return;
            } else if let Some([p, q]) = panels
                && other == Some(side)
            {
                if p == q {
                    if p != i {
                        return;
                    }
                    Span::Local
                } else {
                    if p != i {
                        m.ends.swap(0, 1);
                    }
                    Span::Across
                }
            } else {
                Span::Local
            };
            let nodes = m.ends.map(|j| Node::of(self.studio, j));
            if let Some(g) = groups.iter_mut().find(|g| {
                g.span == span
                    && (g.nodes == nodes || span == Span::Local && g.nodes == [nodes[1], nodes[0]])
            }) {
                if nodes != g.nodes {
                    m.ends.swap(0, 1);
                }
                g.members.push(m);
            } else {
                groups.push(Relation {
                    nodes,
                    span,
                    members: vec![m],
                });
            }
        };
        let w = self.wiring;
        // Walk actual links exactly once: a disconnected lane has no link.
        for link in &w.patch.links {
            let c = link.cable;
            let (target, color, seam, from) = if let Some(p) = w.patch.bundle(c.id) {
                let n = p.lane(c.id).unwrap();
                let from = p.split_from.map(|i| i ^ usize::from(p.lanes[n].reversed));
                (Target::Lane(c.id), p.pigment(n), p.id, from)
            } else {
                (Target::Cord(c.id), c.color, c.id, link.split_from)
            };
            if !w.previewing(seam) {
                add(
                    Member {
                        ends: [c.a, c.b],
                        target,
                        color,
                        seam,
                    },
                    from.map(|p| [p, 1 - p]),
                );
            }
        }
        // Two common-to-branch connections, but a single editable Y.
        for y in &w.patch.ys {
            if w.previewing(y.id) {
                continue;
            }
            let split = y.panels.iter().any(|&p| p != y.panels[0]);
            for n in 1..=2 {
                add(
                    Member {
                        ends: [y.ends[0], y.ends[n]],
                        target: Target::Assembly(y.id),
                        color: y.color,
                        seam: y.id,
                    },
                    split.then_some([y.panels[0], y.panels[n]]),
                );
            }
        }
        groups
    }

    pub fn relation_at(&self, i: usize, p: Point) -> Option<Relation> {
        let mut pick = Trace::Pick {
            point: p,
            hit: None,
        };
        let mut groups = self.relations(i);
        let index = self.routes(i, &groups, &mut pick)?;
        Some(groups.swap_remove(index))
    }

    fn routes(&self, i: usize, groups: &[Relation], out: &mut Trace) -> Option<usize> {
        let pane = &self.panes[i];
        let tools = &self.wiring.tools;
        let routes = Route::arrange(self, i, groups);
        let mut hit = None;
        // Badges above all curves, including when two Ys share a target.
        for badges in [false, true] {
            for (index, route) in routes.iter().enumerate() {
                let Some(route) = route else { continue };
                let g = &groups[index];
                let ink = Ink {
                    target: g.members[0].target,
                    color: g.color(),
                    selected: tools
                        .relation
                        .as_ref()
                        .is_some_and(|(p, r)| *p == i && r == g)
                        || g.members.iter().all(|m| tools.selected.contains(&m.target)),
                };
                if badges {
                    out.badge(pane.view, route.badge, g.members.len(), ink);
                } else {
                    route.trace(out, pane, ink);
                }
                if let Trace::Pick { hit: target, .. } = out
                    && target.take().is_some()
                {
                    hit = Some(index);
                }
            }
        }
        hit
    }

    pub fn tidy(&self, i: usize, frame: &mut Bitmap) {
        let pane = &self.panes[i];
        let layout = self.studio.layout(pane.side);
        let groups = self.relations(i);
        self.routes(i, &groups, &mut Trace::Paint(frame));
        frame.set_clip(pane.view);
        for g in groups {
            for m in g.members {
                for jack in m
                    .ends
                    .into_iter()
                    .take(if g.span == Span::Local { 2 } else { 1 })
                {
                    let (x, y) = layout.anchor(jack);
                    let p = pane.camera.screen((x as f64, y as f64));
                    cable::plug(frame, p, pane.camera.scale(), m.color);
                    if self.wiring.tools.selected.contains(&m.target) {
                        cable::highlight(frame, &pane.camera, layout, jack, true);
                    }
                }
            }
        }
    }

    pub fn highlight_relation(&self, frame: &mut Bitmap) {
        if let Some((i, g)) = &self.wiring.tools.relation {
            for m in &g.members {
                for (n, jack) in m.ends.into_iter().enumerate() {
                    let pane = &self.panes[if g.span == Span::Across { i ^ n } else { *i }];
                    frame.set_clip(pane.view);
                    cable::highlight(
                        frame,
                        &pane.camera,
                        self.studio.layout(pane.side),
                        jack,
                        true,
                    );
                }
            }
        }
    }
}
