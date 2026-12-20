use crate::{
    cable,
    draw::{Bitmap, Point, Rect},
    geometry::Studio,
    interaction::{Drag, Link, Wiring},
    model::Jack,
    pane::Pane,
    split::{Axis, Split},
};

// Resolve an endpoint in the pane that displays it, never in the opposite layout.
pub struct Cords<'a> {
    pub frame: &'a mut Bitmap,
    pub studio: &'a Studio,
    pub panes: &'a [Pane],
    pub split: Option<&'a Split>,
    pub view: Rect,
}

impl Cords<'_> {
    pub fn draw(&mut self, wiring: &Wiring, hover: Option<(usize, Jack)>) {
        for (i, &link) in wiring.links.iter().enumerate() {
            if wiring.drag.and_then(|d| d.moving) != Some(i) {
                self.link(link);
            }
        }
        if let Some(drag) = wiring.drag {
            self.preview(drag, hover.filter(|&(_, j)| wiring.accepts(j)));
        }
        if let Some((i, jack)) = hover {
            let pane = &self.panes[i];
            self.frame.set_clip(pane.view);
            cable::highlight(
                self.frame,
                &pane.camera,
                self.studio.layout(pane.side),
                jack,
                wiring.accepts(jack),
            );
        }
    }

    fn anchor(&self, i: usize, jack: Jack) -> Point {
        self.studio.layout(self.panes[i].side).anchor(jack)
    }

    fn internal(&mut self, i: usize, a: Jack, b: Point, color: usize) {
        let pane = &self.panes[i];
        let layout = self.studio.layout(pane.side);
        self.frame.set_clip(pane.view);
        cable::draw(self.frame, &pane.camera, layout, layout.anchor(a), b, color);
    }

    fn link(&mut self, link: Link) {
        let c = link.cable;
        if c.a.side() == c.b.side() {
            if let Some(i) = link.split_from
                && self.panes.len() == 2
                && self.panes.iter().all(|p| p.side == c.a.side())
            {
                self.bridge(i, c.a, self.anchor(1 - i, c.b), c.id, c.color);
            } else {
                for (i, pane) in self.panes.iter().enumerate() {
                    if pane.side == c.a.side() {
                        self.internal(i, c.a, self.anchor(i, c.b), c.color);
                    }
                }
            }
        } else if self.panes.len() == 2 && self.panes[0].side != self.panes[1].side {
            let i = usize::from(self.panes[0].side != c.a.side());
            self.bridge(i, c.a, self.anchor(1 - i, c.b), c.id, c.color);
        } else {
            // The other end is on a hidden face. Keep the occupied plug visible.
            for (i, pane) in self.panes.iter().enumerate() {
                let jack = if c.a.side() == pane.side { c.a } else { c.b };
                self.plug(i, self.anchor(i, jack), c.color);
            }
        }
    }

    fn plug(&mut self, i: usize, (x, y): Point, color: usize) {
        let pane = &self.panes[i];
        self.frame.set_clip(pane.view);
        let pos = pane.camera.screen((x as f64, y as f64));
        cable::plug(self.frame, pos, pane.camera.scale(), color);
    }

    fn preview(&mut self, drag: Drag, target: Option<(usize, Jack)>) {
        let Some(i) = self
            .panes
            .iter()
            .position(|p| p.view.contains(drag.tip))
            .or(drag.fixed_pane)
        else {
            return;
        };
        let tip = target.map_or_else(
            || self.panes[i].camera.logical_pixel(drag.tip),
            |(_, j)| self.anchor(i, j),
        );
        match drag.fixed_pane {
            Some(p) if p == i => self.internal(i, drag.fixed, tip, drag.color),
            Some(p) => self.bridge(p, drag.fixed, tip, drag.id, drag.color),
            None => self.plug(i, tip, drag.color),
        }
    }

    fn bridge(&mut self, i: usize, a: Jack, b: Point, id: u64, color: usize) {
        let split = self.split.unwrap();
        let seam = split.seam(self.view, id);
        let stacked = split.axis == Axis::Rows;
        for (index, (x, y)) in [(i, self.anchor(i, a)), (1 - i, b)] {
            let pane = &self.panes[index];
            self.frame.set_clip(pane.view);
            let pos = pane.camera.screen((x as f64, y as f64));
            cable::span(self.frame, pos, seam, pane.camera.scale(), color, stacked);
        }
        self.frame.set_clip(split.areas(self.view)[1]);
        cable::crossing(self.frame, seam, color, stacked);
    }
}
