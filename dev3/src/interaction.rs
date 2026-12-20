use crate::{
    assembly::{Link, Patch},
    cable::{Cable, JACKETS},
    draw::Point,
    model::{Device, Jack, Side},
    tools::{Target, Tools},
};

#[derive(Clone, Copy)]
pub struct Drag {
    pub origin: Jack,
    pub fixed: Jack,
    pub fixed_pane: Option<usize>,
    pub tip: Point,
    pub color: usize,
    pub pane: usize,
    pub dual_rear: bool,
    pub id: u64,
}

pub struct Wiring {
    pub patch: Patch,
    pub tools: Tools,
    pub drag: Option<Drag>,
    pub(crate) next_id: u64,
}

impl Wiring {
    pub fn reference() -> Self {
        Self {
            patch: Patch::reference(),
            tools: Tools::default(),
            drag: None,
            next_id: 6,
        }
    }

    pub fn start(&mut self, jack: Jack, tip: Point, pane: usize, other: Option<Side>) {
        let moving = self.patch.occupied(jack);
        let dual_rear = jack.side() == Side::Rear && other == Some(Side::Rear);
        if self.tools.refill.is_some() && !self.free_rear(jack) {
            return;
        }
        let (fixed, fixed_pane, color, id) =
            if let Some(link) = moving.and_then(|id| self.patch.link(id)) {
                let cable = link.cable;
                let fixed = if cable.a == jack { cable.b } else { cable.a };
                let from = if let Some(m) = self.patch.bundle(cable.id) {
                    let lane = m.lanes[m.lane(cable.id).unwrap()];
                    m.split_from.map(|i| i ^ usize::from(lane.reversed))
                } else {
                    link.split_from
                };
                let fixed_pane = if fixed.side() != jack.side() {
                    (other == Some(fixed.side())).then_some(1 - pane)
                } else if let Some(from) = from
                    && other == Some(jack.side())
                {
                    Some(if fixed == cable.a { from } else { 1 - from })
                } else {
                    Some(pane)
                };
                (fixed, fixed_pane, cable.color, cable.id)
            } else {
                (
                    jack,
                    Some(pane),
                    self.patch.links.len() % JACKETS.len(),
                    moving.unwrap_or(self.next_id),
                )
            };
        self.drag = Some(Drag {
            origin: jack,
            fixed,
            fixed_pane,
            tip,
            color,
            pane,
            dual_rear,
            id,
        });
    }

    pub fn accepts(&self, jack: Jack) -> bool {
        if let Some(y) = &self.tools.y {
            return self.free_rear(jack)
                && !y.iter().any(|&(_, j)| j == jack)
                && if y.is_empty() {
                    jack.source()
                } else {
                    jack.sink()
                };
        }
        let Some(drag) = self.drag else {
            return self.tools.refill.is_none() || self.free_rear(jack);
        };
        if let Some(y) = self.patch.ys.iter().find(|y| y.id == drag.id) {
            return self.free_rear(jack)
                && if y.ends[0] == drag.origin {
                    jack.source()
                } else {
                    jack.sink()
                };
        }
        ((self.patch.bundle(drag.id).is_none() && self.tools.refill.is_none())
            || jack.side() == Side::Rear)
            && drag.fixed.compatible(jack)
            && self.patch.occupied(jack).is_none_or(|id| id == drag.id)
    }

    // The original cord stays intact until a valid drop or explicit unplug.
    pub fn finish(&mut self, target: Option<Jack>, pane: usize, background: Option<Side>) {
        let valid = target.is_none_or(|j| self.accepts(j));
        let Some(drag) = self.drag.take() else { return };
        if !valid || target == Some(drag.origin) {
            return;
        }
        if target.is_none() {
            if background == Some(drag.origin.side()) {
                self.patch.links.retain(|l| l.cable.id != drag.id);
                self.patch.ys.retain(|y| y.id != drag.id);
            }
            return;
        }
        if let Some(jack) = target {
            if let Some(y) = self.patch.ys.iter_mut().find(|y| y.id == drag.id) {
                let i = y.ends.iter().position(|&j| j == drag.origin).unwrap();
                if drag.dual_rear {
                    y.panels = y.repatch_panels(drag.origin, drag.pane, pane);
                }
                y.ends[i] = jack;
                return;
            }
            let mut link = Link {
                cable: Cable {
                    id: drag.id,
                    a: drag.fixed,
                    b: jack,
                    color: drag.color,
                },
                split_from: drag
                    .fixed_pane
                    .filter(|&i| i != pane && drag.fixed.side() == jack.side()),
            };
            if let Some(old) = self.patch.links.iter_mut().find(|l| l.cable.id == drag.id) {
                if old.cable.a == drag.origin {
                    std::mem::swap(&mut link.cable.a, &mut link.cable.b);
                    link.split_from = link.split_from.map(|i| 1 - i);
                }
                if let Some(m) = self
                    .patch
                    .pairs
                    .iter_mut()
                    .find(|m| m.lane(drag.id).is_some())
                {
                    if drag.dual_rear {
                        let lane = m.lanes[m.lane(drag.id).unwrap()];
                        m.split_from = link.split_from.map(|i| i ^ usize::from(lane.reversed));
                    } else {
                        link.split_from = old.split_from;
                    }
                }
                *old = link;
            } else {
                if let Some((id, i)) = self.tools.refill.take() {
                    let m = self.patch.pairs.iter_mut().find(|m| m.id == id).unwrap();
                    link.cable.id = m.lanes[i].id;
                    m.lanes[i].reversed = false;
                    if link.split_from.is_some() {
                        m.split_from = link.split_from;
                    }
                    self.tools.select(Target::Assembly(m.id), false);
                }
                if link.cable.id == self.next_id {
                    self.next_id += 1;
                }
                self.patch.links.push(link);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum Name {
    Section(Device),
    Rack(usize),
}

pub struct Rename {
    pub target: Name,
    pub text: String,
    pub selected: bool,
}

impl Rename {
    pub fn type_key(&mut self, sym: u32, limit: usize) {
        if sym == 0xff08 {
            if self.selected {
                self.text.clear();
            } else {
                self.text.pop();
            }
        } else if let Some(ch) = char::from_u32(sym)
            && (ch.is_ascii_alphanumeric()
                || "-_+.".contains(ch)
                || matches!(self.target, Name::Rack(_)) && " /".contains(ch))
        {
            if self.selected {
                self.text.clear();
            }
            if self.text.len() < limit {
                self.text.push(ch);
            }
        } else {
            return;
        }
        self.selected = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Device, Port, Row};

    #[test]
    fn occupied_and_invalid_drops_preserve_cords_but_background_unplugs() {
        let mut w = Wiring::reference();
        let initial = w.patch.links.len();
        let old = w.patch.links[0].cable;
        let a = Jack::Unit(Device::Alesis, Port::Out(2));
        let b = Jack::Unit(Device::Behringer, Port::Line(2));
        w.start(a, (0, 0), 0, None);
        assert!(!w.accepts(old.b));
        assert!(!w.accepts(Jack::Unit(Device::Drawmer, Port::Out(1))));
        w.finish(Some(b), 0, None);
        assert_eq!(w.patch.links.len(), initial + 1);
        for drop in [None, Some(a), Some(b), Some(old.a)] {
            w.start(old.a, (0, 0), 0, None);
            w.finish(drop, 0, None);
            assert_eq!(w.patch.links[0].cable, old);
        }
        w.start(old.a, (0, 0), 0, None);
        let new = Jack::Bay(Side::Rear, Row::Top, 12);
        w.finish(Some(new), 0, None);
        assert!(w.patch.links[0].cable.touches(new));
        assert_eq!(w.patch.links[0].cable.color, old.color);
        assert_eq!(w.patch.links[0].cable.id, old.id);
        w.start(new, (0, 0), 0, Some(Side::Front));
        w.finish(None, 1, Some(Side::Front));
        assert_eq!(w.patch.links.len(), initial + 1);
        w.start(new, (0, 0), 0, None);
        w.finish(None, 0, Some(Side::Rear));
        assert_eq!(w.patch.links.len(), initial);
        assert!(w.patch.links.last().unwrap().cable.touches(a));
    }

    #[test]
    fn passive_front_patch_is_independent_from_rear() {
        let mut w = Wiring::reference();
        let initial = w.patch.links.len();
        let a = Jack::Bay(Side::Front, Row::Bottom, 7);
        let b = Jack::Bay(Side::Front, Row::Top, 4);
        w.start(a, (0, 0), 0, None);
        assert!(!w.accepts(a));
        assert!(!w.accepts(w.patch.links[0].cable.a));
        w.finish(Some(b), 0, None);
        assert_eq!(w.patch.links.len(), initial + 1);
    }
}
