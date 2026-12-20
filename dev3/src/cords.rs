use crate::{
    assembly::{Distribution, Link, Multipair},
    cable::{self, Coord, SAMPLES},
    draw::{Bitmap, Point, Rect},
    fanout,
    geometry::Studio,
    interaction::{Drag, Wiring},
    model::{Jack, Side},
    pane::Pane,
    split::{Axis, Split},
    trace::{Ink, Trace},
};

pub struct Cords<'a> {
    pub studio: &'a Studio,
    pub panes: &'a [Pane],
    pub split: Option<&'a Split>,
    pub view: Rect,
    pub wiring: &'a Wiring,
    pub hover: Option<(usize, Jack)>,
}

impl Cords<'_> {
    pub fn hit(&self, point: Point) -> Option<u64> {
        let mut trace = Trace::Pick { point, hit: None };
        self.trace(&mut trace);
        match trace {
            Trace::Pick { hit, .. } => hit,
            _ => unreachable!(),
        }
    }

    pub fn draw(&self, frame: &mut Bitmap) {
        self.trace(&mut Trace::Paint(frame));
        let draft = self.wiring.tools.y.iter().flatten().copied();
        for (i, jack) in draft.chain(self.hover) {
            let Some(pane) = self.panes.get(i).filter(|p| p.side == jack.side()) else {
                continue;
            };
            frame.set_clip(pane.view);
            cable::highlight(
                frame,
                &pane.camera,
                self.studio.layout(pane.side),
                jack,
                self.hover != Some((i, jack)) || self.wiring.accepts(jack),
            );
        }
    }

    fn trace(&self, out: &mut Trace) {
        let w = self.wiring;
        let preview = w.tools.preview.as_ref();
        for &link in &w.patch.links {
            let id = link.cable.id;
            if w.patch.bundle(id).is_none()
                && !preview.is_some_and(|m| m.lane(id).is_some())
                && !w.drag.is_some_and(|d| d.id == id)
            {
                self.link(out, link);
            }
        }
        for m in w.patch.pairs.iter().chain(preview) {
            m.draw(self, out);
        }
        for y in &w.patch.ys {
            y.draw(self, out);
        }
        if let Some(d) = w.drag
            && w.patch.bundle(d.id).is_none()
            && !w.patch.ys.iter().any(|y| y.id == d.id)
        {
            let i = self.tip_pane(d);
            let tip = self.hover.filter(|&(_, j)| w.accepts(j)).map_or_else(
                || self.panes[i].camera.logical_pixel(d.tip),
                |(_, j)| self.anchor(j),
            );
            let ink = self.ink(d.id, d.color);
            match d.fixed_pane {
                Some(p) if p == i => self.internal(out, i, d.fixed, tip, ink),
                Some(p) => self.bridge(out, p, d.fixed, tip, ink),
                None => self.plug(out, i, self.project(i, tip), ink, None),
            }
        }
    }

    fn ink(&self, id: u64, color: usize) -> Ink {
        Ink {
            id,
            color,
            selected: self.wiring.tools.selected.contains(&id),
        }
    }

    fn tip_pane(&self, d: Drag) -> usize {
        self.panes
            .iter()
            .position(|p| p.view.contains(d.tip))
            .unwrap_or(d.pane)
    }

    fn anchor(&self, j: Jack) -> Point {
        self.studio.layout(j.side()).anchor(j)
    }

    fn project(&self, i: usize, (x, y): Point) -> Coord {
        self.panes[i].camera.screen((x as f64, y as f64))
    }

    fn endpoint(&self, i: usize, j: Jack) -> Coord {
        if let Some(d) = self.wiring.drag
            && d.origin == j
            && self.tip_pane(d) == i
        {
            if let Some((_, target)) = self.hover.filter(|&(_, j)| self.wiring.accepts(j)) {
                return self.project(i, self.anchor(target));
            }
            return (d.tip.0 as f64, d.tip.1 as f64);
        }
        self.project(i, self.anchor(j))
    }

    fn plug(&self, out: &mut Trace, i: usize, p: Coord, ink: Ink, n: Option<usize>) {
        let pane = &self.panes[i];
        out.plug(pane.view, p, pane.camera.scale(), ink, n);
    }

    fn internal(&self, out: &mut Trace, i: usize, a: Jack, b: Point, ink: Ink) {
        let pane = &self.panes[i];
        let path = cable::internal(
            &pane.camera,
            self.studio.layout(pane.side),
            self.anchor(a),
            b,
        );
        out.path(pane.view, &path, pane.camera.scale(), ink);
        for p in [path[0], path[SAMPLES - 1]] {
            self.plug(out, i, p, ink, None);
        }
    }

    fn link(&self, out: &mut Trace, link: Link) {
        let c = link.cable;
        let ink = self.ink(c.id, c.color);
        if c.a.side() == c.b.side() {
            if let Some(i) = link.split_from
                && self.panes.len() == 2
                && self.panes.iter().all(|p| p.side == c.a.side())
            {
                self.bridge(out, i, c.a, self.anchor(c.b), ink);
            } else {
                for (i, pane) in self.panes.iter().enumerate() {
                    if pane.side == c.a.side() {
                        self.internal(out, i, c.a, self.anchor(c.b), ink);
                    }
                }
            }
        } else if self.panes.len() == 2 && self.panes[0].side != self.panes[1].side {
            let i = usize::from(self.panes[0].side != c.a.side());
            self.bridge(out, i, c.a, self.anchor(c.b), ink);
        } else {
            for (i, pane) in self.panes.iter().enumerate() {
                let jack = if c.a.side() == pane.side { c.a } else { c.b };
                self.plug(out, i, self.project(i, self.anchor(jack)), ink, None);
            }
        }
    }

    fn seam(&self, out: &mut Trace, ink: Ink, width: f64) -> (Point, bool) {
        let split = self.split.unwrap();
        let seam = split.seam(self.view, ink.id);
        let stacked = split.axis == Axis::Rows;
        out.path(
            split.areas(self.view)[1],
            &cable::crossing(seam, stacked),
            width,
            ink,
        );
        (seam, stacked)
    }

    fn bridge(&self, out: &mut Trace, i: usize, a: Jack, b: Point, ink: Ink) {
        let (seam, stacked) = self.seam(out, ink, 0.9);
        for (index, p) in [(i, self.anchor(a)), (1 - i, b)] {
            let pane = &self.panes[index];
            let pos = self.project(index, p);
            out.path(
                pane.view,
                &cable::span(pos, seam, stacked),
                pane.camera.scale().clamp(0.75, 1.25),
                ink,
            );
            self.plug(out, index, pos, ink, None);
        }
    }

    fn rear(&self) -> impl Iterator<Item = (usize, &Pane)> {
        self.panes
            .iter()
            .enumerate()
            .filter(|(_, p)| p.side == Side::Rear)
    }
}

impl Multipair {
    fn draw(&self, c: &Cords, out: &mut Trace) {
        let lanes: Vec<_> = self
            .lanes
            .iter()
            .enumerate()
            .filter_map(|(n, l)| {
                let lane = (*l)?;
                let link = c.wiring.patch.link(lane.id)?;
                Some((n, lane.id, lane.ends(link.cable)))
            })
            .collect();
        if lanes.is_empty() {
            return;
        }
        let ink = c.ink(self.id, self.color);
        let numbered = ink.selected
            || lanes
                .iter()
                .any(|&(_, id, _)| c.wiring.tools.selected.contains(&id));
        let mut from = self.split_from;
        if let Some(d) = c.wiring.drag
            && d.dual_rear
            && let Some(&(_, _, ends)) = lanes.iter().find(|(_, id, _)| *id == d.id)
        {
            let tip = c.tip_pane(d);
            from = (Some(tip) != d.fixed_pane).then_some(tip ^ usize::from(ends[1] == d.origin));
        }
        let cross = from
            .filter(|_| c.rear().count() == 2)
            .map(|p| (p, c.seam(out, ink, 1.55)));
        for (i, pane) in c.rear() {
            let scale = pane.camera.scale();
            let mean = |side: usize| {
                fanout::center(lanes.iter().map(|(_, _, ends)| c.endpoint(i, ends[side])))
            };
            let (path, sides) = if let Some((p, (seam, stacked))) = cross {
                let side = p ^ i;
                let joint = fanout::join(mean(side), (seam.0 as f64, seam.1 as f64), scale);
                (cable::span(joint, seam, stacked), side..side + 1)
            } else {
                (fanout::trunk(mean(0), mean(1), scale), 0..2)
            };
            out.path(pane.view, &path, 1.78 * scale, ink);
            for side in sides {
                let joint = if side == 0 || cross.is_some() {
                    path[0]
                } else {
                    path[SAMPLES - 1]
                };
                for &(_, id, ends) in &lanes {
                    let mut branch = c.ink(id, self.color);
                    branch.selected |= ink.selected;
                    let p = c.endpoint(i, ends[side]);
                    out.path(
                        pane.view,
                        &fanout::branch(p, joint, scale),
                        scale * 0.81,
                        branch,
                    );
                }
                out.joint(pane.view, joint, scale, ink);
                for &(n, _, ends) in &lanes {
                    c.plug(
                        out,
                        i,
                        c.endpoint(i, ends[side]),
                        ink,
                        numbered.then_some(n + 1),
                    );
                }
            }
            out.badge(pane.view, path[SAMPLES / 2], self.lanes.len(), ink);
        }
    }
}

impl Distribution {
    fn draw(&self, c: &Cords, out: &mut Trace) {
        let ink = c.ink(self.id, self.color);
        let mut panels = self.panels;
        if let Some(d) = c.wiring.drag
            && d.id == self.id
            && d.dual_rear
        {
            panels = self.repatch_panels(d.origin, d.pane, c.tip_pane(d));
        }
        let split = c.rear().count() == 2 && panels.iter().any(|&p| p != panels[0]);
        let seam = split.then(|| c.seam(out, ink, 0.92));
        for (i, pane) in c.rear() {
            let scale = pane.camera.scale();
            let visible = |n: usize| !split || panels[n] == i;
            let p = self.ends.map(|j| c.endpoint(i, j));
            let joint = if let Some((seam, stacked)) = seam {
                let mut local = (0..3).filter(|&n| visible(n));
                let a = local.next().unwrap();
                let b = local.next();
                let start = b.map_or(p[a], |b| fanout::join(p[a], p[b], scale));
                let main = if b.is_some() { !visible(0) } else { a == 0 };
                out.path(
                    pane.view,
                    &cable::span(start, seam, stacked),
                    scale * if main { 1.1 } else { 0.85 },
                    ink,
                );
                if b.is_none() {
                    c.plug(out, i, start, ink, None);
                    continue;
                }
                start
            } else {
                fanout::join(p[0], fanout::center(p[1..].iter().copied()), scale)
            };
            for (n, &point) in p.iter().enumerate().filter(|&(n, _)| visible(n)) {
                out.path(
                    pane.view,
                    &fanout::branch(point, joint, scale),
                    scale * if n == 0 { 1.1 } else { 0.85 },
                    ink,
                );
            }
            out.joint(pane.view, joint, scale, ink);
            for (_, &point) in p.iter().enumerate().filter(|&(n, _)| visible(n)) {
                c.plug(out, i, point, ink, None);
            }
        }
    }
}
