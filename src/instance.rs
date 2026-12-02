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
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Instance {
    pub alias: String,
    pub name: String,
    pub kind: UnitKind,
    pub definition: Definition,
    pub library_key: String,
}
