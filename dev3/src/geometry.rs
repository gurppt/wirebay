use crate::{
    catalog::Faceplate,
    draw::{Font, Point, Rect},
    model::{Bay, Device, Jack, PAIRS, Port, Row, Side, Strip},
    panel::SOCKET,
    placement::{Layer, Placement, Rack},
};

const RAIL: i32 = 32;
const MARGIN: i32 = 20;
const PAIR_GAP: i32 = 12;
pub const CHANNEL_PORTS: [Port; 4] = [Port::Out(2), Port::In(2), Port::Out(1), Port::In(1)];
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
    pub strip: Strip,
    pub rect: Rect,
}

pub struct Module {
    pub device: Device,
    pub body: u32,
    pub title: String,
    pub panel: Option<crate::project::Panel>,
    pub rect: Rect,
    pub ports: Vec<(Port, Rect)>,
}

impl Module {
    pub fn channel_pair(device: Device, title: &str, side: Side) -> Self {
        let cell = Font::Label.width("OUT 2").max(SOCKET) + 18;
        let width = 2 * MARGIN + 4 * cell + PAIR_GAP;
        let title_limit = (width - 2 * MARGIN - 36) / Font::Title.width("M");
        let mut ports = Vec::new();
        if side == Side::Rear {
            for (i, port) in CHANNEL_PORTS.into_iter().enumerate() {
                let x = MARGIN + cell * i as i32 + PAIR_GAP * (i / 2) as i32 + cell / 2;
                ports.push((port, socket(x, 62)));
            }
        }
        Self {
            device,
            body: device.color(),
            title: title.chars().take(title_limit as usize).collect(),
            panel: None,
            rect: Rect::new(0, 0, width, 86),
            ports,
        }
    }

    pub fn native(device: Device, layout: &Layout) -> Self {
        let Device::Native(_, model) = device else {
            unreachable!()
        };
        let def = model.definition();
        let side = layout.side;
        let (rect, ports) = match def.face {
            Faceplate::Stereo => return Self::channel_pair(device, def.title, side),
            Faceplate::Interface => (Rect::new(0, 0, 784, 86), Self::interface(side)),
            Faceplate::Patchbay => (layout.bay_size, Vec::new()),
            Faceplate::Pedal { front } => {
                let width = 184;
                let ports = match side {
                    Side::Front => vec![
                        (front[0], socket(36, 62)),
                        (front[1], socket(width - 36, 62)),
                    ],
                    Side::Rear => Vec::new(),
                };
                (Rect::new(0, 0, width, 86), ports)
            }
        };
        Self {
            device,
            body: def.color,
            title: def.title.into(),
            panel: None,
            rect,
            ports,
        }
    }

    fn interface(side: Side) -> Vec<(Port, Rect)> {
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
                    ports.push((Port::Phones(i + 1), socket(644 + i32::from(i) * 80, 62)));
                }
            }
        }
        ports
    }

    pub fn ports(&self) -> impl Iterator<Item = (Port, Rect)> + '_ {
        self.ports.iter().copied()
    }
}

pub fn socket(x: i32, y: i32) -> Rect {
    Rect::new(x - SOCKET / 2, y - SOCKET / 2, SOCKET, SOCKET)
}

// Both placements use physical coordinates. Rear is authoritative; Front
// only needs its own stack and layer order while the views are unlinked.
pub struct Studio {
    pub placement: Placement,
    pub independent_front: Option<Placement>,
    pub rear: Layout,
    pub front: Layout,
}

impl Studio {
    pub fn new(bay: &Bay) -> Self {
        let mut studio = Self {
            placement: Placement::reference(),
            independent_front: None,
            rear: Layout::new(bay, Side::Rear),
            front: Layout::new(bay, Side::Front),
        };
        studio.sync_modules();
        studio.placement.racks[1].origin.1 =
            studio.rear.rack(&studio.placement, 0).bounds.bottom() + 8;
        studio.arrange();
        studio
    }

    pub fn sync_modules(&mut self) {
        for layout in [&mut self.front, &mut self.rear] {
            layout
                .modules
                .retain(|m| self.placement.devices().any(|d| d == m.device));
            for d in self.placement.devices() {
                if !layout.modules.iter().any(|m| m.device == d) {
                    layout.modules.push(Module::native(d, layout));
                }
            }
        }
    }

    pub fn layout(&self, side: Side) -> &Layout {
        match side {
            Side::Rear => &self.rear,
            Side::Front => &self.front,
        }
    }

    pub fn linked(&self) -> bool {
        self.independent_front.is_none()
    }

    pub fn placement_for(&self, side: Side) -> &Placement {
        match side {
            Side::Front => self.independent_front.as_ref().unwrap_or(&self.placement),
            Side::Rear => &self.placement,
        }
    }

    pub fn placement_for_mut(&mut self, side: Side) -> &mut Placement {
        match side {
            Side::Front => self
                .independent_front
                .as_mut()
                .unwrap_or(&mut self.placement),
            Side::Rear => &mut self.placement,
        }
    }

    pub fn bounds(&self, side: Side) -> Rect {
        let layout = self.layout(side);
        let placement = self.placement_for(side);
        let mut area = match placement.layers.first() {
            Some(&Layer::Rack(i)) => layout.rack(placement, i).bounds,
            Some(&Layer::Free(d, _)) => layout.rect(d),
            None => return Rect::new(0, 0, 1, 1),
        };
        for &layer in &placement.layers {
            let rect = match layer {
                Layer::Rack(i) => layout.rack(placement, i).bounds,
                Layer::Free(d, _) => layout.rect(d),
            };
            let x = area.x.min(rect.x);
            let y = area.y.min(rect.y);
            area = Rect::new(
                x,
                y,
                area.right().max(rect.right()) - x,
                area.bottom().max(rect.bottom()) - y,
            );
        }
        area.h += 12; // Include the loop below the last pair of sockets.
        area
    }

    pub fn preview(&mut self, side: Side, device: Device, at: Point) {
        if self.linked() || side == Side::Rear {
            self.rear.position(device, at);
        }
        if self.linked() || side == Side::Front {
            self.front.position(device, at);
        }
    }

    pub fn arrange(&mut self) {
        self.rear.arrange(&self.placement, &self.front);
        let front = self.independent_front.as_ref().unwrap_or(&self.placement);
        self.front.arrange(front, &self.rear);
    }
}

pub struct Layout {
    pub side: Side,
    pub bay_size: Rect,
    pub sections: Vec<Section>,
    pub modules: Vec<Module>,
    pub axis: i32,
    pub pitch: i32,
}

impl Layout {
    // Both faces have identical dimensions. Read sizes from the opposite
    // face so we can position the stack in place without allocating slots.
    fn arrange(&mut self, placement: &Placement, sizes: &Layout) {
        for &layer in &placement.layers {
            match layer {
                Layer::Free(d, at) => self.position(d, at),
                Layer::Rack(r) => {
                    for (d, slot) in RackGeometry::slots(&placement.racks[r], sizes) {
                        self.position(d, (slot.x, slot.y));
                    }
                }
            }
        }
    }

    fn new(bay: &Bay, side: Side) -> Self {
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
            bay_size: bounds,
            pitch,
            sections: Vec::new(),
            axis: bounds.w + EDGE * 2,
            modules: Vec::new(),
        };
        for (row, y) in [(Row::Top, 34), (Row::Bottom, 190)] {
            let mut start = 0;
            for group in bay.rows[row as usize].chunk_by(|a, b| a.strip == b.strip) {
                let end = start + group.len();
                let x = layout.x(start + 1).min(layout.x(end)) - pitch / 2;
                layout.sections.push(Section {
                    strip: group[0].strip,
                    rect: Rect::new(x + 1, y, pitch * group.len() as i32 - 2, 20),
                });
                start = end;
            }
        }
        layout
    }

    pub fn reflect(&self, mut rect: Rect) -> Rect {
        if self.side == Side::Front {
            rect.x = self.axis - rect.right();
        }
        rect
    }

    pub fn physical(&self, (x, y): Point) -> Point {
        (self.reflect(Rect::new(x, y, 1, 1)).x, y)
    }

    pub fn rack(&self, placement: &Placement, index: usize) -> RackGeometry {
        let rack = RackGeometry::measure(&placement.racks[index], self);
        RackGeometry {
            bounds: self.reflect(rack.bounds),
            title: self.reflect(rack.title),
        }
    }

    pub fn rect(&self, device: Device) -> Rect {
        self.modules
            .iter()
            .find(|m| m.device == device)
            .unwrap()
            .rect
    }

    fn position(&mut self, device: Device, (x, y): Point) {
        let x = self.reflect(Rect::new(x, y, self.rect(device).w, 1)).x;
        let rect = &mut self
            .modules
            .iter_mut()
            .find(|m| m.device == device)
            .unwrap()
            .rect;
        rect.x = x;
        rect.y = y;
    }

    pub fn pick(&self, placement: &Placement, point: Point) -> Option<Pick> {
        for &layer in placement.layers.iter().rev() {
            match layer {
                Layer::Free(d, _) if self.rect(d).contains(point) => return Some(Pick::Device(d)),
                Layer::Rack(i) => {
                    let rack = self.rack(placement, i);
                    if rack.title.contains(point) {
                        return Some(Pick::Rack(i));
                    }
                    if rack.bounds.contains(point) {
                        return placement.racks[i]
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

    pub fn name_limit(&self, strip: Strip) -> usize {
        self.sections
            .iter()
            .filter(|s| s.strip == strip)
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
        let bay = self
            .modules
            .iter()
            .filter(|m| m.device.is_bay())
            .flat_map(move |m| {
                [Row::Top, Row::Bottom].into_iter().flat_map(move |row| {
                    (1..=PAIRS).map(move |n| {
                        (
                            Jack::Bay(m.device, self.side, row, n),
                            self.socket(row, n).translated((m.rect.x, m.rect.y)),
                        )
                    })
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

    pub fn hit(&self, placement: &Placement, point: Point) -> Option<Jack> {
        let Pick::Device(device) = self.pick(placement, point)? else {
            return None;
        };
        self.jacks()
            .find(|(jack, rect)| {
                if !rect.contains(point) || jack.device() != device {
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

    pub fn background(&self, placement: &Placement, point: Point) -> bool {
        self.pick(placement, point).is_none()
            && !(0..placement.racks.len()).any(|i| self.rack(placement, i).bounds.contains(point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::initial::*;

    #[test]
    fn faces_mirror_pairs_and_expose_only_their_physical_ports() {
        let bay = Bay::reference();
        let studio = Studio::new(&bay);
        let rear = &studio.rear;
        let front = studio.layout(Side::Front);
        let placement = &studio.placement;
        assert_eq!(front.jacks().count(), 56);
        assert_eq!(rear.jacks().count(), 72);
        for device in [DELAY, REVERB] {
            assert_eq!(front.rect(device), front.reflect(rear.rect(device)));
            let out = Jack::Unit(device, Port::Out(1));
            let input = Jack::Unit(device, Port::In(1));
            assert_eq!(out.id(), "front-OUT01");
            assert_eq!(input.id(), "front-IN01");
            assert!(front.anchor(out).0 < front.anchor(input).0);
            assert!(!rear.jacks().any(|(jack, _)| jack.device() == device));
        }
        let top = front.anchor(Jack::Bay(SAMSON, Side::Front, Row::Top, 1));
        let bottom = rear.anchor(Jack::Bay(SAMSON, Side::Rear, Row::Bottom, 1));
        assert_eq!(rear.hit(placement, top).unwrap().id(), "rear-top-24");
        assert_eq!(
            front.hit(placement, bottom).unwrap().id(),
            "front-bottom-24"
        );
        for layout in [front, rear] {
            for (id, rect) in layout.jacks() {
                assert_eq!(id.side(), layout.side);
                assert_eq!(layout.hit(placement, rect.center()), Some(id));
                if layout.side == Side::Front
                    && let Jack::Unit(d, _) = id
                {
                    assert!(d == UMC || d.is_pedal());
                }
            }
        }
    }

    #[test]
    fn independent_strips_fit_at_native_resolution() {
        let bay = Bay::reference();
        let studio = Studio::new(&bay);
        for side in [Side::Front, Side::Rear] {
            let layout = studio.layout(side);
            assert!(layout.rack(&studio.placement, 0).bounds.w <= 800);
            assert_eq!(layout.sections.len(), 4 + 5);
            for section in &layout.sections {
                assert!(
                    bay.states[&SAMSON].names[section.strip as usize].len()
                        <= layout.name_limit(section.strip)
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
                    assert_eq!(strip.strip, label.strip);
                }
            }
        }
    }
}
