use super::App;
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    document::{
        bay::{pair_number, BayConfig},
        End, NormalMode, PatchColor, PatchLabelOverride,
    },
    instance::UnitId,
    layout::{Viewport, P},
};
use std::collections::BTreeSet;

pub const BAY_MODES: [Option<NormalMode>; 4] = [
    Some(NormalMode::HalfNormal),
    Some(NormalMode::Normal),
    Some(NormalMode::Thru),
    None,
];
pub const BAY_FIELDS: [&str; 5] = [
    "Nom de l’instance",
    "Alias technique",
    "Fabricant",
    "Modèle",
    "Nombre de paires",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BayTab {
    Definition,
    Normalize,
    Labels,
}

pub struct BayDialog {
    pub unit: Option<UnitId>,
    pub config: BayConfig,
    pub pairs: String,
    pub tab: BayTab,
    pub field: usize,
    pub replace: bool,
    pub error: String,
    pub horizontal: bool,
    pub color: Option<usize>,
    pub cursor: usize,
    pub selected: BTreeSet<usize>,
    anchor: usize,
    pub offset: usize,
    pub bottom: bool,
    pub initial: Option<NormalMode>,
    pub save_name: Option<String>,
}

pub struct BayPanel {
    pub b: Viewport,
}

impl BayPanel {
    pub fn new(width: i32, height: i32) -> Self {
        let w = (width - 24).clamp(1, 866);
        let h = (height - 24).clamp(1, 416);
        Self {
            b: Viewport {
                x: (width - w) / 2,
                y: (height - h) / 2,
                width: w,
                height: h,
            },
        }
    }

    pub fn area(&self, x: i32, y: i32, width: i32, height: i32) -> Viewport {
        Viewport {
            x: self.b.x + x,
            y: self.b.y + y,
            width,
            height,
        }
    }

    pub fn tabs(&self) -> [Viewport; 3] {
        let w = (self.b.width - 22) / 3;
        std::array::from_fn(|i| self.area(8 + i as i32 * (w + 3), 28, w, 23))
    }

    pub fn fields(&self) -> [Viewport; 5] {
        let split = self.b.width * 3 / 5;
        std::array::from_fn(|i| self.area(122, 60 + i as i32 * 25, split - 132, 21))
    }

    pub fn palette(&self) -> [Viewport; 10] {
        let x = self.b.width * 3 / 5 + 9;
        let step = ((self.b.width - x - 10) / 5).clamp(3, 38);
        std::array::from_fn(|i| {
            self.area(
                x + (i % 5) as i32 * step,
                81 + (i / 5) as i32 * 24,
                step - 4,
                20,
            )
        })
    }

    pub fn options(&self) -> [Viewport; 2] {
        let x = self.b.width * 3 / 5 + 9;
        [
            self.area(x, 137, self.b.width - x - 10, 22),
            self.area(x, 168, self.b.width - x - 10, 22),
        ]
    }

    pub fn preview(&self) -> Viewport {
        self.area(8, 226, self.b.width - 16, self.b.height - 284)
    }

    pub fn pair_grid(&self) -> Viewport {
        self.area(8, 83, self.b.width - 16, 54)
    }

    pub fn visible_pairs(&self) -> usize {
        (self.pair_grid().width / 32).clamp(1, 24) as usize
    }

    pub fn pair_cell(&self, index: usize) -> Viewport {
        let w = self.pair_grid().width / self.visible_pairs() as i32;
        self.area(8 + index as i32 * w, 83, w - 3, 54)
    }

    pub fn mode_buttons(&self) -> [Viewport; 4] {
        let w = (self.b.width - 25) / 4;
        std::array::from_fn(|i| self.area(8 + i as i32 * (w + 3), 164, w, 23))
    }

    pub fn label_fields(&self) -> [Viewport; 2] {
        std::array::from_fn(|i| self.area(118, 164 + i as i32 * 27, self.b.width - 126, 23))
    }

    pub fn footer(&self) -> [Viewport; 3] {
        let y = self.b.height - 29;
        [
            self.area(8, y, 92, 22),
            self.area(self.b.width - 266, y, 138, 22),
            self.area(self.b.width - 121, y, 113, 22),
        ]
    }
}

impl BayDialog {
    pub fn pairs(&self) -> usize {
        self.pairs
            .parse()
            .ok()
            .filter(|n| (1..=256).contains(n))
            .unwrap_or(self.config.modes.len())
    }

    pub fn address(&self) -> String {
        format!(
            "{}_{}{:02}",
            self.config.alias.trim(),
            if self.bottom { 'B' } else { 'T' },
            self.cursor + 1
        )
    }

    pub fn socket(&self) -> String {
        format!(
            "rear-{}-{}",
            if self.bottom { "bottom" } else { "top" },
            self.cursor + 1
        )
    }

    pub fn fields(&self) -> [&str; 5] {
        [
            &self.config.name,
            &self.config.alias,
            &self.config.manufacturer,
            &self.config.model,
            &self.pairs,
        ]
    }

    fn resize_draft(&mut self, capacity: usize) {
        let pairs = self.pairs();
        if pairs > self.config.modes.len() {
            self.config.modes.resize(pairs, self.initial);
        }
        self.selected.retain(|&pair| pair < pairs);
        if self.cursor >= pairs {
            self.select(pairs - 1, false, false, capacity);
        }
    }

    fn select(&mut self, index: usize, shift: bool, ctrl: bool, capacity: usize) {
        self.cursor = index.min(self.pairs().saturating_sub(1));
        if shift {
            self.selected = (self.anchor.min(self.cursor)..=self.anchor.max(self.cursor)).collect();
        } else if ctrl {
            if !self.selected.insert(self.cursor) {
                self.selected.remove(&self.cursor);
            }
            self.anchor = self.cursor;
        } else {
            self.selected = BTreeSet::from([self.cursor]);
            self.anchor = self.cursor;
        }
        self.offset = self
            .offset
            .clamp(self.cursor.saturating_sub(capacity - 1), self.cursor);
        self.replace = true;
    }

    fn set_mode(&mut self, mode: Option<NormalMode>) {
        for &index in &self.selected {
            if let Some(slot) = self.config.modes.get_mut(index) {
                *slot = mode;
            }
        }
    }

    fn draft_config(&self) -> Result<BayConfig, String> {
        let pairs = self
            .pairs
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=256).contains(n))
            .ok_or("Choisir de 1 à 256 paires")?;
        let mut config = self.config.clone();
        config.modes.resize(pairs, self.initial);
        config
            .labels
            .retain(|id, _| pair_number(id).is_some_and(|pair| pair <= pairs));
        config.validate()?;
        Ok(config)
    }
}

impl App {
    pub(crate) fn open_bay_dialog(&mut self, unit: Option<UnitId>) {
        let mut config = match unit {
            Some(unit) => self.doc.bay_config(unit).expect("patchbay"),
            None => match self.doc.next_bay_alias() {
                Ok((_, alias)) => BayConfig::new(alias, 24),
                Err(error) => {
                    self.status = error;
                    return;
                }
            },
        };
        config.alias = crate::document::canonical_patch_alias(&config.alias).into_owned();
        if config.manufacturer.is_empty() && config.model == "Samson S-Patch Plus" {
            config.manufacturer = "Samson".into();
            config.model = "S-Patch Plus".into();
        }
        let orientation = unit.is_none_or(|id| self.layout.blocks[&id].horizontal);
        let color = unit.and_then(|id| self.module_colors.get(&id).copied());
        self.set_bay_dialog(unit, config, orientation, color);
    }

    pub(crate) fn open_bay_template(&mut self, template: crate::library::BayTemplate) {
        match self.doc.next_bay_alias() {
            Ok((_, alias)) => {
                let mut config = template.config;
                config.name = alias.clone();
                config.alias = alias;
                self.set_bay_dialog(None, config, template.horizontal, template.color);
            }
            Err(error) => self.status = error,
        }
    }

    fn set_bay_dialog(
        &mut self,
        unit: Option<UnitId>,
        config: BayConfig,
        horizontal: bool,
        color: Option<usize>,
    ) {
        self.bay_dialog = Some(BayDialog {
            unit,
            pairs: config.modes.len().to_string(),
            config,
            tab: BayTab::Definition,
            field: if unit.is_some() { 0 } else { 4 },
            replace: true,
            error: String::new(),
            horizontal,
            color,
            cursor: 0,
            selected: BTreeSet::from([0]),
            anchor: 0,
            offset: 0,
            bottom: false,
            initial: None,
            save_name: None,
        });
    }

    fn apply_bay_dialog(&mut self, save_model: bool) {
        let Some(dialog) = &self.bay_dialog else {
            return;
        };
        let (unit, horizontal, color) = (dialog.unit, dialog.horizontal, dialog.color);
        let save_name = dialog.save_name.clone();
        let result = dialog.draft_config().and_then(|config| {
            if save_model {
                let name = save_name.as_deref().unwrap_or("").trim();
                let path = crate::library::path(name)?;
                if path.exists() {
                    return Err("Ce nom de bibliothèque existe déjà".into());
                }
                crate::library::save_bay(
                    &path,
                    name,
                    crate::library::BayTemplate {
                        config,
                        horizontal,
                        color,
                    },
                )?;
                Ok(None)
            } else if let Some(unit) = unit {
                let removed = config.modes.len() + 1..=self.doc.patch_pairs(unit);
                for case in &self.paths.cases {
                    let test = &case.test;
                    if std::iter::once(&test.source)
                        .chain(&test.via)
                        .chain(std::iter::once(&test.destination))
                        .any(|t| {
                            t.end.unit == unit
                                && pair_number(&t.end.socket)
                                    .is_some_and(|pair| removed.contains(&pair))
                        })
                    {
                        return Err(format!(
                            "Réduction bloquée par le test de trajet « {} »",
                            test.name
                        ));
                    }
                }
                self.edit_bay(unit, config, horizontal, color)?;
                Ok(Some(unit))
            } else {
                let unit = self.doc.install_bay_config(config)?;
                self.place_unit(unit);
                if !horizontal {
                    self.layout.rebuild_bay(&self.doc, unit, false, false);
                }
                if let Some(color) = color {
                    self.module_colors.insert(unit, color);
                }
                self.update_viewports();
                Ok(Some(unit))
            }
        });
        match result {
            Ok(Some(unit)) => {
                self.bay_dialog = None;
                self.focus(unit);
                self.status = format!(
                    "{} / {} paires / {}",
                    self.doc.name(unit),
                    self.doc.patch_pairs(unit),
                    self.doc.alias(unit)
                );
            }
            Ok(None) => {
                let dialog = self.bay_dialog.as_mut().unwrap();
                dialog.save_name = None;
                dialog.error = "Modèle disponible dans la bibliothèque".into();
            }
            Err(error) => self.bay_dialog.as_mut().unwrap().error = error,
        }
    }

    pub(crate) fn bay_model_prompt(&mut self) {
        if let Some(dialog) = &mut self.bay_dialog {
            dialog.save_name = Some(
                dialog
                    .config
                    .model
                    .chars()
                    .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { ' ' })
                    .collect(),
            );
            dialog.replace = true;
        }
    }

    pub fn bay_label(&self, dialog: &BayDialog) -> PatchLabelOverride {
        dialog
            .config
            .labels
            .get(&dialog.socket())
            .cloned()
            .or_else(|| {
                let from = dialog.unit?;
                let label = self
                    .doc
                    .automatic_patch_label(&End::new(from, dialog.socket()))?;
                Some(PatchLabelOverride {
                    label: label.label,
                    group: label.group,
                    color: label.color,
                })
            })
            .unwrap_or(PatchLabelOverride {
                label: String::new(),
                group: String::new(),
                color: PatchColor::Teal,
            })
    }

    pub(super) fn bay_key(&mut self, chord: Chord, sym: u32) {
        let capacity = BayPanel::new(self.width, self.height).visible_pairs();
        let fallback = self
            .bay_dialog
            .as_ref()
            .map(|dialog| self.bay_label(dialog));
        let Some(dialog) = &mut self.bay_dialog else {
            return;
        };
        let key = chord.key();
        let ctrl = chord.modifiers() & CTRL != 0;
        let shift = chord.modifiers() & SHIFT != 0;
        if key == ESC {
            if dialog.save_name.take().is_none() {
                self.bay_dialog = None;
            }
            return;
        }
        if key == ENTER {
            let saving = dialog.save_name.is_some();
            self.apply_bay_dialog(saving);
            return;
        }
        if dialog.save_name.is_none() {
            if key == 0xff09 && ctrl {
                dialog.tab = match (dialog.tab, shift) {
                    (BayTab::Definition, false) | (BayTab::Labels, true) => BayTab::Normalize,
                    (BayTab::Normalize, false) | (BayTab::Definition, true) => BayTab::Labels,
                    _ => BayTab::Definition,
                };
                dialog.field = 0;
                dialog.replace = true;
                return;
            }
            if dialog.tab != BayTab::Definition && matches!(key, 0xff51 | 0xff53) {
                dialog.select(
                    dialog
                        .cursor
                        .saturating_add_signed(if key == 0xff51 { -1 } else { 1 }),
                    shift,
                    false,
                    capacity,
                );
                return;
            }
            if dialog.tab == BayTab::Normalize {
                if ctrl && key == 0x61 {
                    dialog.selected = (0..dialog.pairs()).collect();
                } else if let Some(index) = b"hntu".iter().position(|&b| u32::from(b) == key) {
                    dialog.set_mode(BAY_MODES[index]);
                }
                return;
            }
            if key == 0xff09 {
                let fields = if dialog.tab == BayTab::Definition {
                    5
                } else {
                    2
                };
                dialog.field = (dialog.field + if shift { fields - 1 } else { 1 }) % fields;
                dialog.replace = true;
                return;
            }
        }
        if ctrl && key == 0x61 {
            dialog.replace = true;
            return;
        }
        let ch = character(sym);
        if key != 0xff08 && (ctrl || ch.is_none()) {
            return;
        }
        let input = if let Some(name) = &mut dialog.save_name {
            name
        } else if dialog.tab == BayTab::Labels {
            let label = dialog
                .config
                .labels
                .entry(dialog.socket())
                .or_insert_with(|| fallback.unwrap());
            if dialog.field == 0 {
                &mut label.label
            } else {
                &mut label.group
            }
        } else {
            match dialog.field {
                0 => &mut dialog.config.name,
                1 => &mut dialog.config.alias,
                2 => &mut dialog.config.manufacturer,
                3 => &mut dialog.config.model,
                _ => &mut dialog.pairs,
            }
        };
        if std::mem::take(&mut dialog.replace) {
            input.clear();
        }
        if key == 0xff08 {
            input.pop();
        } else if let Some(ch) = ch.filter(|ch| {
            dialog.tab != BayTab::Definition || dialog.field != 4 || ch.is_ascii_digit()
        }) {
            if input.chars().count() < 80 {
                input.push(ch);
            }
        }
        dialog.resize_draft(capacity);
        dialog.error.clear();
    }

    pub(super) fn bay_press(&mut self, button: u8, at: P, shift: bool, ctrl: bool) {
        let panel = BayPanel::new(self.width, self.height);
        let fallback = self
            .bay_dialog
            .as_ref()
            .map(|dialog| self.bay_label(dialog));
        let dialog = self.bay_dialog.as_mut().unwrap();
        if matches!(button, 4 | 5) && dialog.tab != BayTab::Definition && panel.b.contains(at) {
            let limit = dialog.pairs().saturating_sub(panel.visible_pairs());
            dialog.offset = dialog
                .offset
                .saturating_add_signed(if button == 4 { -6 } else { 6 })
                .min(limit);
            return;
        }
        if button != 1 {
            return;
        }
        let [cancel, save, apply] = panel.footer();
        if cancel.contains(at) || panel.area(panel.b.width - 30, 0, 30, 24).contains(at) {
            if dialog.save_name.take().is_none() {
                self.bay_dialog = None;
            }
        } else if apply.contains(at) {
            let saving = dialog.save_name.is_some();
            self.apply_bay_dialog(saving);
        } else if save.contains(at) {
            self.bay_model_prompt();
        } else if dialog.save_name.is_none() {
            if let Some(tab) = panel.tabs().iter().position(|area| area.contains(at)) {
                dialog.tab = [BayTab::Definition, BayTab::Normalize, BayTab::Labels][tab];
                dialog.field = 0;
                dialog.replace = true;
            } else if dialog.tab == BayTab::Definition {
                if let Some(field) = panel.fields().iter().position(|area| area.contains(at)) {
                    dialog.field = field;
                    dialog.replace = true;
                } else if let Some(color) =
                    panel.palette().iter().position(|area| area.contains(at))
                {
                    dialog.color = Some(color);
                } else if panel.options()[0].contains(at) {
                    dialog.horizontal = !dialog.horizontal;
                } else if panel.options()[1].contains(at) {
                    let index = BAY_MODES
                        .iter()
                        .position(|&mode| mode == dialog.initial)
                        .unwrap();
                    dialog.initial = BAY_MODES[(index + 1) % BAY_MODES.len()];
                    if dialog.unit.is_none() {
                        dialog.config.modes.fill(dialog.initial);
                    }
                }
            } else if let Some(index) =
                (0..panel.visible_pairs()).find(|&index| panel.pair_cell(index).contains(at))
            {
                if dialog.offset + index < dialog.pairs() {
                    dialog.select(dialog.offset + index, shift, ctrl, panel.visible_pairs());
                }
            } else if dialog.tab == BayTab::Normalize {
                if let Some(index) = panel
                    .mode_buttons()
                    .iter()
                    .position(|area| area.contains(at))
                {
                    dialog.set_mode(BAY_MODES[index]);
                }
            } else if let Some(index) = panel
                .label_fields()
                .iter()
                .position(|area| area.contains(at))
            {
                dialog.field = index;
                dialog.replace = true;
            } else if panel.area(8, 54, 118, 24).contains(at) {
                dialog.bottom = !dialog.bottom;
                dialog.replace = true;
            } else if panel.area(8, 227, 98, 22).contains(at) {
                dialog.config.labels.remove(&dialog.socket());
            } else if let Some(index) =
                (0..4).find(|&i| panel.area(120 + i * 31, 227, 26, 22).contains(at))
            {
                dialog
                    .config
                    .labels
                    .entry(dialog.socket())
                    .or_insert_with(|| fallback.unwrap())
                    .color = super::LABEL_COLORS[index as usize];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Selection, commands::Command, document::Document, layout::p};

    #[test]
    fn standard_editor_renames_alias_and_applies_normalization_as_one_history_item() {
        let mut app = App::with_document(1024, 600, Document::empty());
        let id = app.doc.install_patchbay(8).unwrap();
        app.place_unit(id);
        app.sel = Selection::Unit(id);
        app.execute(Command::EditModule);
        let panel = BayPanel::new(app.width, app.height);
        let hit = |r: Viewport| p(f64::from(r.x + 5), f64::from(r.y + 5));
        app.press(1, hit(panel.fields()[1]), false, false);
        for ch in b"FX01" {
            app.bay_key(Chord::new(u32::from(*ch), 0), u32::from(*ch));
        }
        app.press(1, hit(panel.options()[0]), false, false);
        app.press(1, hit(panel.tabs()[1]), false, false);
        app.press(1, hit(panel.pair_cell(1)), false, false);
        app.press(1, hit(panel.pair_cell(3)), true, false);
        app.press(1, hit(panel.mode_buttons()[0]), false, false);
        app.press(1, hit(panel.footer()[2]), false, false);
        assert!(app.bay_dialog.is_none());
        assert_eq!(app.doc.alias(id), "FX01");
        assert!(!app.layout.blocks[&id].horizontal);
        assert!(app.front_layout.blocks[&id].horizontal);
        for i in 1..=8 {
            assert_eq!(
                app.doc.normal_mode(id, i),
                (2..=4).contains(&i).then_some(NormalMode::HalfNormal)
            );
        }
        app.undo(false);
        assert_eq!(app.doc.alias(id), "PB01");
        assert!(app.layout.blocks[&id].horizontal);
        assert_eq!(app.doc.normal_mode(id, 3), None);
        app.undo(true);
        assert_eq!(app.doc.alias(id), "FX01");
    }
}
