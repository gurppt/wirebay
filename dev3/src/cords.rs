use crate::{
    assembly::{Distribution, Link, Multipair},
    bend::{Hit, Part, Segment},
    cable::{self, Coord, SAMPLES},
    draw::{Bitmap, Point, Rect},
    fanout::{self, Grip},
    geometry::Studio,
    interaction::{Drag, Wiring},
    model::{Jack, Side},
    pane::Pane,
    split::{Axis, Split},
    tools::Target,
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
    pub fn hit(&self, point: Point) -> Option<Hit> {
        let mut trace = Trace::Pick { point, hit: None };
        self.trace(&mut trace);
        match trace {
            Trace::Pick { hit, .. } => hit,
            _ => unreachable!(),
        }
    }

    pub fn grip(&self, i: usize, point: Point) -> Option<Grip> {
        if self.panes[i].side != Side::Rear || self.wiring.tools.preview.is_some() {
            return None;
        }
        let mut out = Trace::Grips(Vec::new());
        self.assemblies(&mut out);
        let Trace::Grips(grips) = out else {
            unreachable!()
        };
        grips.into_iter().rev().find(|g| g.contains(i, point))
    }

    // Sockets take precedence for repatching. Keep automatic handles clear
    // of their hit discs without constraining a user's manual positions.
    fn clear_sockets(&self, i: usize, mut p: Coord) -> Coord {
        let gap = 21. * self.panes[i].camera.scale();
        for (_, rect) in self.studio.rear.jacks() {
            let (x, y) = self.project(i, rect.center());
            if (p.0 - x).powi(2) + (p.1 - y).powi(2) < gap * gap {
                p.1 = y + gap.copysign(p.1 - y);
            }
        }
        p
    }

    fn manual(
        &self,
        i: usize,
        target: Target,
        base: Coord,
        offset: Option<Point>,
    ) -> Option<Coord> {
        let scale = self.panes[i].camera.scale();
        let drag = self.wiring.tools.grab.filter(|g| g.grip.target == target);
        drag.and_then(|g| g.offset())
            .or(offset)
            .map(|(x, y)| (base.0 + x as f64 * scale, base.1 + y as f64 * scale))
    }

    fn joint(
        &self,
        out: &mut Trace,
        i: usize,
        target: Target,
        base: Coord,
        center: Coord,
        color: usize,
    ) {
        let pane = &self.panes[i];
        let t = &self.wiring.tools;
        out.joint(
            pane.view,
            Grip {
                pane: i,
                target,
                center,
                base,
                scale: pane.camera.scale(),
                color,
            },
            t.hot == Some((i, target)) || t.selected.contains(&target),
        );
    }

    pub fn draw(&self, frame: &mut Bitmap) {
        for (i, pane) in self.panes.iter().enumerate() {
            if pane.has_groups() {
                self.tidy(i, frame);
            }
        }
        self.trace(&mut Trace::Paint(frame));
        self.highlight_relation(frame);
        if let Some(points) = &self.wiring.tools.y {
            self.draft(frame, points);
        }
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
                self.hover != Some((i, jack))
                    || self.wiring.accepts(jack)
                    || self
                        .wiring
                        .tools
                        .y
                        .as_ref()
                        .is_some_and(|y| y.contains(&(i, jack))),
            );
        }
    }

    fn draft(&self, frame: &mut Bitmap, points: &[(usize, Jack)]) {
        let layout = &self.studio.rear;
        for (i, pane) in self.rear() {
            frame.set_clip(pane.view);
            for (j, rect) in layout.jacks().filter(|(j, _)| self.wiring.accepts(*j)) {
                if layout.hit(&self.studio.placement, rect.center()) == Some(j) {
                    cable::disc(
                        frame,
                        self.project(i, rect.center()),
                        (3.5 * pane.camera.scale()).max(2.),
                        0x63efd4,
                    );
                }
            }
        }
        let Some(&(i, a)) = points.first() else {
            return;
        };
        let tip = self.wiring.tools.pointer.and_then(|p| {
            let (n, _) = self.rear().find(|(_, pane)| pane.view.contains(p))?;
            Some((
                n,
                self.hover
                    .filter(|(_, j)| self.wiring.accepts(*j))
                    .map_or(p, |(_, j)| {
                        let (x, y) = self.project(n, self.anchor(j));
                        (x.round() as i32, y.round() as i32)
                    }),
            ))
        });
        let mut out = Trace::Paint(frame);
        let ink = self.ink(Target::Assembly(self.wiring.next_id), 2);
        if let (Some(&(k, b)), Some((n, p))) = (points.get(1), tip) {
            // The floating terminal has no socket or identity of its own.
            Distribution {
                id: ink.target.id(),
                color: ink.color,
                ends: [a, b, b],
                panels: [i, k, n],
                offset: None,
            }
            .draw(self, &mut out, Some(p));
        } else if let Some((n, p)) = tip.or_else(|| {
            points.get(1).map(|&(k, j)| {
                let (x, y) = self.project(k, self.anchor(j));
                (k, (x as i32, y as i32))
            })
        }) {
            let end = self.panes[n].camera.logical_pixel(p);
            if n == i {
                self.internal(&mut out, i, a, end, ink);
            } else {
                self.bridge(&mut out, i, a, end, None, ink);
            }
        }
    }

    pub(crate) fn trace(&self, out: &mut Trace) {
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
        self.assemblies(out);
        if let Some(d) = w.drag
            && w.patch.bundle(d.id).is_none()
            && !w.patch.ys.iter().any(|y| y.id == d.id)
        {
            let i = self.tip_pane(d);
            let tip = self.hover.filter(|&(_, j)| w.accepts(j)).map_or_else(
                || self.panes[i].camera.logical_pixel(d.tip),
                |(_, j)| self.anchor(j),
            );
            let ink = self.ink(Target::Cord(d.id), d.color);
            match d.fixed_pane {
                Some(p) if p == i => self.internal(out, i, d.fixed, tip, ink),
                Some(p) => self.bridge(out, p, d.fixed, tip, None, ink),
                None => self.plug(out, i, self.project(i, tip), ink, None),
            }
        }
    }

    fn assemblies(&self, out: &mut Trace) {
        for m in self
            .wiring
            .patch
            .pairs
            .iter()
            .chain(&self.wiring.tools.preview)
        {
            m.draw(self, out);
        }
        for y in &self.wiring.patch.ys {
            y.draw(self, out, None);
        }
    }

    fn ink(&self, target: Target, color: usize) -> Ink {
        Ink {
            target,
            color,
            selected: self.wiring.tools.selected.contains(&target),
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

    fn curve(
        &self,
        out: &mut Trace,
        i: usize,
        path: &mut cable::Path,
        width: f64,
        ink: Ink,
        part: Part,
    ) {
        let pane = &self.panes[i];
        self.wiring.patch.reshape(
            path,
            Segment(ink.target.id(), part),
            pane.camera.scale(),
            self.wiring.tools.pull,
        );
        out.segment(pane.view, path, width, ink, Some(part));
    }

    fn internal(&self, out: &mut Trace, i: usize, a: Jack, b: Point, ink: Ink) {
        let pane = &self.panes[i];
        let mut path = cable::internal(
            &pane.camera,
            self.studio.layout(pane.side),
            self.anchor(a),
            b,
        );
        self.curve(out, i, &mut path, pane.camera.scale(), ink, Part::Cord);
        for p in [path[0], path[SAMPLES - 1]] {
            self.plug(out, i, p, ink, None);
        }
    }

    fn link(&self, out: &mut Trace, link: Link) {
        let c = link.cable;
        let ink = self.ink(Target::Cord(c.id), c.color);
        if c.a.side() == c.b.side() {
            if let Some(i) = link.split_from
                && self.panes.len() == 2
                && self.panes.iter().all(|p| p.side == c.a.side())
            {
                self.bridge(out, i, c.a, self.anchor(c.b), Some(c.b), ink);
            } else {
                for (i, pane) in self.panes.iter().enumerate() {
                    if pane.side == c.a.side() && pane.physical([c.a, c.b]) {
                        self.internal(out, i, c.a, self.anchor(c.b), ink);
                    }
                }
            }
        } else if self.panes.len() == 2 && self.panes[0].side != self.panes[1].side {
            let i = usize::from(self.panes[0].side != c.a.side());
            self.bridge(out, i, c.a, self.anchor(c.b), Some(c.b), ink);
        } else {
            for (i, pane) in self.panes.iter().enumerate() {
                if !pane.physical([c.a, c.b]) {
                    continue;
                }
                let jack = if c.a.side() == pane.side { c.a } else { c.b };
                self.plug(out, i, self.project(i, self.anchor(jack)), ink, None);
            }
        }
    }

    fn seam(&self, out: &mut Trace, ink: Ink, width: f64) -> (Point, bool) {
        let split = self.split.unwrap();
        let seam = split.seam(self.view, ink.target.id());
        let stacked = split.axis == Axis::Rows;
        out.path(
            split.areas(self.view)[1],
            &cable::crossing(seam, stacked),
            width,
            ink,
        );
        (seam, stacked)
    }

    fn bridge(&self, out: &mut Trace, i: usize, a: Jack, b: Point, dest: Option<Jack>, ink: Ink) {
        let (seam, stacked) = self.seam(out, ink, 0.9);
        for (index, p) in [(i, self.anchor(a)), (1 - i, b)] {
            let pane = &self.panes[index];
            if dest.is_some_and(|j| !pane.physical([a, j])) {
                continue;
            }
            let pos = self.project(index, p);
            self.curve(
                out,
                index,
                &mut cable::span(pos, seam, stacked),
                pane.camera.scale().clamp(0.75, 1.25),
                ink,
                Part::Span(index ^ i),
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
            .filter_map(|(n, lane)| {
                let link = c.wiring.patch.link(lane.id)?;
                Some((n, lane.id, lane.ends(link.cable)))
            })
            .collect();
        if lanes.is_empty() {
            return;
        }
        let mut ink = c.ink(Target::Assembly(self.id), self.trunk.unwrap_or(self.color));
        let whole = ink.selected
            || c.wiring
                .tools
                .preview
                .as_ref()
                .is_some_and(|m| m.id == self.id);
        ink.selected = whole || c.wiring.tools.selected.contains(&Target::Trunk(self.id));
        let numbered = whole
            || lanes
                .iter()
                .any(|&(_, id, _)| c.wiring.tools.selected.contains(&Target::Lane(id)));
        let branch = |n: usize| {
            let mut b = c.ink(Target::Lane(self.lanes[n].id), self.pigment(n));
            b.selected |= whole;
            b
        };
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
        let preview = c.wiring.previewing(self.id);
        for (i, pane) in c.rear() {
            // Keep joint bases independent of the visible subset.
            let detail = lanes
                .iter()
                .filter(|(_, _, ends)| preview || pane.physical(*ends));
            let count = detail.clone().count();
            if count == 0 {
                continue;
            }
            let scale = pane.camera.scale();
            let mean = [0, 1].map(|side: usize| {
                fanout::center(lanes.iter().map(|(_, _, ends)| c.endpoint(i, ends[side])))
            });
            let target = |side| Target::Joint(self.id, side);
            let manual =
                [0, 1].map(|side| c.manual(i, target(side), mean[side], self.offsets[side]));
            let (mut path, sides) = if let Some((p, (seam, stacked))) = cross {
                let side = p ^ i;
                let joint = manual[side].unwrap_or_else(|| {
                    c.clear_sockets(
                        i,
                        fanout::join(mean[side], (seam.0 as f64, seam.1 as f64), scale),
                    )
                });
                (cable::span(joint, seam, stacked), side..side + 1)
            } else {
                (
                    fanout::trunk(mean[0], mean[1], scale, manual, |p| c.clear_sockets(i, p)),
                    0..2,
                )
            };
            let part = cross.map_or(Part::Trunk, |(p, _)| Part::Span(p ^ i));
            c.curve(out, i, &mut path, 1.78 * scale, ink, part);
            for side in sides {
                let joint = if side == 0 || cross.is_some() {
                    path[0]
                } else {
                    path[SAMPLES - 1]
                };
                if matches!(out, Trace::Grips(_)) {
                    c.joint(out, i, target(side), mean[side], joint, ink.color);
                    continue;
                }
                for &(n, _, ends) in detail.clone() {
                    let p = c.endpoint(i, ends[side]);
                    c.curve(
                        out,
                        i,
                        &mut fanout::branch(p, joint, scale),
                        scale * 0.81,
                        branch(n),
                        Part::Fan(side),
                    );
                }
                c.joint(out, i, target(side), mean[side], joint, ink.color);
                for &(n, _, ends) in detail.clone() {
                    c.plug(
                        out,
                        i,
                        c.endpoint(i, ends[side]),
                        branch(n),
                        (numbered
                            && (scale >= 0.75
                                || self.lanes.len() < 10
                                || branch(n).selected && !whole))
                            .then_some(n + 1),
                    );
                }
            }
            out.badge(pane.view, path[SAMPLES / 2], count, ink, std::iter::empty());
            if let Trace::Pick { hit: Some(h), .. } = out
                && h.target == ink.target
                && h.part.is_none()
            {
                h.part = Some(part);
                h.sample = (SAMPLES / 2) as f64;
            }
        }
    }
}

impl Distribution {
    fn draw(&self, c: &Cords, out: &mut Trace, tip: Option<Point>) {
        let mut ink = c.ink(Target::Assembly(self.id), self.color);
        ink.selected |= tip.is_some();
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
            let preview = tip.is_some() || c.wiring.previewing(self.id);
            let branch = |n: usize| preview || pane.physical([self.ends[0], self.ends[n]]);
            let detail = [branch(1) || branch(2), branch(1), branch(2)];
            let local = |n: usize| !split || panels[n] == i;
            let visible = |n: usize| local(n) && detail[n];
            if !(0..3).any(visible) {
                continue;
            }
            let scale = pane.camera.scale();
            if tip.is_some() && !panels.contains(&i) {
                continue;
            }
            let mut p = self.ends.map(|j| c.endpoint(i, j));
            if let Some((x, y)) = tip {
                p[2] = (x as f64, y as f64);
            }
            let target = Target::Joint(self.id, 0);
            let base = p[0];
            let manual = c.manual(i, target, base, self.offset);
            let joint = if let Some((seam, stacked)) = seam {
                let mut terminals = (0..3).filter(|&n| local(n));
                let a = terminals.next().unwrap();
                let b = terminals.next();
                let start = b.map_or(p[a], |b| {
                    manual.unwrap_or_else(|| c.clear_sockets(i, fanout::join(p[a], p[b], scale)))
                });
                if (1..=2).any(|n| detail[n] && panels[n] != panels[0]) {
                    let main = if b.is_some() { !local(0) } else { a == 0 };
                    c.curve(
                        out,
                        i,
                        &mut cable::span(start, seam, stacked),
                        scale * if main { 1.1 } else { 0.85 },
                        ink,
                        Part::Span(i),
                    );
                }
                if b.is_none() {
                    c.plug(out, i, start, ink, None);
                    continue;
                }
                start
            } else {
                manual.unwrap_or_else(|| {
                    c.clear_sockets(
                        i,
                        fanout::join(p[0], fanout::center(p[1..].iter().copied()), scale),
                    )
                })
            };
            if matches!(out, Trace::Grips(_)) {
                c.joint(out, i, target, base, joint, ink.color);
                continue;
            }
            for (n, &point) in p.iter().enumerate().filter(|&(n, _)| visible(n)) {
                c.curve(
                    out,
                    i,
                    &mut fanout::branch(point, joint, scale),
                    scale * if n == 0 { 1.1 } else { 0.85 },
                    ink,
                    Part::Y(n),
                );
            }
            c.joint(out, i, target, base, joint, ink.color);
            for (_, &point) in p.iter().enumerate().filter(|&(n, _)| visible(n)) {
                c.plug(out, i, point, ink, None);
            }
        }
    }
}
