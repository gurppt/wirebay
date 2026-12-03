//! Identité locale indépendante du modèle, du nom et de la position.
use crate::document::Definition;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnitId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum UnitKind {
    Hardware,
    Patchbay { pairs: usize },
    Source { front: bool, instrument: Instrument },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Instrument {
    Synth,
    Drum,
    Mpc,
    Guitar,
    Bass,
    Mic,
}

impl Instrument {
    pub const ALL: [Self; 6] = [
        Self::Synth,
        Self::Drum,
        Self::Mpc,
        Self::Guitar,
        Self::Bass,
        Self::Mic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Synth => "Synthétiseur",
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
            _ => 1,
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
