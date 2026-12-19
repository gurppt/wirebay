use crate::{
    draw::{Font, Point, Rect},
    model::{Bay, Device, Jack, PAIRS, Port, Row, Side},
    panel::SOCKET,
    placement::{Layer, Placement, Rack},
};

const RAIL: i32 = 32;
const MARGIN: i32 = 20;
const PAIR_GAP: i32 = 12;
const PORTS: [Port; 4] = [Port::Out(2), Port::In(2), Port::Out(1), Port::In(1)];
const EDGE: i32 = 6;
const GAP: i32 = 4;
pub const TITLE: i32 = 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Rack(usize),
    Device(Device),
}

pub struct RackGeometry {
    pub bounds: Rect,
    pub title: Rect,
}

impl RackGeometry {
    // Measure and position with the same cursor, including the empty drop target.
    pub fn slots<'a>(
        rack: &'a Rack,
        layout: &'a Layout,
    ) -> impl Iterator<Item = (Device, Rect)> + 'a {
        let (x, y) = rack.origin;
        let mut top = y + TITLE + 2;
        rack.devices.iter().map(move |&device| {
            let size = layout.rect(device);
            let slot = Rect::new(x + EDGE, top, size.w, size.h);
            top = slot.bottom() + GAP;
            (device, slot)
        })
    }

    pub fn measure(rack: &Rack, layout: &Layout) -> Self {
        let (x, y) = rack.origin;
        let mut w = 256;
        let mut bottom = y + TITLE + 28;
        for (_, slot) in Self::slots(rack, layout) {
            w = w.max(slot.w + EDGE * 2);
            bottom = slot.bottom();
        }
        Self {
            bounds: Rect::new(x, y, w, bottom + EDGE - y),
            title: Rect::new(x, y, w, TITLE),
        }
    }
}

pub struct Section {
    pub device: Device,
    pub rect: Rect,
}

pub struct Module {
    pub device: Device,
    pub title: &'static str,
    pub rect: Rect,
    ports: Vec<(Port, Rect)>,
}

impl Module {
    fn new(device: Device, title: &'static str, side: Side) -> Self {
        let cell = Font::Label.width("OUT 2").max(SOCKET) + 18;
        let width = 2 * MARGIN + (4 * cell + PAIR_GAP).max(Font::Title.width(title) + 36);
        let mut ports = Vec::new();
        if side == Side::Rear {
            for (i, port) in PORTS.into_iter().enumerate() {
                let x = MARGIN + cell * i as i32 + PAIR_GAP * (i / 2) as i32 + cell / 2;
                ports.push((port, socket(x, 62)));
            }
        }
        Self {
            device,
            title,
            rect: Rect::new(0, 0, width, 86),
            ports,
        }
    }

    fn interface(side: Side) -> Self {
        let mut ports = Vec::new();
        match side {
            Side::Rear => {
                for i in 0..10 {
                    ports.push((Port::Out(10 - i), socket(42 + i32::from(i) * 43, 62)));
                }
                for i in 0..6 {
                    ports.push((Port::Line(6 - i), socket(489 + i32::from(i) * 50, 62)));
                }
            }
            Side::Front => {
                for i in 0..2 {
                    ports.push((Port::In(i + 1), socket(50 + i32::from(i) * 60, 62)));
                    ports.push((Port::Phones(i + 1), socket(640 + i32::from(i) * 90, 62)));
                }
            }
        }
        Self {
            device: Device::Behringer,
            title: "Behringer UMC1820",
            rect: Rect::new(0, 0, 784, 86),
            ports,
        }
    }

    pub fn ports(&self) -> impl Iterator<Item = (Port, Rect)> + '_ {
        self.ports.iter().copied()
    }
}

fn socket(x: i32, y: i32) -> Rect {
    Rect::new(x - SOCKET / 2, y - SOCKET / 2, SOCKET, SOCKET)
}

pub struct Layout {
    pub side: Side,
    pub bay: Rect,
    pub sections: Vec<Section>,
    pub modules: [Module; 3],
    pub pitch: i32,
    pub placement: Placement,
}

impl Layout {
    pub fn new(bay: &Bay, side: Side) -> Self {
        let pitch = bay
            .rows
            .iter()
            .flatten()
            .map(|label| Font::Point.width(&label.point) + 4)
            .max()
            .unwrap()
            .max(SOCKET + 6);
        let bounds = Rect::new(0, 0, RAIL * 2 + pitch * PAIRS as i32, 216);
        let mut layout = Self {
            side,
            bay: bounds,
            pitch,
            placement: Placement::reference(),
            sections: Vec::new(),
            modules: [
                Module::new(Device::Alesis, "Alesis 3630", side),
                Module::new(Device::Drawmer, "Drawmer DL241", side),
                Module::interface(side),
            ],
        };
        for (row, y) in [(Row::Top, 34), (Row::Bottom, 190)] {
            let mut start = 0;
            for group in bay.rows[row as usize].chunk_by(|a, b| a.device == b.device) {
                let end = start + group.len();
                let x = layout.x(start + 1).min(layout.x(end)) - pitch / 2;
                layout.sections.push(Section {
                    device: group[0].device,
                    rect: Rect::new(x + 1, y, pitch * group.len() as i32 - 2, 20),
                });
                start = end;
            }
        }
        layout.placement.racks[1].origin.1 = layout.rack(0).bounds.bottom() + 8;
        layout.arrange();
        layout
    }

    pub fn rack(&self, index: usize) -> RackGeometry {
        RackGeometry::measure(&self.placement.racks[index], self)
    }

    pub fn rect(&self, device: Device) -> Rect {
        if device == Device::Samson {
            self.bay
        } else {
            self.modules
                .iter()
                .find(|m| m.device == device)
                .unwrap()
                .rect
        }
    }

    pub fn position(&mut self, device: Device, (x, y): Point) {
        let rect = if device == Device::Samson {
            &mut self.bay
        } else {
            &mut self
                .modules
                .iter_mut()
                .find(|m| m.device == device)
                .unwrap()
                .rect
        };
        rect.x = x;
        rect.y = y;
    }

    pub fn arrange(&mut self) {
        for i in 0..self.placement.layers.len() {
            match self.placement.layers[i] {
                Layer::Free(d, at) => self.position(d, at),
                Layer::Rack(r) => {
                    let rack = &self.placement.racks[r];
                    let mut slots = [None; 4];
                    for (dst, slot) in slots.iter_mut().zip(RackGeometry::slots(rack, self)) {
                        *dst = Some(slot);
                    }
                    for (d, slot) in slots.into_iter().flatten() {
                        self.position(d, (slot.x, slot.y));
                    }
                }
            }
        }
    }

    pub fn pick(&self, point: Point) -> Option<Pick> {
        for &layer in self.placement.layers.iter().rev() {
            match layer {
                Layer::Free(d, _) if self.rect(d).contains(point) => return Some(Pick::Device(d)),
                Layer::Rack(i) => {
                    let rack = self.rack(i);
                    if rack.title.contains(point) {
                        return Some(Pick::Rack(i));
                    }
                    if rack.bounds.contains(point) {
                        return self.placement.racks[i]
                            .devices
                            .iter()
                            .copied()
                            .find(|&d| self.rect(d).contains(point))
                            .map(Pick::Device);
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub fn bay_local(&self, point: Point) -> Point {
        (point.0 - self.bay.x, point.1 - self.bay.y)
    }

    pub fn name_limit(&self, device: Device) -> usize {
        self.sections
            .iter()
            .filter(|s| s.device == device)
            .map(|s| ((s.rect.w - 6) / Font::Label.width("M")) as usize)
            .min()
            .unwrap()
            .min(12)
    }

    pub fn x(&self, pair: usize) -> i32 {
        let column = match self.side {
            Side::Front => pair - 1,
            Side::Rear => PAIRS - pair,
        };
        RAIL + self.pitch * column as i32 + self.pitch / 2
    }

    pub fn switch(&self, pair: usize) -> Rect {
        Rect::new(self.x(pair) - 10, 119, 20, 24)
    }

    pub fn socket(&self, row: Row, pair: usize) -> Rect {
        socket(
            self.x(pair),
            match row {
                Row::Top => 89,
                Row::Bottom => 174,
            },
        )
    }

    pub fn jacks(&self) -> impl Iterator<Item = (Jack, Rect)> + '_ {
        let bay = [Row::Top, Row::Bottom].into_iter().flat_map(move |row| {
            (1..=PAIRS).map(move |n| {
                (
                    Jack::Bay(self.side, row, n),
                    self.socket(row, n).translated((self.bay.x, self.bay.y)),
                )
            })
        });
        bay.chain(self.modules.iter().flat_map(|m| {
            m.ports().map(|(port, rect)| {
                (
                    Jack::Unit(m.device, port),
                    rect.translated((m.rect.x, m.rect.y)),
                )
            })
        }))
    }

    pub fn hit(&self, point: Point) -> Option<Jack> {
        let Pick::Device(device) = self.pick(point)? else {
            return None;
        };
        self.jacks()
            .find(|(jack, rect)| {
                if !rect.contains(point)
                    || match jack {
                        Jack::Bay(..) => device != Device::Samson,
                        Jack::Unit(d, _) => device != *d,
                    }
                {
                    return false;
                }
                let dx = 2 * (point.0 - rect.x) + 1 - SOCKET;
                let dy = 2 * (point.1 - rect.y) + 1 - SOCKET;
                dx * dx + dy * dy <= SOCKET * SOCKET
            })
            .map(|(jack, _)| jack)
    }

    pub fn anchor(&self, jack: Jack) -> Point {
        self.jacks().find(|(id, _)| *id == jack).unwrap().1.center()
    }

    pub fn background(&self, point: Point) -> bool {
        self.pick(point).is_none()
            && !(0..self.placement.racks.len()).any(|i| self.rack(i).bounds.contains(point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_mirror_pairs_and_expose_only_their_physical_ports() {
        let bay = Bay::reference();
        let rear = Layout::new(&bay, Side::Rear);
        let front = Layout::new(&bay, Side::Front);
        assert_eq!(front.jacks().count(), 52);
        assert_eq!(rear.jacks().count(), 72);
        let top = front.anchor(Jack::Bay(Side::Front, Row::Top, 1));
        let bottom = rear.anchor(Jack::Bay(Side::Rear, Row::Bottom, 1));
        assert_eq!(rear.hit(top).unwrap().id(), "rear-top-24");
        assert_eq!(front.hit(bottom).unwrap().id(), "front-bottom-24");
        for layout in [&front, &rear] {
            for (id, rect) in layout.jacks() {
                assert_eq!(id.side(), layout.side);
                assert_eq!(layout.hit(rect.center()), Some(id));
                if layout.side == Side::Front
                    && let Jack::Unit(d, _) = id
                {
                    assert_eq!(d, Device::Behringer);
                }
            }
        }
    }

    #[test]
    fn independent_strips_fit_at_native_resolution() {
        let bay = Bay::reference();
        for side in [Side::Front, Side::Rear] {
            let layout = Layout::new(&bay, side);
            assert!(layout.rack(0).bounds.w <= 800);
            assert_eq!(layout.sections.len(), 4 + 5);
            for section in &layout.sections {
                assert!(
                    bay.names[section.device as usize].len() <= layout.name_limit(section.device)
                );
            }
            for row in [Row::Top, Row::Bottom] {
                for n in 1..=PAIRS {
                    let label = &bay.rows[row as usize][n - 1];
                    let y = if row == Row::Top { 40 } else { 200 };
                    let strip = layout
                        .sections
                        .iter()
                        .find(|s| s.rect.contains((layout.x(n), y)))
                        .unwrap();
                    assert_eq!(strip.device, label.device);
                }
            }
        }
    }
}
