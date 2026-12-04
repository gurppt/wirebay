//! Draft-only grouped port editing. References within a model always use socket IDs.
use crate::{
    document::Role,
    editor::{Editor, Field, CONNECTORS},
};
pub const PORT_ACTIONS: [&str; 6] = [
    "Label / prefixe de serie",
    "Affecter au groupe",
    "Changer le role",
    "Changer le connecteur",
    "Retirer les prises",
    "Revenir aux series",
];

impl Editor {
    pub fn select_ports(&mut self, row: usize, shift: bool, ctrl: bool) {
        if row >= self.draft.sockets.len() {
            return;
        }
        if !ctrl {
            self.selected.clear();
        }
        if shift {
            self.selected
                .extend(self.index.min(row)..=self.index.max(row));
        } else {
            if !self.selected.insert(row) {
                self.selected.remove(&row);
            }
            self.index = row;
        }
    }
    pub fn port_action(&mut self, index: usize) {
        if index == 5 {
            self.port_tools = false;
            return;
        }
        if self.selected.is_empty() {
            self.notice = "Selectionner au moins une prise".into();
            return;
        }
        let first = *self.selected.first().unwrap();
        let initial = &self.draft.sockets[first];
        let next_role = if initial.role == Role::Input {
            Role::Output
        } else {
            Role::Input
        };
        if matches!(index, 2 | 4)
            && self.selected.iter().any(|&i| {
                let p = &self.draft.sockets[i];
                (index == 4 || next_role != p.role)
                    && self
                        .draft
                        .relations
                        .iter()
                        .any(|r| r.from == p.id || r.to == p.id)
            })
        {
            self.notice = "Retirer d'abord le chemin interne qui utilise cette prise".into();
            return;
        }
        match index {
            0 => self.start(Field::Label),
            1 => self.start(Field::Group),
            2 => {
                for &i in &self.selected {
                    self.draft.sockets[i].role = next_role;
                }
            }
            3 => {
                let next = CONNECTORS
                    .iter()
                    .position(|&s| s == initial.connector)
                    .map_or(0, |i| (i + 1) % CONNECTORS.len());
                for &i in &self.selected {
                    self.draft.sockets[i].connector = CONNECTORS[next].into();
                }
            }
            4 => {
                for &i in self.selected.iter().rev() {
                    self.draft.sockets.remove(i);
                }
                self.index = first.min(self.draft.sockets.len().saturating_sub(1));
                self.selected.clear();
                if !self.draft.sockets.is_empty() {
                    self.selected.insert(self.index);
                }
                self.scroll = 0;
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Definition;
    #[test]
    fn grouped_draft_preserves_order_and_never_reuses_deleted_id() {
        let mut def = Definition::new("Essai");
        def.add_series("LINE", 8, Role::Input, "TRS").unwrap();
        let mut ed = Editor::new(None, String::new(), def);
        ed.select_ports(3, true, false);
        ed.port_action(0);
        ed.input = "AUX".into();
        ed.key(crate::commands::Chord::new(0xff0d, 0), 0xff0d);
        assert_eq!(ed.draft.sockets[3].label, "AUX 04");
        assert_eq!(ed.draft.sockets[4].label, "LINE 05");
        ed.select_ports(1, false, true);
        ed.port_action(2);
        assert_eq!(ed.draft.sockets[1].role, Role::Input);
        assert_eq!(ed.draft.sockets[2].role, Role::Output);
        ed.port_action(4);
        ed.draft.add_series("MIC", 1, Role::Input, "XLRF").unwrap();
        assert_eq!(ed.draft.sockets.last().unwrap().id, "user-9");
    }
}
