//! Declarative internal paths for ordinary input/output terminals.
use crate::document::{ConnectorKind, Definition, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SeriesInsert {
    pub socket: String,
    pub stage: InsertStage,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum InsertStage {
    Channel { inputs: Vec<String> },
    Bus { output: String },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Behavior {
    Through,
    Split,
    Mix,
    Switch,
    Control,
}
impl Behavior {
    pub fn next(self) -> Self {
        match self {
            Self::Through => Self::Split,
            Self::Split => Self::Mix,
            Self::Mix => Self::Switch,
            Self::Switch => Self::Control,
            Self::Control => Self::Through,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Through => "Passage",
            Self::Split => "Derivation",
            Self::Mix => "Mixage",
            Self::Switch => "Route commutable",
            Self::Control => "Controle (sans audio)",
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Relation {
    pub from: String,
    pub to: String,
    pub behavior: Behavior,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    #[serde(default)]
    pub enabled: bool,
}
impl Definition {
    pub(crate) fn validate_series_inserts(&self, inserts: &[SeriesInsert]) -> Result<(), String> {
        let mut jacks = BTreeSet::new();
        let mut input_stages = BTreeSet::new();
        let mut output_stages = BTreeSet::new();
        for insert in inserts {
            let jack = self
                .sockets
                .iter()
                .find(|socket| socket.id == insert.socket);
            if !jack
                .is_some_and(|s| s.role == Role::Insert && s.connector_kind() == ConnectorKind::Trs)
                || !jacks.insert(&insert.socket)
            {
                return Err(format!(
                    "Prise d’insert TRS invalide ou dupliquée / {}",
                    insert.socket
                ));
            }
            let (ports, role, stages) = match &insert.stage {
                InsertStage::Channel { inputs } => {
                    (inputs.as_slice(), Role::Input, &mut input_stages)
                }
                InsertStage::Bus { output } => (
                    std::slice::from_ref(output),
                    Role::Output,
                    &mut output_stages,
                ),
            };
            if ports.is_empty()
                || ports.iter().any(|id| {
                    !stages.insert(id)
                        || !self.sockets.iter().any(|s| &s.id == id && s.role == role)
                })
            {
                return Err(format!(
                    "Trajet d’insert absent ou dupliqué / {}",
                    insert.socket
                ));
            }
        }
        Ok(())
    }

    /// Add the missing manufacturer declarations from projects saved before insert simulation.
    pub fn upgrade_original_inserts(&mut self) {
        if self.name == "Mackie CR1604" && self.series_inserts.is_empty() {
            let inserts = crate::mackie::series_inserts();
            if self.validate_series_inserts(&inserts).is_ok() {
                self.series_inserts = inserts;
            }
        }
    }

    pub fn check_relation(&self, r: &Relation) -> Result<(), String> {
        for (id, role) in [(&r.from, Role::Input), (&r.to, Role::Output)] {
            if !self.sockets.iter().any(|s| &s.id == id && s.role == role) {
                return Err(format!("Terminal incompatible ou absent : {id}"));
            }
        }
        Ok(())
    }
    pub fn add_relation(&mut self, r: Relation) -> Result<(), String> {
        self.check_relation(&r)?;
        if self
            .relations
            .iter()
            .any(|other| other.from == r.from && other.to == r.to)
        {
            return Err("Ce chemin existe deja".into());
        }
        self.relations.push(r);
        Ok(())
    }
}
