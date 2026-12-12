//! Session transactions, rectangle selection and rear-panel range patching.
use crate::document::bay::BayConfig;
use crate::instance::UnitId;
use crate::{
    app::{App, Selection, View},
    document::{
        Cable, ConnectorKind, End, NormalMode, PatchLabelOverride, PatchState, RemovedUnit,
    },
    layout::{connector_icon_fits, Block, CONNECTOR_RADIUS, P},
};
use std::collections::{BTreeSet, VecDeque};
use wirebay::document::inventory::CableSpec;
use wirebay::document::multipair::Multipair;

use wirebay::document::project::{RouteDrawing, RouteKey, StudioFrame};

type Drawings = std::collections::BTreeMap<RouteKey, RouteDrawing>;
type Saved = Vec<(u32, Option<Cable>)>;
type Restoration = (RemovedUnit, Placement);
type Frames = Vec<(u32, Option<StudioFrame>)>;
type FrameBlocks = Vec<(UnitId, Option<Block>, Option<Block>)>;

enum Change {
    Definition(UnitId, Box<crate::document::Definition>, Option<usize>),
    Frames(Frames, FrameBlocks),
    Multipair(u32, Option<Multipair>),
    Positions(Vec<(UnitId, P)>),
    ModuleColors(Vec<(UnitId, Option<usize>)>),
    Cables(Saved, Drawings),
    Drawing(RouteKey, Option<RouteDrawing>),
    Mode(UnitId, usize, Option<NormalMode>),
    Patch(PatchState, Drawings),
    Presets(Vec<(String, Option<PatchState>)>),
    Stock(CableSpec, u32),
    Label(End, Option<PatchLabelOverride>),
    Restore(Vec<Restoration>),
    Remove(Vec<UnitId>),
    Bay(UnitId, Box<BayConfig>, bool, Option<usize>),
}
struct Placement {
    drawings: Drawings,
    open_relations: Vec<(UnitId, UnitId)>,
    suspended_relations: Vec<(UnitId, UnitId)>,
    frame: Option<(u32, wirebay::document::project::StudioFrame)>,
    rear: Option<Block>,
    front: Option<Block>,
    color: Option<usize>,
    sources: Vec<(usize, wirebay::simulation::Terminal)>,
}
#[derive(Default)]
pub struct History {
    undo: VecDeque<Change>,
    redo: Vec<Change>,
}
impl History {
    pub fn can_step(&self, redo: bool) -> bool {
        if redo {
            !self.redo.is_empty()
        } else {
            !self.undo.is_empty()
        }
    }
    pub fn compatible(
        &self,
        doc: &crate::document::Document,
        u: UnitId,
        def: &crate::document::Definition,
    ) -> bool {
        let compatible = |c: &Cable| {
            c.ends().filter(|e| e.unit == u).all(|e| {
                doc.socket(e).is_some_and(|old| {
                    def.sockets.iter().any(|s| {
                        s.id == old.id && s.role == old.role && s.connector == old.connector
                    })
                })
            })
        };
        self.undo.iter().chain(&self.redo).all(|entry| match entry {
            Change::Cables(cables, _) => cables
                .iter()
                .filter_map(|(_, c)| c.as_ref())
                .all(compatible),
            Change::Restore(units) => units
                .iter()
                .flat_map(|(unit, _)| unit.cables())
                .all(compatible),
            Change::Patch(state, _) => state.compatible_routes(u, def),
            _ => true,
        })
    }
    pub(crate) fn push(&mut self, entry: Saved) {
        if entry.is_empty() {
            return;
        }
        self.push_change(Change::Cables(entry, Drawings::new()));
    }

    fn push_change(&mut self, entry: Change) {
        if self.undo.len() == 32 {
            self.undo.pop_front();
        }
        self.undo.push_back(entry);
        self.redo.clear();
    }
}
impl App {
    pub(crate) fn edit_module_colors(&mut self, values: Vec<(UnitId, Option<usize>)>) {
        let changes: Vec<_> = values
            .into_iter()
            .filter(|(unit, color)| self.module_colors.get(unit).copied() != *color)
            .collect();
        if !changes.is_empty() {
            let previous = self.swap_module_colors(changes);
            self.history.push_change(Change::ModuleColors(previous));
        }
    }

    fn swap_module_colors(
        &mut self,
        values: Vec<(UnitId, Option<usize>)>,
    ) -> Vec<(UnitId, Option<usize>)> {
        values
            .into_iter()
            .map(|(unit, color)| {
                let old = match color {
                    Some(color) => self.module_colors.insert(unit, color),
                    None => self.module_colors.remove(&unit),
                };
                (unit, old)
            })
            .collect()
    }

    pub(crate) fn apply_hardware(
        &mut self,
        unit: UnitId,
        definition: crate::document::Definition,
        color: Option<usize>,
    ) -> Result<(), String> {
        if !self.history.compatible(&self.doc, unit, &definition) {
            return Err("Une prise utilisée dans l’historique doit conserver son type".into());
        }
        let current = self.doc.device(unit).ok_or("Appareil absent")?;
        if *current == definition && self.module_colors.get(&unit).copied() == color {
            return Ok(());
        }
        let change = self.swap_hardware(unit, definition, color)?;
        self.history.push_change(change);
        Ok(())
    }

    fn swap_hardware(
        &mut self,
        unit: UnitId,
        definition: crate::document::Definition,
        color: Option<usize>,
    ) -> Result<Change, String> {
        let old = self.doc.device(unit).ok_or("Appareil absent")?.clone();
        self.doc.apply_definition(unit, definition)?;
        let previous_color = self.module_colors.remove(&unit);
        if let Some(color) = color {
            self.module_colors.insert(unit, color);
        }
        self.layout.rebuild_device(&self.doc, unit);
        if self.rack_for(unit).is_some() {
            self.sync_racks();
        } else if self.doc.has_front_block(unit) {
            let pos = self
                .front_layout
                .blocks
                .get(&unit)
                .map_or(self.layout.blocks[&unit].pos, |block| block.pos);
            self.front_layout
                .blocks
                .insert(unit, Block::new(&self.doc, unit, pos, true, true));
        } else {
            self.front_layout.blocks.remove(&unit);
        }
        self.update_rear_links();
        Ok(Change::Definition(unit, Box::new(old), previous_color))
    }

    pub(crate) fn edit_frame(
        &mut self,
        id: u32,
        value: Option<wirebay::document::project::StudioFrame>,
    ) {
        self.edit_frames(vec![(id, value)]);
    }

    pub(crate) fn edit_frames(&mut self, mut changes: Frames) {
        changes.retain(|(id, value)| self.frames.get(id) != value.as_ref());
        if changes.is_empty() {
            return;
        }
        let inverse = self.swap_frames(changes, None);
        self.history.push_change(inverse);
    }

    fn swap_frames(&mut self, changes: Frames, restore: Option<FrameBlocks>) -> Change {
        let racked = |frame: Option<&StudioFrame>| {
            frame
                .filter(|frame| frame.rack.is_some())
                .map_or_else(BTreeSet::new, |frame| frame.members.clone())
        };
        let before: BTreeSet<_> = changes
            .iter()
            .flat_map(|(id, _)| racked(self.frames.get(id)))
            .collect();
        let after: BTreeSet<_> = changes
            .iter()
            .flat_map(|(_, frame)| racked(frame.as_ref()))
            .collect();
        let blocks = before
            .union(&after)
            .map(|&unit| {
                (
                    unit,
                    self.layout.blocks.get(&unit).cloned(),
                    self.front_layout.blocks.get(&unit).cloned(),
                )
            })
            .collect();
        let old = changes
            .into_iter()
            .map(|(id, value)| {
                let old = self.frames.remove(&id);
                if let Some(frame) = value {
                    self.frames.insert(id, frame);
                }
                (id, old)
            })
            .collect();
        if let Some(restore) = restore {
            for (unit, rear, front) in restore {
                for (layout, block) in [(&mut self.layout, rear), (&mut self.front_layout, front)] {
                    if let Some(block) = block {
                        layout.blocks.insert(unit, block);
                    } else {
                        layout.blocks.remove(&unit);
                    }
                }
            }
        } else {
            for &unit in before.difference(&after) {
                self.release_rack_block(unit);
            }
        }
        self.sync_racks();
        self.rear_geometry_cache.get_mut().take();
        Change::Frames(old, blocks)
    }
    pub(crate) fn record_positions(&mut self, origins: Vec<(UnitId, P)>) -> bool {
        let changed = origins
            .iter()
            .any(|&(unit, origin)| self.layout.blocks[&unit].pos != origin);
        if changed {
            self.history.push_change(Change::Positions(origins));
        }
        changed
    }

    pub(crate) fn edit_multipair(
        &mut self,
        id: u32,
        pair: Option<Multipair>,
    ) -> Result<(), String> {
        if self.doc.multipairs().get(&id) != pair.as_ref() {
            let before = self.doc.swap_multipair(id, pair)?;
            self.history.push_change(Change::Multipair(id, before));
        }
        Ok(())
    }

    pub(crate) fn edit_drawing(&mut self, key: RouteKey, value: Option<RouteDrawing>) {
        if self.routes.get(&key) != value.as_ref() {
            let previous = self.swap_drawing(key, value);
            self.history.push_change(Change::Drawing(key, previous));
        }
    }

    fn swap_drawing(&mut self, key: RouteKey, value: Option<RouteDrawing>) -> Option<RouteDrawing> {
        self.invalidate_rear_paths();
        if let Some(value) = value {
            self.routes.insert(key, value)
        } else {
            self.routes.remove(&key)
        }
    }

    pub(crate) fn edit_label(&mut self, end: End, value: Option<PatchLabelOverride>) {
        if self.doc.patch_label_overrides.get(&end) != value.as_ref() {
            let previous = self.swap_label(end.clone(), value);
            self.history.push_change(Change::Label(end, previous));
        }
    }

    fn swap_label(
        &mut self,
        end: End,
        value: Option<PatchLabelOverride>,
    ) -> Option<PatchLabelOverride> {
        if let Some(value) = value {
            self.doc.patch_label_overrides.insert(end, value)
        } else {
            self.doc.patch_label_overrides.remove(&end)
        }
    }

    pub(crate) fn edit_stock(&mut self, spec: CableSpec, owned: u32) -> Result<(), &'static str> {
        let previous = self.doc.owned_stock(&spec);
        self.doc.set_stock(spec.clone(), owned)?;
        if previous != owned {
            self.history.push_change(Change::Stock(spec, previous));
        }
        Ok(())
    }

    pub(crate) fn recall_patch(&mut self, state: PatchState) -> Result<(), String> {
        if let Some(inverse) = self.doc.apply_patch(state)? {
            let drawings = self.take_removed_drawings();
            self.history.push_change(Change::Patch(inverse, drawings));
            self.update_rear_links();
            self.reset_edit();
        }
        Ok(())
    }

    pub(crate) fn edit_presets(&mut self, values: Vec<(String, Option<PatchState>)>) {
        let previous = self.swap_presets(values);
        self.history.push_change(Change::Presets(previous));
    }

    fn swap_presets(
        &mut self,
        values: Vec<(String, Option<PatchState>)>,
    ) -> Vec<(String, Option<PatchState>)> {
        values
            .into_iter()
            .map(|(name, state)| {
                let previous = self.doc.swap_preset(name.clone(), state);
                (name, previous)
            })
            .collect()
    }

    pub(crate) fn cycle_normal_mode(&mut self, unit: UnitId, pair: usize) {
        let current = self.doc.normal_mode(unit, pair);
        let Some(wiring) = self.doc.bay_wiring(unit) else {
            return;
        };
        let modes = wiring.normal_modes();
        let pos = current.and_then(|mode| modes.iter().position(|&it| it == mode));
        let next = modes.get(pos.map_or(0, |i| i + 1)).copied();
        if !self.doc.set_normal_mode(unit, pair, next) {
            return;
        }
        self.refresh_signal();
        self.history.push_change(Change::Mode(unit, pair, current));
        self.reset_edit();
        self.status = self.normal_mode_status(unit, pair);
    }

    pub(crate) fn normal_mode_status(&self, unit: UnitId, pair: usize) -> String {
        match self.doc.normal_mode(unit, pair) {
            None => format!(
                "{} / {pair:02} / Mode non renseigné / {} / Clic : changer",
                self.doc.alias(unit),
                match self.doc.normal_continuity(unit, pair) {
                    Some(true) => "Top ↔ Bottom",
                    Some(false) => "Contact ouvert",
                    None => "Contact indéterminé",
                }
            ),
            Some(mode) => format!(
                "{} / {pair:02} / {} / {} / Saisi / Clic : changer",
                self.doc.alias(unit),
                mode.name(),
                match self.doc.normal_continuity(unit, pair) {
                    Some(true) => "Top ↔ Bottom",
                    Some(false) if mode != NormalMode::Thru => "Normal ouvert",
                    _ => "Sans liaison normale",
                }
            ),
        }
    }

    pub(crate) fn snapshot(&self, ids: impl IntoIterator<Item = u32>) -> Saved {
        ids.into_iter()
            .map(|id| (id, self.doc.cables.get(&id).cloned()))
            .collect()
    }
    fn take_removed_drawings(&mut self) -> Drawings {
        let mut removed = Drawings::new();
        self.routes.retain(|&(id, ret), drawing| {
            if self.doc.cables.contains_key(&id) {
                return true;
            }
            removed.insert((id, ret), drawing.clone());
            false
        });
        removed
    }
    pub(crate) fn record(&mut self, entry: Saved) {
        if !entry.is_empty() {
            let removed = self.take_removed_drawings();
            self.history.push_change(Change::Cables(entry, removed));
        }
        self.update_rear_links();
    }
    pub(crate) fn created(&mut self, ids: &[u32]) {
        self.record(ids.iter().map(|&id| (id, None)).collect());
        self.flash_connections(ids);
    }
    pub(crate) fn record_placement(&mut self, unit: UnitId) {
        self.history.push_change(Change::Remove(vec![unit]));
    }
    pub(crate) fn edit_bay(
        &mut self,
        unit: UnitId,
        config: BayConfig,
        horizontal: bool,
        color: Option<usize>,
    ) -> Result<(), String> {
        let inverse = self.swap_bay(unit, config, horizontal, color)?;
        self.history.push_change(inverse);
        Ok(())
    }

    fn swap_bay(
        &mut self,
        unit: UnitId,
        config: BayConfig,
        horizontal: bool,
        color: Option<usize>,
    ) -> Result<Change, String> {
        let previous = self.doc.swap_bay_config(unit, config)?;
        let orientation = self.layout.blocks[&unit].horizontal;
        let old_color = if let Some(color) = color {
            self.module_colors.insert(unit, color)
        } else {
            self.module_colors.remove(&unit)
        };
        self.layout.rebuild_bay(&self.doc, unit, horizontal, false);
        self.front_layout.rebuild_bay(&self.doc, unit, true, true);
        if self.rack_for(unit).is_some() {
            self.sync_racks();
        }
        self.update_viewports();
        self.update_rear_links();
        Ok(Change::Bay(
            unit,
            Box::new(previous),
            orientation,
            old_color,
        ))
    }

    pub fn undo(&mut self, redo: bool) {
        self.ribbon_transition = None;
        let Some(entry) = (if redo {
            self.history.redo.pop()
        } else {
            self.history.undo.pop_back()
        }) else {
            return;
        };
        let inverse = match entry {
            Change::Bay(unit, config, horizontal, color) => {
                match self.swap_bay(unit, (*config).clone(), horizontal, color) {
                    Ok(inverse) => inverse,
                    Err(error) => {
                        let change = Change::Bay(unit, config, horizontal, color);
                        if redo {
                            self.history.redo.push(change);
                        } else {
                            self.history.undo.push_back(change);
                        }
                        self.status = error;
                        return;
                    }
                }
            }
            Change::ModuleColors(values) => Change::ModuleColors(self.swap_module_colors(values)),
            Change::Positions(positions) => Change::Positions(
                positions
                    .into_iter()
                    .map(|(unit, pos)| {
                        let block = self.layout.blocks.get_mut(&unit).unwrap();
                        (unit, std::mem::replace(&mut block.pos, pos))
                    })
                    .collect(),
            ),
            Change::Multipair(id, pair) => match self.doc.swap_multipair(id, pair.clone()) {
                Ok(previous) => Change::Multipair(id, previous),
                Err(error) => {
                    if redo {
                        self.history.redo.push(Change::Multipair(id, pair));
                    } else {
                        self.history.undo.push_back(Change::Multipair(id, pair));
                    }
                    self.status = error;
                    return;
                }
            },
            Change::Definition(unit, definition, color) => {
                match self.swap_hardware(unit, (*definition).clone(), color) {
                    Ok(inverse) => inverse,
                    Err(error) => {
                        let entry = Change::Definition(unit, definition, color);
                        if redo {
                            self.history.redo.push(entry);
                        } else {
                            self.history.undo.push_back(entry);
                        }
                        self.status = error;
                        return;
                    }
                }
            }
            Change::Frames(frames, blocks) => self.swap_frames(frames, Some(blocks)),
            Change::Drawing(key, value) => Change::Drawing(key, self.swap_drawing(key, value)),
            Change::Cables(entries, drawings) => {
                let inverse = self.snapshot(entries.iter().map(|t| t.0));
                for (id, c) in entries {
                    if let Some(c) = c {
                        self.doc.cables.insert(id, c);
                    } else {
                        self.doc.cables.remove(&id);
                    }
                }
                let removed = self.take_removed_drawings();
                self.routes.extend(drawings);
                self.update_rear_links();
                Change::Cables(inverse, removed)
            }
            Change::Mode(unit, pair, previous) => {
                let current = self.doc.normal_mode(unit, pair);
                self.doc.set_normal_mode(unit, pair, previous);
                self.refresh_signal();
                Change::Mode(unit, pair, current)
            }
            Change::Patch(state, drawings) => match self.doc.apply_patch(state.clone()) {
                Ok(Some(inverse)) => {
                    let removed = self.take_removed_drawings();
                    self.routes.extend(drawings);
                    self.update_rear_links();
                    Change::Patch(inverse, removed)
                }
                Ok(None) => Change::Patch(state, drawings),
                Err(error) => {
                    let change = Change::Patch(state, drawings);
                    if redo {
                        self.history.redo.push(change);
                    } else {
                        self.history.undo.push_back(change);
                    }
                    self.status = error;
                    return;
                }
            },
            Change::Presets(values) => Change::Presets(self.swap_presets(values)),
            Change::Stock(spec, previous) => {
                let current = self.doc.owned_stock(&spec);
                self.doc
                    .set_stock(spec.clone(), previous)
                    .expect("recorded stock reference");
                Change::Stock(spec, current)
            }
            Change::Label(end, previous) => {
                let current = self.swap_label(end.clone(), previous);
                Change::Label(end, current)
            }
            change @ (Change::Remove(_) | Change::Restore(_)) => {
                match self.swap_removed_units(change) {
                    Ok(inverse) => inverse,
                    Err(change) => {
                        if redo {
                            self.history.redo.push(change);
                        } else {
                            self.history.undo.push_back(change);
                        }
                        self.status =
                            "Opération impossible : appareils absents ou prises en conflit".into();
                        return;
                    }
                }
            }
        };
        if redo {
            self.history.undo.push_back(inverse)
        } else {
            self.history.redo.push(inverse)
        }
        self.reset_edit();
        self.status = if redo {
            "Operation retablie"
        } else {
            "Operation annulee"
        }
        .into();
    }
    pub fn selected_ids(&self) -> BTreeSet<u32> {
        match &self.sel {
            Selection::Cable(id) => [*id].into_iter().collect(),
            Selection::Group(ids) => ids.clone(),
            _ => BTreeSet::new(),
        }
    }
    pub(crate) fn cable_lengths(&self) -> &[u32] {
        let ids = self.selected_ids();
        if ids.is_empty() || ids.iter().any(|&id| self.doc.multipair_for(id).is_some()) {
            &[]
        } else {
            &self.preferences.lengths
        }
    }

    pub(crate) fn set_selected_length(&mut self, mm: u32) {
        let ids: Vec<_> = self
            .selected_ids()
            .into_iter()
            .filter(|id| self.doc.cables[id].length_mm != Some(mm))
            .collect();
        let before = self.snapshot(ids.iter().copied());
        for id in &ids {
            self.doc.cables.get_mut(id).unwrap().length_mm = Some(mm);
        }
        self.history.push(before);
        self.status = format!("{} cordon(s) / {mm} mm", ids.len());
    }

    #[cfg(test)]
    fn paint(&mut self, index: usize) {
        self.paint_cables(Some(index));
    }

    #[cfg(test)]
    fn paint_cables(&mut self, color: Option<usize>) {
        let ids: Vec<_> = self
            .selected_ids()
            .into_iter()
            .filter(|id| self.doc.cables[id].color != color)
            .collect();
        if ids.is_empty() {
            return;
        }
        let old = self.snapshot(ids.iter().copied());
        for id in &ids {
            self.doc.cables.get_mut(id).unwrap().color = color;
        }
        self.history.push(old);
        self.status = format!("Couleur appliquee a {} cables", ids.len());
    }
    pub fn delete(&mut self) {
        if let Selection::Frame(id) = self.sel {
            if self.frames.contains_key(&id) {
                self.edit_frame(id, None);
                self.reset_edit();
                self.status = "Conteneur dissocié / Ctrl+Z : annuler".into();
            }
            return;
        }
        if matches!(self.sel, Selection::Unit(_) | Selection::Units(_)) {
            let units: Vec<_> = self.selected_units().into_iter().collect();
            let count = units.len();
            if let Ok(change) = self.swap_removed_units(Change::Remove(units)) {
                self.history.push_change(change);
                self.reset_edit();
                self.status =
                    format!("{count} module(s) et leurs cordons retirés / Ctrl+Z : annuler");
            }
            return;
        }
        let ids = self.selected_ids();
        if ids.is_empty() {
            return;
        }
        let old = self.snapshot(ids.iter().copied());
        for id in &ids {
            self.doc.cables.remove(id);
        }
        self.record(old);
        self.reset_edit();
        self.status = format!("{} cables retires   /   Ctrl+Z : annuler", ids.len());
    }

    fn swap_removed_units(&mut self, change: Change) -> Result<Change, Change> {
        let inverse = match change {
            Change::Remove(units) => {
                if units.is_empty() || units.iter().any(|&unit| self.doc.instance(unit).is_none()) {
                    return Err(Change::Remove(units));
                }
                Change::Restore(units.into_iter().map(|unit| self.take_unit(unit)).collect())
            }
            Change::Restore(restorations) => {
                // Later removals must be restored before earlier ones that own their shared cables.
                let (removed, placements): (Vec<_>, Vec<_>) =
                    restorations.into_iter().rev().unzip();
                let units = match self.doc.restore_units(removed) {
                    Ok(units) => units,
                    Err(removed) => {
                        return Err(Change::Restore(
                            removed.into_iter().zip(placements).rev().collect(),
                        ));
                    }
                };
                for (&unit, placement) in units.iter().zip(placements) {
                    self.restore_unit_placement(unit, placement);
                }
                Change::Remove(units.into_iter().rev().collect())
            }
            _ => unreachable!("a unit removal or restoration"),
        };
        self.sync_racks();
        self.update_rear_links();
        self.update_viewports();
        self.sidebar_offset = self
            .sidebar_offset
            .min(self.parc_rows().len().saturating_sub(self.sidebar_rows()));
        Ok(inverse)
    }

    fn take_unit(&mut self, unit: UnitId) -> Restoration {
        let value = self
            .doc
            .remove_unit(unit)
            .expect("validated module selection");
        let mut sources = Vec::new();
        let mut index = 0;
        self.signal_sources.retain(|source| {
            if source.end.unit == unit {
                sources.push((index, source.clone()));
            }
            index += 1;
            source.end.unit != unit
        });
        let frame = self.frame_for(unit).map(|id| {
            let f = self.frames.get_mut(&id).unwrap();
            let old = f.clone();
            f.members.remove(&unit);
            if let Some(rack) = &mut f.rack {
                rack.order.retain(|&member| member != unit);
            } else if f.members.is_empty() {
                self.frames.remove(&id);
            }
            (id, old)
        });
        let take_relations = |relations: &mut BTreeSet<(UnitId, UnitId)>| {
            let mut removed = Vec::new();
            relations.retain(|&(a, b)| {
                if a == unit || b == unit {
                    removed.push((a, b));
                    false
                } else {
                    true
                }
            });
            removed
        };
        let placement = Placement {
            drawings: self.take_removed_drawings(),
            open_relations: take_relations(&mut self.open_relations),
            suspended_relations: self
                .suspended_relations
                .as_mut()
                .map_or_else(Vec::new, take_relations),
            frame,
            sources,
            rear: self.layout.blocks.remove(&unit),
            front: self.front_layout.blocks.remove(&unit),
            color: self.module_colors.remove(&unit),
        };
        (value, placement)
    }

    fn restore_unit_placement(&mut self, unit: UnitId, placement: Placement) {
        self.routes.extend(placement.drawings);
        self.open_relations.extend(placement.open_relations);
        if !placement.suspended_relations.is_empty() {
            self.suspended_relations
                .get_or_insert_with(BTreeSet::new)
                .extend(placement.suspended_relations);
        }
        if let Some((id, frame)) = placement.frame {
            self.frames.insert(id, frame);
        }
        if let Some(rear) = placement.rear {
            self.layout.blocks.insert(unit, rear);
        }
        if let Some(front) = placement.front {
            self.front_layout.blocks.insert(unit, front);
        }
        if let Some(color) = placement.color {
            self.module_colors.insert(unit, color);
        }
        for (index, source) in placement.sources {
            self.signal_sources
                .insert(index.min(self.signal_sources.len()), source);
        }
    }
    pub fn range_policy(&mut self) {
        if self.matrix.is_some() {
            self.skip_busy = !self.skip_busy;
            self.status = if self.skip_busy {
                "Matrice / Sauter les prises occupées"
            } else {
                "Matrice / Plage contiguë"
            }
            .into();
            if let Some(crate::app::Drag::MatrixPatch { target, .. }) = &mut self.drag {
                *target = None;
            }
        } else if matches!(self.sel, Selection::Ports(_)) {
            self.skip_busy = !self.skip_busy;
            self.range_preview();
        }
    }
    pub(crate) fn range_preview(&mut self) {
        self.range_targets.clear();
        let Selection::Ports(src) = &self.sel else {
            return;
        };
        let mode = if self.skip_busy { "Libres" } else { "Contigu" };
        let Some(start) = &self.range_start else {
            self.status = format!(
                "{} prises / {mode} / Cliquer sur un point de depart PB",
                src.len()
            );
            return;
        };
        self.status = match self.doc.plan_range(src, start, self.skip_busy) {
            Ok((dst, skipped)) => {
                self.range_targets = dst.clone();
                format!(
                    "{}: {} {}>{} .. {}>{} / {} sautes / {} / Entree: relier",
                    self.doc.alias(start.unit),
                    src.len(),
                    self.doc.socket(&src[0]).unwrap().label,
                    self.doc.socket(&dst[0]).unwrap().label,
                    self.doc.socket(src.last().unwrap()).unwrap().label,
                    self.doc.socket(dst.last().unwrap()).unwrap().label,
                    skipped,
                    mode
                )
            }
            Err(msg) => format!("{msg} / {mode} / G : changer de mode"),
        };
    }
    pub fn commit_range(&mut self) {
        let (Selection::Ports(src), Some(start)) = (&self.sel, &self.range_start) else {
            return;
        };
        match self.doc.connect_range(src, start, self.skip_busy) {
            Ok(ids) => self.connected_batch(ids),
            Err(msg) => self.status = msg.into(),
        }
    }
    pub(crate) fn connected_batch(&mut self, ids: Vec<u32>) {
        self.created(&ids);
        self.status = format!("{} câbles créés / Ctrl+Z : annuler", ids.len());
        self.sel = Selection::Group(ids.into_iter().collect());
        self.range_start = None;
        self.range_targets.clear();
    }
    pub(crate) fn pick_pin(&self, s: P, from: Option<&End>) -> Result<Option<End>, &'static str> {
        self.pick_pin_in(self.view, s, from)
    }

    pub(crate) fn pick_pin_in(
        &self,
        view: View,
        s: P,
        from: Option<&End>,
    ) -> Result<Option<End>, &'static str> {
        let camera = self.camera_for(view);
        if !camera.viewport.contains(s) {
            return Ok(None);
        }
        let mut found = Vec::new();
        let icon_reach = f64::from(CONNECTOR_RADIUS);
        let reach = if self.show_connector_icons {
            (icon_reach + 1.).max(8.)
        } else {
            8.
        };
        for (&unit, b) in &self.layout_for(view).blocks {
            if self.hidden_in(unit, view) {
                continue;
            }
            if !b.ports_visible(camera) {
                continue;
            }
            let corner = camera.screen(b.pos);
            let end = camera.screen(b.pos + b.size);
            if s.x < corner.x - reach
                || s.y < corner.y - reach
                || s.x > end.x + reach
                || s.y > end.y + reach
            {
                continue;
            }
            for pin in &b.pins {
                let center = camera.screen(b.pos + pin.offset);
                let delta = s - center;
                let d = delta.x.hypot(delta.y);
                let pitch = b.pin_pitch(pin) * camera.zoom;
                if d <= 8.
                    || (s.x - center.x.round()).abs() <= icon_reach
                        && (s.y - center.y.round()).abs() <= icon_reach
                        && connector_icon_fits(self.show_connector_icons, pitch)
                        && self
                            .doc
                            .socket(&pin.end)
                            .is_some_and(|socket| socket.connector_kind() != ConnectorKind::Unknown)
                {
                    let valid = from.is_none_or(|e| self.doc.validate_drop(e, &pin.end).is_ok());
                    found.push((!valid, d, &pin.end, pitch));
                }
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
        let Some(first) = found.first() else {
            return Ok(None);
        };
        if first.3 < 5.
            || found
                .get(1)
                .is_some_and(|next| next.0 == first.0 && next.1 - first.1 < 1.5)
        {
            return Err("Prises trop proches : zoomer");
        }
        Ok(Some(first.2.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{BoxSelection, Menu};
    use crate::commands::{Chord, Command};
    use crate::selection::Rect;
    use crate::{
        document::{Document, Origin},
        layout::p,
    };
    fn app() -> App {
        App::new(1000, 532)
    }

    #[test]
    fn deleting_two_units_restores_their_shared_cable_and_dependents_in_one_step() {
        let mut doc = Document::empty();
        let [a, b, c, d] = std::array::from_fn(|_| doc.install_patchbay(4).unwrap());
        let ab = doc
            .connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
            .unwrap();
        let ac = doc
            .connect(End::new(a, "rear-top-2"), End::new(c, "rear-bottom-2"))
            .unwrap();
        let cd = doc
            .connect(End::new(c, "rear-top-1"), End::new(d, "rear-bottom-1"))
            .unwrap();
        doc.connect(End::new(a, "front-top-3"), End::new(b, "front-bottom-3"))
            .unwrap();
        doc.set_normal_mode(a, 2, Some(NormalMode::Thru));
        let preset = doc.capture_patch();
        doc.swap_preset("Test".into(), Some(preset.clone()));
        let mut pair = doc.propose_multipair(&BTreeSet::from([ab, ac])).unwrap();
        pair.name = "Multipaire test".into();
        let pair_id = doc.next_multipair().unwrap();
        doc.swap_multipair(pair_id, Some(pair.clone())).unwrap();
        let cables = doc.cables.clone();
        let mut app = App::with_document(1024, 600, doc);
        app.execute(Command::Rear);
        let bounds = |app: &App, unit| {
            let block = &app.layout.blocks[&unit];
            Rect {
                a: app.camera.screen(block.pos) - p(1., 1.),
                b: app.camera.screen(block.pos + block.size) + p(1., 1.),
            }
        };
        let frame = wirebay::document::project::StudioFrame {
            rack: None,
            members: BTreeSet::from([a, b, c]),
            name: "Régie".into(),
            color: 2,
            locked: false,
            folded: false,
        };
        app.frames.insert(1, frame.clone());
        app.open_relations.insert((a, b));
        app.module_colors.insert(b, 5);
        let drawing = RouteDrawing {
            label: Some(0.6),
            guides: Vec::new(),
        };
        app.routes.insert((ab, false), drawing.clone());
        let rear_pos = app.layout.blocks[&b].pos;
        let front_pos = app.front_layout.blocks[&b].pos;
        app.finish_canvas_box(bounds(&app, a), BoxSelection::Replace);
        app.finish_canvas_box(bounds(&app, a), BoxSelection::Extend);
        assert!(app.sel == Selection::Unit(a));
        app.finish_canvas_box(bounds(&app, b), BoxSelection::Extend);
        assert!(matches!(&app.sel, Selection::Units(units) if *units == BTreeSet::from([a, b])));

        app.toggle_menu(Menu::Edit);
        app.dispatch_key(Chord::new(0xff1b, 0), 0xff1b);
        app.dispatch_key(Chord::new(0xffff, 0), 0xffff);
        assert_eq!(app.doc.units().collect::<Vec<_>>(), vec![c, d]);
        assert_eq!(app.doc.cables.keys().copied().collect::<Vec<_>>(), vec![cd]);
        assert_eq!(app.frames[&1].members, BTreeSet::from([c]));
        assert_eq!(app.doc.multipairs()[&pair_id], pair);
        assert_eq!(app.doc.multipairs()[&pair_id].connected(&app.doc), 0);
        assert!(app.doc.apply_patch(preset.clone()).is_err());
        assert_eq!(app.history.undo.len(), 1);
        app.undo(false);
        assert_eq!(app.doc.cables, cables);
        assert_eq!(app.doc.capture_patch(), preset);
        assert_eq!(app.doc.multipairs()[&pair_id].connected(&app.doc), 2);
        assert_eq!(app.frames[&1], frame);
        assert_eq!(app.routes[&(ab, false)], drawing);
        assert!(app.open_relations.contains(&(a, b)));
        assert_eq!(app.module_colors[&b], 5);
        assert_eq!(app.layout.blocks[&b].pos, rear_pos);
        assert_eq!(app.front_layout.blocks[&b].pos, front_pos);
        app.undo(true);
        assert_eq!(app.doc.units().collect::<Vec<_>>(), vec![c, d]);
        assert_eq!(app.doc.cables.keys().copied().collect::<Vec<_>>(), vec![cd]);
    }

    #[test]
    fn a_click_on_an_unsnapped_unit_only_selects_it() {
        let mut doc = Document::empty();
        let unit = doc.install_patchbay(4).unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.execute(Command::Rear);
        let block = app.layout.blocks.get_mut(&unit).unwrap();
        block.pos = block.pos + p(1., 3.);
        let before = block.pos;
        let target = app.camera.screen(block.pos + block.size * 0.5);
        app.press(1, target, false, false);
        app.motion(target + p(1., 0.));
        app.release();
        assert!(app.sel == Selection::Unit(unit));
        assert_eq!(app.layout.blocks[&unit].pos, before);
        assert!(!app.history.can_step(false));
    }
    #[test]
    fn one_pixel_at_low_zoom_does_not_move_selected_units() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.execute(Command::Rear);
        app.camera.zoom = 0.2;
        let start = p(100., 100.);
        let at = app.camera.screen(start);
        let origins = vec![
            (a, app.layout.blocks[&a].pos),
            (b, app.layout.blocks[&b].pos),
        ];
        app.drag = Some(crate::app::Drag::Blocks {
            start,
            origins: origins.clone(),
        });
        app.motion(at + p(1., 0.));
        app.release();
        for (id, origin) in origins {
            assert_eq!(app.layout.blocks[&id].pos, origin);
        }
        assert!(!app.history.can_step(false));
    }

    #[test]
    fn demo_covers_each_unit_and_leaves_reference_intact() {
        let a = app();
        for u in a.doc.units() {
            assert!(a
                .doc
                .cables
                .values()
                .any(|c| c.a.unit == u || c.b.unit == u));
        }
        assert_eq!(
            a.doc
                .cables
                .values()
                .filter(|c| c.origin == Origin::Studio)
                .count(),
            82
        );
        let width = |u: &str| a.layout.blocks[&crate::document::reference_unit(u)].size.x;
        assert!(width("DL241") < width("OCTOPRE") && width("OCTOPRE") < width("CR1604"));
    }
    #[test]
    fn ambiguous_and_dense_pins_are_refused_in_screen_coordinates() {
        let mut a = app();
        a.focus(crate::document::reference_unit("PB-01"));
        let center = End::new(crate::document::reference_unit("PB-01"), "rear-top-18");
        let next = End::new(crate::document::reference_unit("PB-01"), "rear-top-19");
        let at = a.camera.screen(a.layout.anchor(&center));
        a.camera.scale(at, 0.3);
        let at = a.camera.screen(a.layout.anchor(&center));
        let b = a.camera.screen(a.layout.anchor(&next));
        let mid = p((at.x + b.x) / 2., at.y);
        assert!(a.pick_pin(mid, None).is_err());
        assert_eq!(a.pick_pin(at, None).unwrap(), Some(center.clone()));
        a.camera.scale(at, 0.1);
        assert_eq!(a.pick_pin(at, None).unwrap(), None);
    }
    #[test]
    fn invalid_drop_and_escape_preserve_original() {
        let mut a = app();
        a.focus(crate::document::reference_unit("PB-01"));
        let from = End::new(crate::document::reference_unit("PB-01"), "rear-top-1");
        let s = a.camera.screen(a.layout.anchor(&from));
        let original = a.doc.cables.clone();
        let id = a.doc.attached(&from).unwrap();
        for t in [
            a.camera.screen(a.layout.anchor(&End::new(
                crate::document::reference_unit("PB-01"),
                "rear-top-2",
            ))),
            p(-1., 80.),
        ] {
            a.press(1, s, false, false);
            a.motion(t);
            a.release();
            assert_eq!(a.doc.cables, original);
        }
        let dest = End::new(crate::document::reference_unit("PB-01"), "rear-top-17");
        let t = a.camera.screen(a.layout.anchor(&dest));
        a.press(1, s, false, false);
        a.motion(t);
        a.cancel();
        a.release();
        assert_eq!(a.doc.cables, original);
        assert!(a.history.undo.is_empty());
        a.press(1, s, false, false);
        a.motion(s + p(2., 0.));
        a.release();
        assert!(a.sel == Selection::Cable(id));
        a.paint(2);
        a.press(1, s, false, false);
        a.motion(t + p(2., 0.));
        a.release();
        assert_eq!(a.doc.attached(&dest), Some(id));
        assert_eq!(a.doc.cables[&id].color, Some(2));
        a.undo(false);
        assert_eq!(a.doc.attached(&from), Some(id));
        a.undo(true);
        assert_eq!(a.doc.attached(&dest), Some(id));
        assert!(a
            .doc
            .drop_end(
                &dest,
                End::new(crate::document::reference_unit("CR1604"), "mic1")
            )
            .is_err());
    }
    #[test]
    fn box_selection_uses_jacks_and_undo_is_collective() {
        let mut a = app();
        a.focus(crate::document::reference_unit("PB-01"));
        let anchor = |n| {
            a.camera.screen(a.layout.anchor(&End::new(
                crate::document::reference_unit("PB-01"),
                format!("rear-top-{n}"),
            )))
        };
        let rect = Rect {
            a: anchor(2) - p(2., 2.),
            b: anchor(1) + p(2., 2.),
        };
        a.finish_canvas_box(rect, crate::app::BoxSelection::Replace);
        assert!(matches!(&a.sel, Selection::Ports(ends) if ends.len() == 2));
        let pair = a
            .rear_links
            .iter()
            .find(|(pair, ids)| {
                pair.0 == crate::document::reference_unit("PB-01") && ids.len() >= 2
            })
            .unwrap();
        let selected = pair.1.clone();
        let pair = *pair.0;
        a.toggle_relation(pair);
        a.set_cables(selected.clone(), false);
        a.paint(1);
        assert_eq!(
            selected.len(),
            a.doc.cables.values().filter(|c| c.color == Some(1)).count()
        );
        a.set_cables(selected.clone(), true);
        assert!(a.selected_ids().is_empty());
        a.set_cables(selected.clone(), false);
        let old = a.doc.cables.clone();
        a.delete();
        assert_eq!(a.doc.cables.len() + selected.len(), old.len());
        a.undo(false);
        assert_eq!(a.doc.cables, old);
    }

    #[test]
    fn box_does_not_select_folded_cords_at_low_zoom() {
        let mut a = app();
        a.camera.zoom = 0.1;
        let (&pair, expected) = a.rear_links.first_key_value().unwrap();
        let expected = expected.clone();
        let pin = a.doc.cables[expected.first().unwrap()].a.clone();
        let anchor = a.camera.screen(a.layout.anchor(&pin));
        let rect = |center| Rect {
            a: center - p(0.5, 0.5),
            b: center + p(0.5, 0.5),
        };
        a.finish_canvas_box(rect(anchor), crate::app::BoxSelection::Replace);
        assert!(a.selected_ids().is_empty());
        let center = a
            .rear_badges()
            .into_iter()
            .find(|(id, _)| *id == pair)
            .unwrap()
            .1;
        a.finish_canvas_box(rect(center), crate::app::BoxSelection::Replace);
        assert!(a.selected_ids().is_empty());
    }
    #[test]
    fn ordered_ranges_are_atomic_and_undoable() {
        for n in [8, 16] {
            let mut a = app();
            let u = crate::document::reference_unit(if n == 8 { "UMC1820" } else { "CR1604" });
            let src: Vec<_> = (1..=n)
                .map(|i| End::new(u, format!("{}{i}", if n == 8 { "in" } else { "line" })))
                .collect();
            for e in &src {
                if let Some(id) = a.doc.attached(e) {
                    a.doc.cables.remove(&id);
                }
            }
            let old = a.doc.cables.clone();
            let start = End::new(crate::document::reference_unit("PB-02"), "rear-top-18");
            a.sel = Selection::Ports(src.clone());
            a.range_start = Some(start);
            a.commit_range();
            assert_eq!(a.doc.cables, old);
            // Empty a row for the 16-channel test. Keep point 2 occupied to exercise skipping.
            for i in 1..=24 {
                let e = End::new(
                    crate::document::reference_unit("PB-01"),
                    format!("rear-bottom-{i}"),
                );
                if i != 2 {
                    if let Some(id) = a.doc.attached(&e) {
                        a.doc.cables.remove(&id);
                    }
                }
            }
            let start = End::new(crate::document::reference_unit("PB-01"), "rear-bottom-1");
            assert!(a.doc.plan_range(&src, &start, false).is_err());
            let (dst, skipped) = a.doc.plan_range(&src, &start, true).unwrap();
            assert_eq!(skipped, 1);
            assert_eq!(dst[1].socket, "rear-bottom-3");
            a.layout
                .rotate(&a.doc, crate::document::reference_unit("PB-01"));
            assert_eq!(a.doc.plan_range(&src, &start, true).unwrap().0, dst);
            let before = a.doc.cables.clone();
            a.range_start = Some(start);
            a.range_policy();
            a.commit_range();
            assert_eq!(a.selected_ids().len(), n);
            for (e, t) in src.iter().zip(dst) {
                assert_eq!(a.doc.cables[&a.doc.attached(e).unwrap()].b, t);
            }
            a.undo(false);
            assert_eq!(a.doc.cables, before);
        }
    }
}
