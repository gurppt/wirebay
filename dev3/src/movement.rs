use crate::{
    draw::{Point, Rect},
    geometry::{Layout, Pick, RackGeometry, Studio},
    model::Device,
    placement::{Layer, Placement},
};

pub struct Movement {
    pub before: Placement,
    pub pick: Pick,
    start: Point,
    origin: Point,
    last: Point,
    pub clicked: bool,
    pub slot: Option<Rect>,
}

impl Movement {
    pub fn start(studio: &Studio, pick: Pick, at: Point) -> Self {
        let origin = match pick {
            Pick::Rack(i) => studio.placement.racks[i].origin,
            Pick::Device(d) => {
                let rect = studio.rear.rect(d);
                (rect.x, rect.y)
            }
        };
        Self {
            before: studio.placement.clone(),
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
    fn make_room(&self, studio: &mut Studio, target: usize) {
        let layout = &studio.rear;
        let old = layout.rack(&self.before, target).bounds;
        let new = layout.rack(&studio.placement, target).bounds;
        for i in 0..self.before.racks.len() {
            let other = layout.rack(&studio.placement, i).bounds;
            if other.y >= old.bottom() && new.intersect(other).w > 0 && other.y < new.bottom() {
                studio.placement.racks[i].origin.1 += new.h - old.h;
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
            studio.placement.clone_from(&self.before);
            studio.arrange();
        } else {
            match self.pick {
                Pick::Rack(i) => {
                    studio.placement.racks[i].origin = origin;
                    studio.placement.raise(i);
                    studio.arrange();
                }
                Pick::Device(d) => {
                    let target = self.target(&studio.rear, d, at);
                    studio.placement.clone_from(&self.before);
                    studio.placement.place(d, target, origin);
                    if let Some((rack, _)) = target {
                        self.make_room(studio, rack);
                    }
                    studio.arrange();
                    self.slot = target.map(|_| studio.rear.rect(d));
                    studio.position(d, origin);
                }
            }
        }
        true
    }
}
