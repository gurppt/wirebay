//! Presentation and interactions for declarative paths.
use crate::{
    document::{Definition, Role},
    layout::{p, P},
};
pub use wirebay::model_relation::Behavior;
use wirebay::model_relation::Relation;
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
    pub condition: String,
    pub undo: Vec<Vec<Relation>>,
    pub drag_from: bool,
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
            enabled: true,
            condition: String::new(),
            undo: Vec::new(),
            drag_from: false,
        }
    }
}
impl RelationEditor {
    pub fn graph_wire(from: P, to: P, horizontal: bool, index: usize) -> [P; 4] {
        let offset = (index as f64 % 7. - 3.) * 4.;
        if horizontal {
            let rail = (from.y + to.y) * 0.5 + offset;
            [from, p(from.x, rail), p(to.x, rail), to]
        } else {
            let rail = (from.x + to.x) * 0.5 + offset;
            [from, p(rail, from.y), p(rail, to.y), to]
        }
    }

    pub fn pick_port(
        &mut self,
        model: &mut Definition,
        id: &str,
        role: Role,
        release: bool,
    ) -> Result<(), String> {
        match role {
            Role::Input if !release => {
                self.drag_from = true;
                self.from = Some(id.into());
                self.to = None;
                self.behavior = Behavior::Through;
                self.enabled = true;
                self.condition.clear();
                self.selected = None;
            }
            Role::Output if self.from.is_some() && self.to.as_deref() != Some(id) => {
                self.to = Some(id.into());
                let from = self.from.as_deref().unwrap();
                if let Some(index) = model
                    .relations
                    .iter()
                    .position(|route| route.from == from && route.to == id)
                {
                    self.pick(model, index);
                } else {
                    self.action(model, 3)?;
                }
            }
            _ => (),
        }
        Ok(())
    }

    pub fn remember(&mut self, before: Vec<Relation>, model: &Definition) {
        if before == model.relations {
            return;
        }
        if self.undo.len() == 32 {
            self.undo.remove(0);
        }
        self.undo.push(before);
    }

    pub fn generate_defaults(&mut self, d: &mut Definition) -> Result<(), String> {
        if !d.relations.is_empty() || !d.series_inserts.is_empty() {
            return Err("Le modèle contient déjà des routes ou des inserts".into());
        }
        let ports = |role| {
            d.sockets
                .iter()
                .filter(|s| s.role == role)
                .collect::<Vec<_>>()
        };
        let inputs = ports(Role::Input);
        let outputs = ports(Role::Output);
        let side = |socket: &crate::document::Socket| {
            let label = socket.label.to_ascii_uppercase();
            match label
                .split(|c: char| !c.is_ascii_alphanumeric())
                .next_back()
            {
                Some("L" | "LEFT") => Some(0),
                Some("R" | "RIGHT") => Some(1),
                _ => None,
            }
        };
        let main = |socket: &crate::document::Socket| {
            let label = format!("{} {}", socket.label, socket.group).to_ascii_lowercase();
            ![
                "sidechain",
                "side chain",
                "side-chain",
                "aux",
                "key",
                "insert",
            ]
            .iter()
            .any(|term| label.contains(term))
        };
        let mut routes = Vec::new();
        if inputs.len() == 1 && outputs.len() == 1 && main(inputs[0]) && main(outputs[0]) {
            routes.push((inputs[0].id.clone(), outputs[0].id.clone()));
        } else if inputs.len() == 2
            && outputs.len() == 2
            && inputs.iter().chain(&outputs).all(|s| main(s))
            && side(inputs[0])
                .zip(side(inputs[1]))
                .is_some_and(|(a, b)| a != b)
            && side(outputs[0])
                .zip(side(outputs[1]))
                .is_some_and(|(a, b)| a != b)
        {
            for input in inputs {
                let out = outputs
                    .iter()
                    .find(|socket| side(socket) == side(input))
                    .unwrap();
                routes.push((input.id.clone(), out.id.clone()));
            }
        } else {
            return Err("Sélectionner manuellement les routes principales de ce modèle".into());
        }
        for (from, to) in routes {
            d.add_relation(Relation {
                from,
                to,
                behavior: Behavior::Through,
                condition: String::new(),
                enabled: true,
            })?;
        }
        Ok(())
    }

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
                    self.condition = r.condition.clone();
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
        let before = matches!(n, 3 | 4 | 7).then(|| d.relations.clone());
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
                    condition: self.condition.clone(),
                    enabled: self.behavior != Behavior::Switch || self.enabled,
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
                r.enabled = self.behavior != Behavior::Switch || self.enabled;
                r.condition = self.condition.clone();
            }
            _ => (),
        }
        if let Some(before) = before {
            self.remember(before, d);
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
        let mut model = doc
            .device(crate::document::reference_unit("DL241"))
            .unwrap()
            .clone();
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
        assert!(doc
            .device(crate::document::reference_unit("DL241"))
            .unwrap()
            .relations
            .is_empty());
    }
}

#[test]
fn graph_creates_and_removes_a_draft_route_without_touching_the_document() {
    let doc = crate::document::Document::studio();
    let unit = crate::document::reference_unit("DL241");
    let mut definition = doc.device(unit).unwrap().clone();
    let original = definition.relations.len();
    let mut editor = RelationEditor::default();
    editor
        .pick_port(&mut definition, "in1", Role::Input, false)
        .unwrap();
    editor
        .pick_port(&mut definition, "out1", Role::Output, true)
        .unwrap();
    assert!(definition.relations.last().unwrap().enabled);
    assert_eq!(definition.relations.len(), original + 1);
    editor.action(&mut definition, 4).unwrap();
    assert_eq!(definition.relations.len(), original);
    assert_eq!(doc.device(unit).unwrap().relations, definition.relations);
}

#[test]
fn default_route_generation_pairs_stereo_and_leaves_sidechain_to_edit() {
    let mut definition = Definition::new("Stéréo");
    for (label, role) in [
        ("IN L", Role::Input),
        ("IN R", Role::Input),
        ("OUT R", Role::Output),
        ("OUT L", Role::Output),
    ] {
        definition.add_series(label, 1, role, "TRS").unwrap();
        definition.sockets.last_mut().unwrap().label = label.into();
    }
    let mut editor = RelationEditor::default();
    editor.generate_defaults(&mut definition).unwrap();
    let pairs: Vec<_> = definition
        .relations
        .iter()
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();
    assert_eq!(pairs, [("user-1", "user-4"), ("user-2", "user-3")]);
    definition.relations.clear();
    definition
        .add_series("Sidechain", 1, Role::Input, "TRS")
        .unwrap();
    assert!(editor.generate_defaults(&mut definition).is_err());
    assert!(definition.relations.is_empty());
}
