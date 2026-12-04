//! Identité locale indépendante du modèle, du nom et de la position.
use crate::document::Definition;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnitId(pub u32);

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BayWiring {
    #[default]
    SwitchedTrs,
    NormalHalfTrs,
    HalfThruTrs,
    NeutrikTrs,
    Px2000,
    XlrFeedthrough,
}

impl BayWiring {
    pub fn switched(&self) -> bool {
        *self != Self::XlrFeedthrough
    }

    pub fn legacy(&self) -> bool {
        *self == Self::SwitchedTrs
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum UnitKind {
    Hardware,
    Patchbay {
        pairs: usize,
        #[serde(default, skip_serializing_if = "BayWiring::legacy")]
        wiring: BayWiring,
    },
    Source {
        front: bool,
        instrument: Instrument,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Instrument {
    Synth,
    StereoSynth,
    Drum,
    Mpc,
    Guitar,
    Bass,
    Mic,
}

impl Instrument {
    pub const ALL: [Self; 7] = [
        Self::Synth,
        Self::StereoSynth,
        Self::Drum,
        Self::Mpc,
        Self::Guitar,
        Self::Bass,
        Self::Mic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Synth => "Synthétiseur",
            Self::StereoSynth => "Synthétiseur stéréo",
            Self::Drum => "Boîte à rythmes",
            Self::Mpc => "MPC",
            Self::Guitar => "Guitare",
            Self::Bass => "Basse",
            Self::Mic => "Micro",
        }
    }

    pub fn channels(self) -> usize {
        match self {
            Self::Drum | Self::Mpc => 4,
            Self::StereoSynth => 2,
            _ => 1,
        }
    }

    pub fn connector(self) -> &'static str {
        match self {
            Self::Mic => "XLRM",
            Self::Guitar | Self::Bass => "TS",
            _ => "TRS",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Instance {
    pub alias: String,
    pub name: String,
    pub kind: UnitKind,
    pub definition: Definition,
    pub library_key: String,
}
