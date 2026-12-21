use crate::model::{Device, Port};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Model {
    Drawmer,
    Alesis,
    Umc1820,
    Samson,
    Delay,
    Reverb,
    Fuzz,
    Distortion,
}

pub const MODELS: [Model; 8] = [
    Model::Drawmer,
    Model::Alesis,
    Model::Umc1820,
    Model::Samson,
    Model::Delay,
    Model::Reverb,
    Model::Fuzz,
    Model::Distortion,
];

pub enum Faceplate {
    Stereo,
    Interface,
    Patchbay,
    Pedal { front: [Port; 2] },
}

pub struct Definition {
    pub title: &'static str,
    pub short: &'static str,
    pub color: u32,
    pub face: Faceplate,
}

impl Model {
    pub fn definition(self) -> Definition {
        use Faceplate::*;
        let pedal = |title, color| Definition {
            title,
            short: title,
            color,
            face: Pedal {
                front: [Port::Out(1), Port::In(1)],
            },
        };
        match self {
            Self::Drawmer => Definition {
                title: "Drawmer DL241",
                short: "DL241",
                color: 0x385e7c,
                face: Stereo,
            },
            Self::Alesis => Definition {
                title: "Alesis 3630",
                short: "3630",
                color: 0x84554b,
                face: Stereo,
            },
            Self::Umc1820 => Definition {
                title: "Behringer UMC1820",
                short: "UMC1820",
                color: 0x625781,
                face: Interface,
            },
            Self::Samson => Definition {
                title: "Samson S-Patch Plus",
                short: "Samson",
                color: 0x384f65,
                face: Patchbay,
            },
            Self::Delay => pedal("Delay", 0x32706f),
            Self::Reverb => pedal("Reverb", 0x794e70),
            Self::Fuzz => pedal("Fuzz", 0x926227),
            Self::Distortion => pedal("Distortion", 0x953e43),
        }
    }
}

// Stable identities of the six units wired or placed in the initial scene.
pub mod initial {
    use super::{Device, Model};
    pub const SAMSON: Device = Device::Native(1, Model::Samson);
    pub const UMC: Device = Device::Native(2, Model::Umc1820);
    pub const DRAWMER: Device = Device::Native(3, Model::Drawmer);
    pub const ALESIS: Device = Device::Native(4, Model::Alesis);
    pub const DELAY: Device = Device::Native(5, Model::Delay);
    pub const REVERB: Device = Device::Native(6, Model::Reverb);
    pub const NEXT: u32 = 7;
}
