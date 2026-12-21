use crate::{
    draw::{Point, Rect},
    geometry::{Layout, Pick, RackGeometry, Studio},
    model::{Device, Side},
    placement::{Layer, Placement},
};

pub struct Movement {
    pub side: Side,
    pub before: Placement,
    pub pick: Pick,
    start: Point,
    origin: Point,
    last: Point,
    pub clicked: bool,
    pub slot: Option<Rect>,
}

impl Movement {
    pub fn start(studio: &Studio, side: Side, pick: Pick, at: Point) -> Self {
        let placement = studio.placement_for(side);
        let origin = match pick {
            Pick::Rack(i) => placement.racks[i].origin,
            Pick::Device(d) => {
                let layout = studio.layout(side);
                let rect = layout.reflect(layout.rect(d));
                (rect.x, rect.y)
            }
        };
        Self {
            side,
            before: placement.clone(),
            pick,
            start: at,
            origin,
            last: at,
            clicked: true,
            slot: None,
        }
    }

    pub fn moved(&self) -> bool {
        self.last != self.start
    }

    // Test against the initial stack: a changing preview must never move its
    // own insertion thresholds back and forth under a stationary pointer.
    fn target(&self, layout: &Layout, device: Device, at: Point) -> Option<(usize, usize)> {
        for &layer in self.before.layers.iter().rev() {
            let Layer::Rack(i) = layer else { continue };
            let rack = &self.before.racks[i];
            if RackGeometry::measure(rack, layout).bounds.contains(at) {
                let index = RackGeometry::slots(rack, layout)
                    .filter(|&(d, rect)| d != device && rect.center().1 < at.1)
                    .count();
                return Some((i, index));
            }
        }
        None
    }

    // Keep the title of a rack below a growing stack accessible. Deliberate
    // overlaps made by dragging a rack are independent of device insertion.
    fn make_room(&self, layout: &Layout, placement: &mut Placement, target: usize) {
        let old = layout.rack(&self.before, target).bounds;
        let new = layout.rack(placement, target).bounds;
        for i in 0..self.before.racks.len() {
            let other = layout.rack(placement, i).bounds;
            if other.y >= old.bottom() && new.intersect(other).w > 0 && other.y < new.bottom() {
                placement.racks[i].origin.1 += new.h - old.h;
            }
        }
    }

    pub fn follow(&mut self, studio: &mut Studio, at: Point) -> bool {
        if at == self.last {
            return false;
        }
        self.last = at;
        self.clicked = false;
        self.slot = None;
        let origin = (
            self.origin.0 + at.0 - self.start.0,
            self.origin.1 + at.1 - self.start.1,
        );
        if !self.moved() {
            studio.placement_for_mut(self.side).clone_from(&self.before);
            studio.arrange();
        } else {
            match self.pick {
                Pick::Rack(i) => {
                    let placement = studio.placement_for_mut(self.side);
                    placement.racks[i].origin = origin;
                    placement.raise(i);
                    studio.arrange();
                }
                Pick::Device(d) => {
                    let mut placement = self.before.clone();
                    let target = self.target(&studio.rear, d, at);
                    placement.place(d, target, origin);
                    if let Some((rack, _)) = target {
                        self.make_room(&studio.rear, &mut placement, rack);
                    }
                    *studio.placement_for_mut(self.side) = placement;
                    studio.arrange();
                    let layout = studio.layout(self.side);
                    self.slot = target.map(|_| layout.reflect(layout.rect(d)));
                    studio.preview(self.side, d, origin);
                }
            }
        }
        true
    }
}
