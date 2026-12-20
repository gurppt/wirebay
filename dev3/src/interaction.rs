use crate::{
    cable::Cable,
    draw::Point,
    model::{Device, Jack, Port, Row, Side},
};

#[derive(Clone, Copy)]
pub struct Drag {
    pub origin: Jack,
    pub fixed: Jack,
    pub fixed_pane: Option<usize>,
    pub tip: Point,
    pub color: usize,
    pub moving: Option<usize>,
    pub id: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    pub cable: Cable,
    // Presentation hint only: when both panes show the same face, which
    // one held endpoint A of a cord patched across the divider?
    pub split_from: Option<usize>,
}

pub struct Wiring {
    pub links: Vec<Link>,
    pub drag: Option<Drag>,
    next_id: u64,
}

impl Wiring {
    pub fn reference() -> Self {
        Self {
            links: [
                Cable {
                    id: 0,
                    a: Jack::Bay(Side::Rear, Row::Bottom, 7),
                    b: Jack::Unit(Device::Drawmer, Port::In(1)),
                    color: 0,
                },
                Cable {
                    id: 1,
                    a: Jack::Bay(Side::Rear, Row::Bottom, 5),
                    b: Jack::Unit(Device::Alesis, Port::In(1)),
                    color: 1,
                },
                Cable {
                    id: 2,
                    a: Jack::Bay(Side::Rear, Row::Bottom, 11),
                    b: Jack::Unit(Device::Behringer, Port::Line(1)),
                    color: 2,
                },
            ]
            .map(|cable| Link {
                cable,
                split_from: None,
            })
            .into(),
            drag: None,
            next_id: 3,
        }
    }

    pub fn start(&mut self, jack: Jack, tip: Point, pane: usize, other: Option<Side>) {
        let moving = self.links.iter().position(|l| l.cable.touches(jack));
        let (fixed, fixed_pane, color, id) = if let Some(i) = moving {
            let link = self.links[i];
            let cable = link.cable;
            let fixed = if cable.a == jack { cable.b } else { cable.a };
            let fixed_pane = if fixed.side() != jack.side() {
                (other == Some(fixed.side())).then_some(1 - pane)
            } else if let Some(from) = link.split_from
                && other == Some(jack.side())
            {
                Some(if fixed == cable.a { from } else { 1 - from })
            } else {
                Some(pane)
            };
            (fixed, fixed_pane, cable.color, cable.id)
        } else {
            (jack, Some(pane), self.links.len(), self.next_id)
        };
        self.drag = Some(Drag {
            origin: jack,
            fixed,
            fixed_pane,
            tip,
            color,
            moving,
            id,
        });
    }

    pub fn accepts(&self, jack: Jack) -> bool {
        self.drag.is_none_or(|drag| {
            drag.fixed.compatible(jack)
                && !self
                    .links
                    .iter()
                    .enumerate()
                    .any(|(i, l)| Some(i) != drag.moving && l.cable.touches(jack))
        })
    }

    // The original cord stays intact until a valid drop or explicit unplug.
    pub fn finish(&mut self, target: Option<Jack>, pane: usize, background: Option<Side>) {
        let target = target.filter(|&j| self.accepts(j));
        let Some(drag) = self.drag.take() else { return };
        if let Some(jack) = target {
            if jack == drag.origin {
                return;
            }
            let link = Link {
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
            if let Some(i) = drag.moving {
                self.links[i] = link;
            } else {
                self.links.push(link);
                self.next_id += 1;
            }
        } else if background == Some(drag.origin.side())
            && let Some(i) = drag.moving
        {
            self.links.remove(i);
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

    #[test]
    fn occupied_and_invalid_drops_preserve_cords_but_background_unplugs() {
        let mut w = Wiring::reference();
        let initial = w.links.len();
        let old = w.links[0].cable;
        let a = Jack::Unit(Device::Alesis, Port::Out(2));
        let b = Jack::Unit(Device::Drawmer, Port::In(2));
        w.start(a, (0, 0), 0, None);
        assert!(!w.accepts(old.b));
        assert!(!w.accepts(Jack::Unit(Device::Drawmer, Port::Out(1))));
        w.finish(Some(b), 0, None);
        assert_eq!(w.links.len(), initial + 1);
        for drop in [None, Some(a), Some(b), Some(old.a)] {
            w.start(old.a, (0, 0), 0, None);
            w.finish(drop, 0, None);
            assert_eq!(w.links[0].cable, old);
        }
        w.start(old.a, (0, 0), 0, None);
        let new = Jack::Bay(Side::Rear, Row::Top, 12);
        w.finish(Some(new), 0, None);
        assert!(w.links[0].cable.touches(new));
        assert_eq!(w.links[0].cable.color, old.color);
        assert_eq!(w.links[0].cable.id, old.id);
        w.start(new, (0, 0), 0, Some(Side::Front));
        w.finish(None, 1, Some(Side::Front));
        assert_eq!(w.links.len(), initial + 1);
        w.start(new, (0, 0), 0, None);
        w.finish(None, 0, Some(Side::Rear));
        assert_eq!(w.links.len(), initial);
        assert!(w.links.last().unwrap().cable.touches(a));
    }

    #[test]
    fn passive_front_patch_is_independent_from_rear() {
        let mut w = Wiring::reference();
        let initial = w.links.len();
        let a = Jack::Bay(Side::Front, Row::Bottom, 7);
        let b = Jack::Bay(Side::Front, Row::Top, 4);
        w.start(a, (0, 0), 0, None);
        assert!(!w.accepts(a));
        assert!(!w.accepts(w.links[0].cable.a));
        w.finish(Some(b), 0, None);
        assert_eq!(w.links.len(), initial + 1);
    }
}
