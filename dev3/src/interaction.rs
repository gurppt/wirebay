use crate::{
    cable::Cable,
    draw::Point,
    geometry::Layout,
    model::{Device, Jack, Port, Row, Side},
};

#[derive(Clone, Copy)]
pub struct Drag {
    pub fixed: Jack,
    pub tip: Point,
    pub color: usize,
    pub moving: Option<usize>,
}

pub struct Wiring {
    pub cables: Vec<Cable>,
    pub drag: Option<Drag>,
}

impl Wiring {
    pub fn reference() -> Self {
        Self {
            cables: vec![
                Cable {
                    a: Jack::Bay(Side::Rear, Row::Bottom, 7),
                    b: Jack::Unit(Device::Drawmer, Port::In(1)),
                    color: 0,
                },
                Cable {
                    a: Jack::Bay(Side::Rear, Row::Bottom, 5),
                    b: Jack::Unit(Device::Alesis, Port::In(1)),
                    color: 1,
                },
                Cable {
                    a: Jack::Bay(Side::Rear, Row::Bottom, 11),
                    b: Jack::Unit(Device::Behringer, Port::Line(1)),
                    color: 2,
                },
            ],
            drag: None,
        }
    }

    pub fn start(&mut self, jack: Jack, tip: Point) {
        let moving = self.cables.iter().position(|c| c.touches(jack));
        let (fixed, color) = if let Some(i) = moving {
            let cable = self.cables[i];
            (if cable.a == jack { cable.b } else { cable.a }, cable.color)
        } else {
            (jack, self.cables.len())
        };
        self.drag = Some(Drag {
            fixed,
            tip,
            color,
            moving,
        });
    }

    pub fn accepts(&self, jack: Jack) -> bool {
        self.drag.is_none_or(|drag| {
            drag.fixed.compatible(jack)
                && !self
                    .cables
                    .iter()
                    .enumerate()
                    .any(|(i, c)| Some(i) != drag.moving && c.touches(jack))
        })
    }

    pub fn finish(&mut self, layout: &Layout, point: Option<Point>) {
        let Some(drag) = self.drag else {
            return;
        };
        // The original cord stays intact until a valid drop or explicit unplug.
        if let Some(point) = point {
            if let Some(jack) = layout.hit(point).filter(|&j| self.accepts(j)) {
                let cable = Cable {
                    a: drag.fixed,
                    b: jack,
                    color: drag.color,
                };
                if let Some(i) = drag.moving {
                    self.cables[i] = cable;
                } else {
                    self.cables.push(cable);
                }
            } else if layout.background(point)
                && let Some(i) = drag.moving
            {
                self.cables.remove(i);
            }
        }
        self.drag = None;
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
    use crate::model::Bay;

    #[test]
    fn occupied_and_invalid_drops_preserve_cords_but_background_unplugs() {
        let layout = Layout::new(&Bay::reference(), Side::Rear);
        let mut w = Wiring::reference();
        let initial = w.cables.len();
        let old = w.cables[0];
        let a = Jack::Unit(Device::Alesis, Port::Out(2));
        let b = Jack::Unit(Device::Drawmer, Port::In(2));
        w.start(a, layout.anchor(a));
        assert!(!w.accepts(old.b));
        assert!(!w.accepts(Jack::Unit(Device::Drawmer, Port::Out(1))));
        w.finish(&layout, Some(layout.anchor(b)));
        assert_eq!(w.cables.len(), initial + 1);
        for drop in [
            None,
            Some((5, 5)),
            Some(layout.anchor(a)),
            Some(layout.anchor(b)),
        ] {
            w.start(old.a, layout.anchor(old.a));
            w.finish(&layout, drop);
            assert_eq!(w.cables[0], old);
        }
        w.start(old.a, layout.anchor(old.a));
        let new = Jack::Bay(Side::Rear, Row::Top, 12);
        w.finish(&layout, Some(layout.anchor(new)));
        assert!(w.cables[0].touches(new));
        assert_eq!(w.cables[0].color, old.color);
        w.start(new, layout.anchor(new));
        w.finish(&layout, Some((-5, -5)));
        assert_eq!(w.cables.len(), initial);
        assert!(w.cables.last().unwrap().touches(a));
    }

    #[test]
    fn passive_front_patch_is_independent_from_rear() {
        let mut w = Wiring::reference();
        let initial = w.cables.len();
        let layout = Layout::new(&Bay::reference(), Side::Front);
        let a = Jack::Bay(Side::Front, Row::Bottom, 7);
        let b = Jack::Bay(Side::Front, Row::Top, 4);
        w.start(a, layout.anchor(a));
        assert!(!w.accepts(a));
        assert!(!w.accepts(w.cables[0].a));
        w.finish(&layout, Some(layout.anchor(b)));
        assert_eq!(w.cables.len(), initial + 1);
    }
}
