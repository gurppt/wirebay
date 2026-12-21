use crate::catalog::{Faceplate, Model, initial};
use std::collections::BTreeMap;
use wirebay::{document::Role, instance::UnitId};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Device {
    Native(u32, Model),
    Real(UnitId),
}

impl Device {
    pub fn is_pedal(self) -> bool {
        matches!(self, Self::Native(_, m) if matches!(m.definition().face, Faceplate::Pedal { .. }))
    }

    pub fn is_bay(self) -> bool {
        matches!(self, Self::Native(_, Model::Samson))
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Native(_, m) => m.definition().color,
            Self::Real(_) => 0x384f65,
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

// Printed strip legends do not refer to a particular installed unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strip {
    Mackie,
    Behringer,
    Drawmer,
    Alesis,
    Bss,
}

impl Strip {
    pub fn color(self) -> u32 {
        match self {
            Self::Mackie => 0x35685e,
            Self::Behringer => Model::Umc1820.definition().color,
            Self::Drawmer => Model::Drawmer.definition().color,
            Self::Alesis => Model::Alesis.definition().color,
            Self::Bss => 0x766038,
        }
    }
}

pub struct Label {
    pub strip: Strip,
    pub point: String,
}

pub struct BayState {
    pub modes: [Mode; PAIRS],
    pub names: [String; 5],
}

impl Default for BayState {
    fn default() -> Self {
        Self {
            modes: std::array::from_fn(|i| match i {
                0..8 => Mode::Thru,
                8..16 => Mode::Normal,
                _ => Mode::Half,
            }),
            names: ["CR1604", "UMC1820", "DL241", "3630", "DPR404"].map(String::from),
        }
    }
}

pub struct Bay {
    pub aliases: BTreeMap<Device, String>,
    pub rows: [[Label; PAIRS]; 2],
    pub states: BTreeMap<Device, BayState>,
}

impl Bay {
    pub fn name(&self, device: Device) -> String {
        if let Some(name) = self.aliases.get(&device) {
            return name.clone();
        }
        match device {
            Device::Real(_) => unreachable!("missing project alias"),
            Device::Native(id, model) => {
                let name = model.definition().short;
                if id < initial::NEXT {
                    name.into()
                } else {
                    format!("{name} #{id}")
                }
            }
        }
    }

    pub fn tag(&self, device: Device) -> String {
        if let Device::Native(id, _) = device
            && device.is_pedal()
            && !self.aliases.contains_key(&device)
        {
            return format!("#{id}");
        }
        self.name(device)
    }

    pub fn reference() -> Self {
        use Strip::*;
        // Planned strip labels, independent of temporary patch cords. Index 0 = pair 01.
        let row = |r| {
            std::array::from_fn(|i| {
                let n = i + 1;
                let (strip, kind, first) = match (r, n) {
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
                    strip,
                    point: format!("{kind} {}", n + 1 - first),
                }
            })
        };
        Self {
            aliases: Default::default(),
            rows: [row(Row::Top), row(Row::Bottom)],
            states: BTreeMap::from([(initial::SAMSON, BayState::default())]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Port {
    Socket(usize, Side, Role),
    In(u8),
    Line(u8),
    Out(u8),
    Phones(u8),
}

impl Port {
    fn parts(self) -> (&'static str, u8) {
        match self {
            Self::Socket(..) => ("PORT", 0),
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
        matches!(
            self,
            Self::In(_) | Self::Line(_) | Self::Socket(_, _, Role::Input)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jack {
    Bay(Device, Side, Row, usize),
    Unit(Device, Port),
}

impl Jack {
    pub fn device(self) -> Device {
        match self {
            Self::Bay(d, ..) | Self::Unit(d, _) => d,
        }
    }

    // Passive bay points can be used on either end of a distribution.
    pub fn source(self) -> bool {
        !matches!(self, Self::Unit(_, port) if port.input())
    }

    pub fn side(self) -> Side {
        match self {
            Self::Bay(_, side, ..) => side,
            Self::Unit(_, Port::Socket(_, side, _)) => side,
            Self::Unit(Device::Native(_, Model::Umc1820), Port::In(_) | Port::Phones(_)) => {
                Side::Front
            }
            Self::Unit(device, _) if device.is_pedal() => Side::Front,
            Self::Unit(..) => Side::Rear,
        }
    }

    pub fn id(self) -> String {
        match self {
            Self::Bay(_, side, row, n) => format!("{side:?}-{row:?}-{n}").to_ascii_lowercase(),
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
