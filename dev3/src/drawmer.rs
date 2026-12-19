use crate::draw::{Bitmap, Point, Rect, rgb, text_width};

const TITLE: &str = "Drawmer DL241";
const MARGIN: i32 = 12;
const PAIR_GAP: i32 = 12;
const SOCKET: i32 = 16;
const JACK_TOP: i32 = 45;
const HEIGHT: i32 = 79;
// Extracted from the Wirebay atlas, port.trs, 16 × 16 RGBA.
const TRS: &[u8; 1024] = include_bytes!("../assets/port-trs.rgba");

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
        // The Jack variant has outputs before inputs and CH 2 before CH 1
        // as seen from the rear. Front projects those same jacks through the chassis.
        match self {
            Self::Front => [In1, Out1, In2, Out2],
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
            .map(|port| text_width(port.label(), 1))
            .into_iter()
            .max()
            .unwrap()
            .max(SOCKET)
            + 18;
        let width = 2 * MARGIN + 4 * cell + PAIR_GAP;
        debug_assert!(width >= 2 * MARGIN + text_width(TITLE, 2) + text_width("FRONT", 1) + 8);
        Self { cell, width }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, HEIGHT)
    }

    fn jacks(&self, side: Side) -> [(Port, Rect); 4] {
        let ports = side.ports();
        std::array::from_fn(|i| {
            let i = i as i32;
            let center = MARGIN + self.cell * i + PAIR_GAP * (i / 2) + self.cell / 2;
            (
                ports[i as usize],
                Rect::new(center - SOCKET / 2, JACK_TOP, SOCKET, SOCKET),
            )
        })
    }

    pub fn hit(&self, side: Side, at: Point) -> Option<Port> {
        self.jacks(side)
            .into_iter()
            .find(|(_, jack)| jack.contains(at))
            .map(|(port, _)| port)
    }

    pub fn draw(&self, side: Side, hover: Option<Port>) -> Bitmap {
        let mut face = Bitmap::new(self.width as usize, HEIGHT as usize);
        let (body, edge, strip, ink) = match side {
            Side::Front => (0x414d5e, 0x7e8da4, 0x374354, 0xc3d0e0),
            Side::Rear => (0x394554, 0x718197, 0x303b4a, 0xd4deeb),
        };
        face.fill(self.bounds(), rgb(0x080c14));
        face.fill(Rect::new(1, 0, self.width - 2, HEIGHT - 1), rgb(edge));
        face.fill(Rect::new(0, 1, self.width, HEIGHT - 3), rgb(edge));
        face.fill(Rect::new(1, 1, self.width - 2, HEIGHT - 3), rgb(body));
        face.fill(Rect::new(2, HEIGHT - 2, self.width - 4, 1), rgb(0x253040));
        face.text((MARGIN, 5), TITLE, 2, true, rgb(0xf2f5fa));
        face.text(
            (self.width - MARGIN - text_width(side.name(), 1), 11),
            side.name(),
            1,
            false,
            rgb(ink),
        );

        for (pair, name) in match side {
            Side::Front => ["CH 1", "CH 2"],
            Side::Rear => ["CH 2", "CH 1"],
        }
        .into_iter()
        .enumerate()
        {
            let x = MARGIN + pair as i32 * (2 * self.cell + PAIR_GAP);
            face.fill(Rect::new(x, 31, 2 * self.cell, 44), rgb(strip));
            face.fill(Rect::new(x, 31, 2 * self.cell, 1), rgb(edge));
            face.text((x + 5, 62), name, 1, false, rgb(0xa6b5c8));
            if side == Side::Front {
                draw_controls(&mut face, x + 36);
            }
        }

        for (port, jack) in self.jacks(side) {
            let active = hover == Some(port);
            let color = if active { rgb(0x9ae6dc) } else { rgb(ink) };
            let label_x = jack.x + (SOCKET - text_width(port.label(), 1)) / 2;
            face.text((label_x, 32), port.label(), 1, false, color);
            if active {
                face.fill(
                    Rect::new(jack.x - 1, jack.y - 1, SOCKET + 2, SOCKET + 2),
                    color,
                );
                face.fill(jack, rgb(strip));
            }
            match side {
                Side::Rear => {
                    for (i, rgba) in TRS.as_chunks::<4>().0.iter().enumerate() {
                        face.rgba(jack.x + i as i32 % SOCKET, jack.y + i as i32 / SOCKET, rgba);
                    }
                }
                Side::Front => draw_projection(&mut face, jack, color),
            }
        }
        face
    }
}

fn draw_projection(face: &mut Bitmap, jack: Rect, color: crate::draw::Pixel) {
    // Corner marks distinguish a projected jack from a physical socket.
    for (x, dx) in [(jack.x + 2, 1), (jack.right() - 3, -1)] {
        for (y, dy) in [(jack.y + 2, 1), (jack.bottom() - 3, -1)] {
            for i in 0..4 {
                *face.pixel(x + dx * i, y) = color;
                *face.pixel(x, y + dy * i) = color;
            }
        }
    }
    face.fill(Rect::new(jack.x + 7, jack.y + 7, 2, 2), color);
}

fn draw_controls(face: &mut Bitmap, x: i32) {
    for knob in [x, x + 11] {
        face.fill(Rect::new(knob, 64, 7, 7), rgb(0x1d2735));
        face.fill(Rect::new(knob + 1, 65, 5, 5), rgb(0x78879a));
        face.fill(Rect::new(knob + 3, 65, 1, 3), rgb(0xd1d8e1));
    }
    for i in 0..6 {
        face.fill(Rect::new(x + 23 + i * 4, 66, 3, 3), rgb(0x576c76));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_mirror_the_same_physical_connections() {
        let drawmer = Drawmer::new();
        let front = drawmer.jacks(Side::Front);
        let rear = drawmer.jacks(Side::Rear);
        let ids = rear.map(|(port, _)| port.id());
        assert_eq!(ids, ["OUT02", "IN02", "OUT01", "IN01"]);
        for ((port, projected), (physical, jack)) in front.into_iter().zip(rear.into_iter().rev()) {
            assert_eq!(port, physical);
            assert_eq!(projected.x, drawmer.width - jack.right());
            assert_eq!(
                drawmer.hit(Side::Front, (projected.x, projected.y)),
                Some(port)
            );
            assert_eq!(drawmer.hit(Side::Rear, (jack.x, jack.y)), Some(port));
            assert_eq!(drawmer.hit(Side::Rear, (jack.right(), jack.y)), None);
        }
    }
}
