//! Session transactions, rectangle selection and rear-panel range patching.
use crate::instance::UnitId;
use crate::{
    app::{App, Selection, View},
    document::{
        Cable, ConnectorKind, End, NormalMode, PatchLabelOverride, PatchState, RemovedUnit,
    },
    layout::{connector_icon_fits, Block, CONNECTOR_RADIUS, P},
    selection::Rect,
};
use std::collections::{BTreeSet, VecDeque};
use wirebay::document::inventory::CableSpec;
use wirebay::document::multipair::Multipair;

type Saved = Vec<(u32, Option<Cable>)>;
enum Change {
    Multipair(u32, Option<Multipair>),
    Positions(Vec<(UnitId, P)>),
    Cables(Saved),
    Mode(UnitId, usize, Option<NormalMode>),
    Patch(PatchState),
    Presets(Vec<(String, Option<PatchState>)>),
    Stock(CableSpec, u32),
    Label(End, Option<PatchLabelOverride>),
    Restore(Box<RemovedUnit>, Box<Placement>),
    Remove(UnitId),
}
struct Placement {
    rear: Block,
    front: Option<Block>,
    color: Option<usize>,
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
            Change::Cables(cables) => cables
                .iter()
                .filter_map(|(_, c)| c.as_ref())
                .all(compatible),
            Change::Restore(unit, _) => unit.cables().all(compatible),
            Change::Patch(state) => state.compatible_routes(u, def),
            _ => true,
        })
    }
    pub(crate) fn push(&mut self, entry: Saved) {
        if entry.is_empty() {
            return;
        }
        self.push_change(Change::Cables(entry));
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
    pub(crate) fn record_positions(&mut self, origins: Vec<(UnitId, P)>) {
        if origins
            .iter()
            .any(|&(unit, origin)| self.layout.blocks[&unit].pos != origin)
        {
            self.history.push_change(Change::Positions(origins));
        }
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
        let previous = self.doc.owned_stock(spec);
        self.doc.set_stock(spec, owned)?;
        if previous != owned {
            self.history.push_change(Change::Stock(spec, previous));
        }
        Ok(())
    }

    pub(crate) fn recall_patch(&mut self, state: PatchState) -> Result<(), String> {
        if let Some(inverse) = self.doc.apply_patch(state)? {
            self.history.push_change(Change::Patch(inverse));
            self.refresh_signal();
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
        let next = match current {
            None => Some(NormalMode::Thru),
            Some(NormalMode::Thru) => Some(NormalMode::HalfNormal),
            Some(NormalMode::HalfNormal) => Some(NormalMode::Normal),
            Some(NormalMode::Normal) => None,
        };
        self.doc.set_normal_mode(unit, pair, next);
        self.refresh_signal();
        self.history.push_change(Change::Mode(unit, pair, current));
        self.reset_edit();
        self.status = self.normal_mode_status(unit, pair);
    }

    pub(crate) fn normal_mode_status(&self, unit: UnitId, pair: usize) -> String {
        match self.doc.normal_mode(unit, pair) {
            None => format!(
                "{} / {pair:02} / Mode non renseigne / Clic : changer",
                self.doc.alias(unit)
            ),
            Some(mode) => format!(
                "{} / {pair:02} / {} / {} / Saisi / Clic : changer",
                self.doc.alias(unit),
                mode.name(),
                match self.doc.normal_continuity(unit, pair) {
                    Some(true) => "Top > Bottom",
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
    pub(crate) fn record(&mut self, entry: Saved) {
        self.history.push(entry);
        self.update_rear_links();
    }
    pub(crate) fn created(&mut self, ids: &[u32]) {
        self.record(ids.iter().map(|&id| (id, None)).collect())
    }
    pub(crate) fn record_placement(&mut self, unit: UnitId) {
        self.history.push_change(Change::Remove(unit));
    }
    pub fn undo(&mut self, redo: bool) {
        let Some(entry) = (if redo {
            self.history.redo.pop()
        } else {
            self.history.undo.pop_back()
        }) else {
            return;
        };
        let inverse = match entry {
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
            Change::Cables(entries) => {
                let inverse = self.snapshot(entries.iter().map(|t| t.0));
                for (id, c) in entries {
                    if let Some(c) = c {
                        self.doc.cables.insert(id, c);
                    } else {
                        self.doc.cables.remove(&id);
                    }
                }
                self.update_rear_links();
                Change::Cables(inverse)
            }
            Change::Mode(unit, pair, previous) => {
                let current = self.doc.normal_mode(unit, pair);
                self.doc.set_normal_mode(unit, pair, previous);
                self.refresh_signal();
                Change::Mode(unit, pair, current)
            }
            Change::Patch(state) => match self.doc.apply_patch(state.clone()) {
                Ok(inverse) => {
                    if inverse.is_some() {
                        self.refresh_signal();
                    }
                    Change::Patch(inverse.unwrap_or(state))
                }
                Err(error) => {
                    let change = Change::Patch(state);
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
                let current = self.doc.owned_stock(spec);
                self.doc
                    .set_stock(spec, previous)
                    .expect("recorded stock reference");
                Change::Stock(spec, current)
            }
            Change::Label(end, previous) => {
                let current = self.swap_label(end.clone(), previous);
                Change::Label(end, current)
            }
            Change::Remove(unit) => {
                let Some(change) = self.remove_unit(unit) else {
                    return;
                };
                change
            }
            Change::Restore(value, placement) => match self.doc.restore_unit(*value) {
                Ok(unit) => {
                    self.layout.blocks.insert(unit, placement.rear);
                    if let Some(front) = placement.front {
                        self.front_layout.blocks.insert(unit, front);
                    }
                    if let Some(color) = placement.color {
                        self.module_colors.insert(unit, color);
                    }
                    self.update_rear_links();
                    self.update_viewports();
                    Change::Remove(unit)
                }
                Err(value) => {
                    let change = Change::Restore(value, placement);
                    if redo {
                        self.history.redo.push(change);
                    } else {
                        self.history.undo.push_back(change);
                    }
                    self.status = "Restauration impossible : appareil ou prises en conflit".into();
                    return;
                }
            },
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
    pub fn paint(&mut self, index: usize) {
        let ids = self.selected_ids();
        if ids.is_empty() {
            return;
        }
        let old = self.snapshot(ids.iter().copied());
        for id in &ids {
            self.doc.cables.get_mut(id).unwrap().color = Some(index);
        }
        self.history.push(old);
        self.status = format!("Couleur appliquee a {} cables", ids.len());
    }
    pub fn delete(&mut self) {
        if let Selection::Unit(unit) = self.sel {
            let alias = self.doc.alias(unit).to_owned();
            if let Some(change) = self.remove_unit(unit) {
                self.history.push_change(change);
                self.reset_edit();
                self.status = format!("{alias} et ses cordons ont ete retires / Ctrl+Z : annuler");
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

    fn remove_unit(&mut self, unit: UnitId) -> Option<Change> {
        let value = self.doc.remove_unit(unit)?;
        let placement = Placement {
            rear: self.layout.blocks.remove(&unit).unwrap(),
            front: self.front_layout.blocks.remove(&unit),
            color: self.module_colors.remove(&unit),
        };
        self.update_rear_links();
        self.update_viewports();
        self.sidebar_offset = self.sidebar_offset.min(
            self.visible_units()
                .count()
                .saturating_sub(self.sidebar_rows()),
        );
        Some(Change::Restore(Box::new(value), Box::new(placement)))
    }
    pub(crate) fn finish_box(&mut self, r: Rect, ports: bool, toggle: bool) {
        let camera = *self.active_camera();
        let screen = r;
        let r = Rect {
            a: camera.world(r.a),
            b: camera.world(r.b),
        };
        self.pending = None;
        self.range_start = None;
        self.range_targets.clear();
        if ports {
            let mut selected = if toggle {
                match &self.sel {
                    Selection::Ports(p) => p.clone(),
                    _ => vec![],
                }
            } else {
                vec![]
            };
            for b in self.layout.blocks.values() {
                if !b.ports_visible(&camera) {
                    continue;
                }
                for pin in &b.pins {
                    if r.contains(b.pos + pin.offset) {
                        if let Some(i) = selected.iter().position(|e| *e == pin.end) {
                            selected.remove(i);
                        } else {
                            selected.push(pin.end.clone());
                        }
                    }
                }
            }
            if selected.is_empty() {
                self.sel = Selection::None;
                self.status = "Aucune prise selectionnee".into();
                return;
            }
            let b = &self.layout.blocks[&selected[0].unit];
            let row = b
                .pins
                .iter()
                .find(|p| p.end == selected[0])
                .unwrap()
                .far_side;
            let ordered: Vec<_> = b
                .pins
                .iter()
                .filter(|p| p.far_side == row && selected.contains(&p.end))
                .map(|p| p.end.clone())
                .collect();
            let group = &self.doc.socket(&selected[0]).unwrap().group;
            if ordered.len() != selected.len()
                || selected
                    .iter()
                    .any(|e| &self.doc.socket(e).unwrap().group != group)
            {
                self.status = "Choisir un groupe sur une seule rangee".into();
                self.sel = Selection::None;
                return;
            }
            self.status = format!(
                "{} prises   /   Cliquer un depart sur une rangee de PB",
                ordered.len()
            );
            self.sel = Selection::Ports(ordered);
        } else {
            let front = self.view == View::Front;
            let layout = self.active_layout();
            let mut hits: BTreeSet<_> = self
                .doc
                .cables
                .iter()
                .filter(|(_, cable)| {
                    cable.is_front() == front
                        && cable.ends().any(|end| {
                            layout.blocks[&end.unit].ports_visible(&camera)
                                && r.contains(layout.anchor(end))
                        })
                })
                .map(|(&id, _)| id)
                .collect();
            if hits.is_empty() && !front && self.show_rear_links {
                hits.extend(
                    self.rear_links
                        .iter()
                        .filter_map(|(&pair, ids)| {
                            let (_, _, center) = self.rear_line(pair);
                            (camera.viewport.contains(center) && screen.contains(center))
                                .then_some(ids)
                        })
                        .flatten()
                        .copied(),
                );
            }
            let ids = if toggle {
                self.selected_ids()
                    .symmetric_difference(&hits)
                    .copied()
                    .collect()
            } else {
                hits
            };
            self.status = format!(
                "{} cables   /   1-4 : couleur   /   Suppr : retirer",
                ids.len()
            );
            self.sel = if ids.is_empty() {
                Selection::None
            } else {
                Selection::Group(ids)
            };
        }
    }
    pub fn range_policy(&mut self) {
        if matches!(self.sel, Selection::Ports(_)) {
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
            Ok(ids) => {
                self.created(&ids);
                self.status = format!(
                    "{} cables crees   /   1-4 : couleur   /   Ctrl+Z : annuler",
                    ids.len()
                );
                self.sel = Selection::Group(ids.into_iter().collect());
                self.range_start = None;
                self.range_targets.clear();
            }
            Err(msg) => self.status = msg.into(),
        }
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
        for b in self.layout_for(view).blocks.values() {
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
    use crate::{document::Origin, layout::p};
    fn app() -> App {
        App::new(1000, 532)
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
            s + p(0., -33.),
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
            a: anchor(1) - p(2., 2.),
            b: anchor(2) + p(2., 2.),
        };
        a.finish_box(rect, false, false);
        let selected = a.selected_ids();
        assert!(selected.len() >= 2);
        a.paint(1);
        assert_eq!(
            selected.len(),
            a.doc.cables.values().filter(|c| c.color == Some(1)).count()
        );
        a.finish_box(rect, false, true);
        assert!(a.selected_ids().is_empty());
        a.finish_box(rect, false, false);
        let old = a.doc.cables.clone();
        a.delete();
        assert_eq!(a.doc.cables.len() + selected.len(), old.len());
        a.undo(false);
        assert_eq!(a.doc.cables, old);
    }

    #[test]
    fn box_moves_from_visible_jacks_to_aggregate_badges_at_low_zoom() {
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
        a.finish_box(rect(anchor), false, false);
        assert!(a.selected_ids().is_empty());
        let (_, _, center) = a.rear_line(pair);
        a.finish_box(rect(center), false, false);
        assert_eq!(a.selected_ids(), expected);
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
