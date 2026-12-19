use crate::{
    draw::{Font, Point, Rect},
    model::{Bay, Device, Jack, PAIRS, Port, Row, Side},
    panel::SOCKET,
};

const RAIL: i32 = 32;
const MARGIN: i32 = 20;
const PAIR_GAP: i32 = 12;
const PORTS: [Port; 4] = [Port::Out2, Port::In2, Port::Out1, Port::In1];

pub struct Section {
    pub device: Device,
    pub rect: Rect,
}

pub struct Module {
    pub device: Device,
    pub title: &'static str,
    pub rect: Rect,
    cell: i32,
}

impl Module {
    fn new(device: Device, title: &'static str, origin: Point) -> Self {
        let cell = PORTS
            .iter()
            .map(|port| Font::Label.width(port.label()))
            .max()
            .unwrap()
            .max(SOCKET)
            + 18;
        let width = 2 * MARGIN + (4 * cell + PAIR_GAP).max(Font::Title.width(title) + 36);
        Self {
            device,
            title,
            rect: Rect::new(origin.0, origin.1, width, 86),
            cell,
        }
    }

    pub fn ports(&self) -> impl Iterator<Item = (Port, Rect)> + '_ {
        PORTS.into_iter().enumerate().map(|(i, port)| {
            let x = MARGIN + self.cell * i as i32 + PAIR_GAP * (i / 2) as i32 + self.cell / 2;
            (port, socket(x, 62))
        })
    }
}

fn socket(x: i32, y: i32) -> Rect {
    Rect::new(x - SOCKET / 2, y - SOCKET / 2, SOCKET, SOCKET)
}

pub struct Layout {
    pub side: Side,
    pub bay: Rect,
    pub sections: Vec<Section>,
    pub modules: [Module; 2],
    pub pitch: i32,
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
            sections: Vec::new(),
            modules: [
                Module::new(
                    Device::Alesis,
                    "Alesis 3630",
                    (bounds.w / 2 - 65, bounds.h + 38),
                ),
                Module::new(
                    Device::Drawmer,
                    "Drawmer DL241",
                    (bounds.w / 8, bounds.h + 162),
                ),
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
        layout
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
            (1..=PAIRS).map(move |n| (Jack::Bay(self.side, row, n), self.socket(row, n)))
        });
        bay.chain(
            self.modules
                .iter()
                .filter(|_| self.side == Side::Rear)
                .flat_map(|m| {
                    m.ports().map(|(port, rect)| {
                        (
                            Jack::Unit(m.device, port),
                            rect.translated((m.rect.x, m.rect.y)),
                        )
                    })
                }),
        )
    }

    pub fn hit(&self, point: Point) -> Option<Jack> {
        self.jacks()
            .find(|(_, rect)| {
                if !rect.contains(point) {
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
        !self.bay.contains(point) && !self.modules.iter().any(|m| m.rect.contains(point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_faces_mirror_pairs_but_never_project_unit_ports() {
        let bay = Bay::reference();
        let rear = Layout::new(&bay, Side::Rear);
        let front = Layout::new(&bay, Side::Front);
        assert_eq!(front.jacks().count(), 48);
        assert_eq!(rear.jacks().count(), 56);
        assert_eq!(rear.hit((front.x(1), 89)).unwrap().id(), "rear-top-24");
        assert_eq!(front.hit((rear.x(1), 174)).unwrap().id(), "front-bottom-24");
        for (id, rect) in rear.jacks() {
            assert_eq!(rear.hit(rect.center()), Some(id));
            if matches!(id, Jack::Unit(..)) {
                assert_eq!(front.hit(rect.center()), None);
            }
        }
    }

    #[test]
    fn independent_strips_fit_at_native_resolution() {
        let bay = Bay::reference();
        for side in [Side::Front, Side::Rear] {
            let layout = Layout::new(&bay, side);
            assert!(layout.bay.w <= 800);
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
