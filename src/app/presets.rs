use super::{App, TablePanel, View};
use crate::{
    commands::{Chord, ENTER, ESC},
    document::PatchState,
    layout::{Viewport, P},
    text_input::{TextField, TextInput},
};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Presets {
    pub selected: usize,
    pub offset: usize,
    pub invalid: BTreeMap<String, String>,
    pub notice: String,
    pub(crate) name: Option<TextInput>,
    renaming: bool,
}

pub const ACTIONS: [&str; 5] = [
    "Capturer",
    "Rappeler",
    "Actualiser",
    "Renommer",
    "Supprimer",
];

impl App {
    pub(super) fn open_presets(&mut self) {
        self.presets = Some(Presets::default());
        self.refresh_presets();
    }

    fn refresh_presets(&mut self) {
        self.presets.as_mut().unwrap().invalid = self
            .doc
            .presets()
            .iter()
            .filter_map(|(name, state)| {
                state
                    .check(&self.doc)
                    .err()
                    .map(|error| (name.clone(), error))
            })
            .collect();
    }

    fn select_preset(&mut self, index: usize) {
        let panel = TablePanel::new(self.width, self.height, 620);
        let p = self.presets.as_mut().unwrap();
        p.selected = index.min(self.doc.presets().len().saturating_sub(1));
        p.offset = p
            .offset
            .clamp(p.selected.saturating_sub(panel.rows() - 1), p.selected);
        p.notice.clear();
    }

    fn selected_preset(&self) -> Option<(&String, &PatchState)> {
        self.doc
            .presets()
            .iter()
            .nth(self.presets.as_ref()?.selected)
    }

    fn preset_action(&mut self, index: usize) {
        if index == 0 {
            let p = self.presets.as_mut().unwrap();
            p.name = Some(TextInput::new(String::new(), 48, false));
            p.renaming = false;
            p.notice.clear();
            return;
        }
        let p = self.presets.as_mut().unwrap();
        let Some((name, state)) = self.doc.presets().iter().nth(p.selected) else {
            return;
        };
        let name = name.clone();
        p.notice.clear();
        match index {
            1 => match self.recall_patch(state.clone()) {
                Ok(()) => {
                    self.presets = None;
                    self.activate(View::Front);
                    self.status = format!("{name} / Preset rappelé");
                }
                Err(error) => self.presets.as_mut().unwrap().notice = error,
            },
            2 => {
                let current = self.doc.capture_patch();
                if &current != state {
                    self.edit_presets(vec![(name, Some(current))]);
                    self.refresh_presets();
                }
                self.presets.as_mut().unwrap().notice = "Preset actualisé".into();
            }
            3 => {
                p.name = Some(TextInput::new(name, 48, false));
                p.renaming = true;
            }
            4 => {
                let index = p.selected;
                self.edit_presets(vec![(name, None)]);
                self.select_preset(index);
                self.refresh_presets();
                self.presets.as_mut().unwrap().notice =
                    "Preset supprimé / Ctrl+Z pour annuler après fermeture".into();
            }
            _ => (),
        }
    }

    fn save_preset_name(&mut self) {
        let p = self.presets.as_ref().unwrap();
        let name = p.name.as_ref().unwrap().value.trim().to_owned();
        let old = p.renaming.then(|| self.selected_preset().unwrap());
        if old.is_some_and(|(key, _)| key == &name) {
            self.presets.as_mut().unwrap().name = None;
            return;
        }
        if !PatchState::valid_name(&name) || self.doc.presets().contains_key(&name) {
            self.presets.as_mut().unwrap().notice = "Choisir un nom de preset libre".into();
            return;
        }
        let changes = if let Some((key, state)) = old {
            vec![(key.clone(), None), (name.clone(), Some(state.clone()))]
        } else {
            vec![(name.clone(), Some(self.doc.capture_patch()))]
        };
        self.edit_presets(changes);
        let index = self
            .doc
            .presets()
            .keys()
            .position(|key| key == &name)
            .unwrap();
        self.select_preset(index);
        self.refresh_presets();
        let p = self.presets.as_mut().unwrap();
        p.name = None;
        p.notice = if p.renaming {
            "Preset renommé"
        } else {
            "Preset capturé"
        }
        .into();
    }

    pub(crate) fn preset_name_area(&self) -> Viewport {
        let panel = TablePanel::new(self.width, self.height, 620);
        Viewport {
            x: panel.list.x + 38,
            y: panel.bounds.bottom() - 55,
            width: panel.list.width - 44,
            height: 14,
        }
    }

    pub(super) fn preset_press(&mut self, button: u8, at: P, extend: bool) {
        let panel = TablePanel::new(self.width, self.height, 620);
        let p = self.presets.as_mut().unwrap();
        if button == 1 && (panel.close.contains(at) || !panel.bounds.contains(at)) {
            self.presets = None;
        } else if p.name.is_some() {
            if button == 1 && self.preset_name_area().contains(at) {
                self.begin_text_selection(
                    TextField::PresetName,
                    self.preset_name_area(),
                    at,
                    extend,
                );
                return;
            }
            if button == 1 && panel.actions[0].contains(at) {
                self.save_preset_name();
            }
        } else if panel.list.contains(at) && matches!(button, 4 | 5) {
            p.offset = if button == 4 {
                p.offset.saturating_sub(3)
            } else {
                (p.offset + 3).min(self.doc.presets().len().saturating_sub(panel.rows()))
            };
        } else if button == 1 {
            if let Some(index) = panel.actions.iter().position(|area| area.contains(at)) {
                self.preset_action(index);
            } else if panel.list.contains(at) {
                let row = ((at.y as i32 - panel.list.y) / TablePanel::ROW) as usize;
                if row < panel.rows() && p.offset + row < self.doc.presets().len() {
                    let index = p.offset + row;
                    self.select_preset(index);
                }
            }
        }
    }

    pub(super) fn preset_key(&mut self, chord: Chord, sym: u32) {
        let p = self.presets.as_mut().unwrap();
        if let Some(name) = &mut p.name {
            match chord.key() {
                ESC => {
                    p.name = None;
                    p.notice.clear();
                }
                ENTER => self.save_preset_name(),
                _ if name.key(chord, sym) => p.notice.clear(),
                _ => (),
            }
            return;
        }
        let index = p.selected;
        match chord.key() {
            ESC => self.presets = None,
            ENTER => self.preset_action(1),
            0xff52 => self.select_preset(index.saturating_sub(1)),
            0xff54 => self.select_preset(index + 1),
            0xff63 => self.preset_action(0),
            0xffbf => self.preset_action(3),
            0xffff => self.preset_action(4),
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::Command,
        document::{reference_unit, Document, End, NormalMode},
    };

    #[test]
    fn panel_capture_and_recall_form_separate_undo_operations() {
        let mut a = App::with_document(1024, 600, Document::dense_console());
        let bay = reference_unit("PB-01");
        let first = End::new(bay, "front-top-1");
        let second = End::new(bay, "front-bottom-2");
        let id = a.doc.connect(first, second).unwrap();
        a.doc.set_normal_mode(bay, 1, Some(NormalMode::HalfNormal));

        let key = |n| Chord::new(n, 0);
        a.execute(Command::PatchPresets);
        a.dispatch_key(key(0xff63), 0xff63);
        for c in "Mix".chars() {
            a.dispatch_key(key(c as u32), c as u32);
        }
        a.dispatch_key(key(ENTER), ENTER);
        assert_eq!(a.doc.presets()["Mix"].cord_count(), 1);
        a.dispatch_key(key(ESC), ESC);
        a.undo(false);
        assert!(a.doc.presets().is_empty());
        a.undo(true);
        assert!(a.doc.presets().contains_key("Mix"));

        a.doc.cables.remove(&id);
        a.doc.set_normal_mode(bay, 1, Some(NormalMode::Normal));
        a.execute(Command::PatchPresets);
        a.dispatch_key(key(ENTER), ENTER);
        assert_eq!(a.view, View::Front);
        assert!(a.presets.is_none());
        assert!(a.doc.cables.contains_key(&id));
        assert_eq!(a.doc.normal_mode(bay, 1), Some(NormalMode::HalfNormal));
        a.undo(false);
        assert!(!a.doc.cables.contains_key(&id));
        assert_eq!(a.doc.normal_mode(bay, 1), Some(NormalMode::Normal));
        a.undo(true);
        assert!(a.doc.cables.contains_key(&id));
        assert_eq!(a.doc.normal_mode(bay, 1), Some(NormalMode::HalfNormal));
    }
}
