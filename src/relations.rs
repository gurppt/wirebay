//! Declarative internal paths for ordinary input/output terminals. Simulation consumes these in M5.
use crate::document::{Definition, Role};
use serde::{Deserialize, Serialize};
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
#[derive(Clone, Copy, PartialEq)]
pub enum RelationPage {
    List,
    Source,
    Destination,
}
pub struct RelationEditor {
    pub page: RelationPage,
    pub selected: Option<usize>,
    pub scroll: usize,
    pub from: Option<String>,
    pub to: Option<String>,
    pub behavior: Behavior,
    pub enabled: bool,
}
impl Default for RelationEditor {
    fn default() -> Self {
        Self {
            page: RelationPage::List,
            selected: None,
            scroll: 0,
            from: None,
            to: None,
            behavior: Behavior::Through,
            enabled: false,
        }
    }
}
impl RelationEditor {
    pub fn choices<'a>(
        &self,
        d: &'a Definition,
    ) -> impl Iterator<Item = &'a crate::document::Socket> {
        let role = if self.page == RelationPage::Source {
            Role::Input
        } else {
            Role::Output
        };
        d.sockets.iter().filter(move |p| p.role == role)
    }
    pub fn pick(&mut self, d: &Definition, row: usize) {
        match self.page {
            RelationPage::List => {
                if let Some(r) = d.relations.get(row) {
                    self.selected = Some(row);
                    self.from = Some(r.from.clone());
                    self.to = Some(r.to.clone());
                    self.behavior = r.behavior;
                    self.enabled = r.enabled;
                }
            }
            page => {
                let id = self.choices(d).nth(row).map(|p| p.id.clone());
                if let Some(id) = id {
                    if page == RelationPage::Source {
                        self.from = Some(id)
                    } else {
                        self.to = Some(id)
                    }
                    self.page = RelationPage::List;
                    self.scroll = 0;
                }
            }
        }
    }
    pub fn action(&mut self, d: &mut Definition, n: usize) -> Result<(), String> {
        match n {
            0 => {
                self.page = RelationPage::Source;
                self.scroll = 0
            }
            1 => {
                self.page = RelationPage::Destination;
                self.scroll = 0
            }
            2 => self.behavior = self.behavior.next(),
            3 => {
                let from = self.from.clone().ok_or("Choisir un depart")?;
                let to = self.to.clone().ok_or("Choisir une arrivee")?;
                d.add_relation(Relation {
                    from,
                    to,
                    behavior: self.behavior,
                    condition: String::new(),
                    enabled: self.enabled,
                })?;
                self.selected = Some(d.relations.len() - 1);
                self.page = RelationPage::List;
            }
            4 => {
                if let Some(i) = self.selected.take() {
                    d.relations.remove(i);
                }
                self.page = RelationPage::List;
                self.scroll = 0;
            }
            6 => self.enabled = !self.enabled,
            7 => {
                let i = self.selected.ok_or("Selectionner un chemin")?;
                let r = &mut d.relations[i];
                if self.from.as_ref() != Some(&r.from) || self.to.as_ref() != Some(&r.to) {
                    return Err("Selectionner le chemin a modifier dans la liste".into());
                }
                r.behavior = self.behavior;
                r.enabled = self.enabled;
            }
            _ => (),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn internal_path_menu_preserves_terminal_keys_across_rename_and_reload() {
        let doc = Document::studio();
        let mut model = doc.device("DL241").clone();
        let mut menu = RelationEditor::default();
        for action in [0, 1] {
            menu.action(&mut model, action).unwrap();
            menu.pick(&model, 0);
        }
        menu.action(&mut model, 3).unwrap();
        assert!(menu.action(&mut model, 3).is_err());
        let r = model.relations[0].clone();
        assert_eq!((&*r.from, &*r.to), ("in1", "out1"));
        assert!(model
            .check_relation(&Relation {
                from: r.to.clone(),
                ..r.clone()
            })
            .is_err());
        model
            .sockets
            .iter_mut()
            .find(|p| p.id == r.from)
            .unwrap()
            .label = "LEFT IN".into();
        let mut loaded: Definition =
            serde_json::from_slice(&serde_json::to_vec(&model).unwrap()).unwrap();
        loaded.validate().unwrap();
        assert_eq!(loaded.relations[0], r);
        menu.action(&mut loaded, 4).unwrap();
        assert!(loaded.relations.is_empty());
        model.sockets.retain(|p| p.id != r.from);
        assert!(model.validate().is_err());
        assert!(doc.device("DL241").relations.is_empty());
    }
}
