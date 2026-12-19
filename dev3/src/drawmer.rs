use crate::draw::{Bitmap, Font, Point, Rect, rgb};
use crate::panel;

const TITLE: &str = "Drawmer DL241";
const MARGIN: i32 = 20;
const PAIR_GAP: i32 = 12;
const JACK_TOP: i32 = 50;
const HEIGHT: i32 = 86;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Front,
    Rear,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "FRONT",
            Self::Rear => "REAR",
        }
    }

    fn ports(self) -> [Port; 4] {
        use Port::*;
        // Front is a grouped I/O overview. Rear follows the physical Jack model.
        match self {
            Self::Front => [In1, In2, Out1, Out2],
            Self::Rear => [Out2, In2, Out1, In1],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    In1,
    In2,
    Out1,
    Out2,
}

impl Port {
    pub fn id(self) -> &'static str {
        match self {
            Self::In1 => "IN01",
            Self::In2 => "IN02",
            Self::Out1 => "OUT01",
            Self::Out2 => "OUT02",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::In1 => "IN 1",
            Self::In2 => "IN 2",
            Self::Out1 => "OUT 1",
            Self::Out2 => "OUT 2",
        }
    }
}

pub struct Drawmer {
    cell: i32,
    width: i32,
}

impl Drawmer {
    pub fn new() -> Self {
        let cell = Side::Rear
            .ports()
            .map(|port| Font::Label.width(port.label()))
            .into_iter()
            .max()
            .unwrap()
            .max(panel::SOCKET)
            + 18;
        let width = 2 * MARGIN + 4 * cell + PAIR_GAP;
        debug_assert!(width >= 2 * MARGIN + Font::Title.width(TITLE) + 36);
        Self { cell, width }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, HEIGHT)
    }

    fn jacks(&self, side: Side) -> [(Port, Rect); 4] {
        let ports = side.ports();
        std::array::from_fn(|i| {
            let center = MARGIN + self.cell * i as i32 + PAIR_GAP * (i / 2) as i32 + self.cell / 2;
            let size = panel::SOCKET;
            (ports[i], Rect::new(center - size / 2, JACK_TOP, size, size))
        })
    }

    pub fn hit(&self, side: Side, at: Point) -> Option<Port> {
        self.jacks(side)
            .into_iter()
            .find(|(_, jack)| jack.contains(at))
            .map(|(port, _)| port)
    }

    pub fn draw(&self, side: Side, hover: Option<Port>) -> Bitmap {
        let mut face = panel::chassis(self.bounds(), side);
        face.text((MARGIN + 4, 10), TITLE, Font::Title, rgb(0x112131));
        face.text((MARGIN + 3, 8), TITLE, Font::Title, rgb(0xfff4dc));
        for (port, jack) in self.jacks(side) {
            let active = hover == Some(port);
            let color = if active { rgb(0xffce68) } else { rgb(0xf0f6f5) };
            let label_x = jack.x + (jack.w - Font::Label.width(port.label())) / 2;
            face.text((label_x, 32), port.label(), Font::Label, color);
            panel::socket(&mut face, jack, side, active);
        }
        face
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_front_and_physical_rear_point_to_the_same_connections() {
        let drawmer = Drawmer::new();
        let front = drawmer.jacks(Side::Front);
        let rear = drawmer.jacks(Side::Rear);
        let ids = rear.map(|(port, _)| port.id());
        assert_eq!(ids, ["OUT02", "IN02", "OUT01", "IN01"]);
        assert_eq!(
            front.map(|(port, _)| port.id()),
            ["IN01", "IN02", "OUT01", "OUT02"]
        );
        for (port, projected) in front {
            let (_, jack) = rear.into_iter().find(|&(p, _)| p == port).unwrap();
            assert_eq!(
                drawmer.hit(Side::Front, (projected.x, projected.y)),
                Some(port)
            );
            assert_eq!(drawmer.hit(Side::Rear, (jack.x, jack.y)), Some(port));
            assert_eq!(drawmer.hit(Side::Rear, (jack.right(), jack.y)), None);
        }
    }
}
