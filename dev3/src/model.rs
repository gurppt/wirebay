use Device::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Front,
    Rear,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Self::Front => Self::Rear,
            Self::Rear => Self::Front,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "FRONT",
            Self::Rear => "REAR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Mackie,
    Behringer,
    Drawmer,
    Alesis,
    Bss,
    Samson,
}

impl Device {
    pub fn color(self) -> u32 {
        match self {
            Mackie => 0x35685e,
            Behringer => 0x625781,
            Drawmer => 0x385e7c,
            Alesis => 0x84554b,
            Bss => 0x766038,
            Samson => 0x384f65,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Half,
    Thru,
}

impl Mode {
    pub fn next(self) -> Self {
        match self {
            Self::Normal => Self::Half,
            Self::Half => Self::Thru,
            Self::Thru => Self::Normal,
        }
    }
}

pub const PAIRS: usize = 24;

pub struct Label {
    pub device: Device,
    pub point: String,
}

pub struct Bay {
    pub rows: [[Label; PAIRS]; 2],
    pub modes: [Mode; PAIRS],
    pub names: [String; 5],
}

impl Bay {
    pub fn reference() -> Self {
        // Planned strip labels, independent of temporary patch cords. Index 0 = pair 01.
        let row = |r| {
            std::array::from_fn(|i| {
                let n = i + 1;
                let (device, kind, first) = match (r, n) {
                    (Row::Top, 1..=2) => (Alesis, "OUT", 1),
                    (Row::Top, 3..=4) => (Drawmer, "OUT", 3),
                    (Row::Top, 5..=12) => (Behringer, "OUT", 5),
                    (Row::Top, 13..=14) => (Mackie, "AUX", 13),
                    (Row::Top, 15..=16) => (Mackie, "ALT", 15),
                    (Row::Top, _) => (Mackie, "ACC", 17),
                    (Row::Bottom, 1..=4) => (Bss, "IN", 1),
                    (Row::Bottom, 5..=6) => (Alesis, "IN", 5),
                    (Row::Bottom, 7..=8) => (Drawmer, "IN", 7),
                    (Row::Bottom, 9..=16) => (Behringer, "IN", 9),
                    (Row::Bottom, _) => (Mackie, "IN", 17),
                };
                Label {
                    device,
                    point: format!("{kind} {}", n + 1 - first),
                }
            })
        };
        Self {
            rows: [row(Row::Top), row(Row::Bottom)],
            modes: std::array::from_fn(|i| match i {
                0..8 => Mode::Thru,
                8..16 => Mode::Normal,
                _ => Mode::Half,
            }),
            names: ["CR1604", "UMC1820", "DL241", "3630", "DPR404"].map(String::from),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    In(u8),
    Line(u8),
    Out(u8),
    Phones(u8),
}

impl Port {
    fn parts(self) -> (&'static str, u8) {
        match self {
            Self::In(n) => ("IN", n),
            Self::Line(n) => ("LINE", n),
            Self::Out(n) => ("OUT", n),
            Self::Phones(n) => ("PHONES", n),
        }
    }

    pub fn label(self) -> String {
        let (kind, n) = self.parts();
        format!("{kind} {n}")
    }

    fn input(self) -> bool {
        matches!(self, Self::In(_) | Self::Line(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jack {
    Bay(Side, Row, usize),
    Unit(Device, Port),
}

impl Jack {
    pub fn device(self) -> Device {
        match self {
            Self::Bay(..) => Samson,
            Self::Unit(d, _) => d,
        }
    }

    // Passive bay points can be used on either end of a distribution.
    pub fn source(self) -> bool {
        !matches!(self, Self::Unit(_, port) if port.input())
    }

    pub fn sink(self) -> bool {
        !matches!(self, Self::Unit(_, port) if !port.input())
    }

    pub fn side(self) -> Side {
        match self {
            Self::Bay(side, ..) => side,
            Self::Unit(Behringer, Port::In(_) | Port::Phones(_)) => Side::Front,
            Self::Unit(..) => Side::Rear,
        }
    }

    pub fn id(self) -> String {
        match self {
            Self::Bay(side, row, n) => format!("{side:?}-{row:?}-{n}").to_ascii_lowercase(),
            Self::Unit(_, port) => {
                let (kind, n) = port.parts();
                let prefix = if self.side() == Side::Front {
                    "front-"
                } else {
                    ""
                };
                format!("{prefix}{kind}{n:02}")
            }
        }
    }

    pub fn compatible(self, other: Self) -> bool {
        self != other
            && !matches!((self, other), (Self::Unit(_, a), Self::Unit(_, b)) if a.input() == b.input())
    }
}
