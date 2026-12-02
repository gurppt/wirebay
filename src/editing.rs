//! Session transactions, rectangle selection and rear-panel range patching.
use crate::instance::UnitId;
use crate::{
    app::{App, Selection, View},
    document::{Cable, End, NormalMode},
    layout::P,
    selection::Rect,
};
use std::collections::{BTreeSet, VecDeque};

type Saved = Vec<(u32, Option<Cable>)>;
enum Change {
    Cables(Saved),
    Mode(UnitId, usize, Option<NormalMode>),
}
#[derive(Default)]
pub struct History {
    undo: VecDeque<Change>,
    redo: Vec<Change>,
}
impl History {
    pub fn compatible(
        &self,
        doc: &crate::document::Document,
        u: UnitId,
        def: &crate::document::Definition,
    ) -> bool {
        self.undo
            .iter()
            .chain(&self.redo)
            .flat_map(|entry| match entry {
                Change::Cables(cables) => cables.as_slice(),
                Change::Mode(..) => &[],
            })
            .filter_map(|(_, c)| c.as_ref())
            .flat_map(|c| c.ends())
            .filter(|e| e.unit == u)
            .all(|e| {
                doc.socket(e).is_some_and(|old| {
                    def.sockets.iter().any(|s| {
                        s.id == old.id && s.role == old.role && s.connector == old.connector
                    })
                })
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
    pub(crate) fn cycle_normal_mode(&mut self, unit: UnitId, pair: usize) {
        let current = self.doc.normal_mode(unit, pair);
        let next = match current {
            None => Some(NormalMode::Thru),
            Some(NormalMode::Thru) => Some(NormalMode::HalfNormal),
            Some(NormalMode::HalfNormal) => Some(NormalMode::Normal),
            Some(NormalMode::Normal) => None,
        };
        self.doc.set_normal_mode(unit, pair, next);
        self.history.push_change(Change::Mode(unit, pair, current));
        self.reset_edit();
        self.status = self.normal_mode_status(unit, pair);
    }

    pub(crate) fn normal_mode_status(&self, unit: UnitId, pair: usize) -> String {
        match self.doc.normal_mode(unit, pair) {
            None => format!("{unit} / {pair:02} / Mode non renseigne / Clic : changer"),
            Some(mode) => format!(
                "{unit} / {pair:02} / {} / {} / Saisi / Clic : changer",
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
    }
    pub(crate) fn created(&mut self, ids: &[u32]) {
        self.record(ids.iter().map(|&id| (id, None)).collect())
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
            Change::Cables(entries) => {
                let inverse = self.snapshot(entries.iter().map(|t| t.0));
                for (id, c) in entries {
                    if let Some(c) = c {
                        self.doc.cables.insert(id, c);
                    } else {
                        self.doc.cables.remove(&id);
                    }
                }
                Change::Cables(inverse)
            }
            Change::Mode(unit, pair, previous) => {
                let current = self.doc.normal_mode(unit, pair);
                self.doc.set_normal_mode(unit, pair, previous);
                Change::Mode(unit, pair, current)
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
    pub(crate) fn finish_box(&mut self, r: Rect, ports: bool, toggle: bool) {
        let r = Rect {
            a: self.active_camera().world(r.a),
            b: self.active_camera().world(r.b),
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
            for (&u, b) in &self.layout.blocks {
                if u.is_bay() {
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
            let hits: BTreeSet<_> = self
                .doc
                .cables
                .iter()
                .filter(|(_, cable)| {
                    cable.is_front() == front
                        && cable
                            .ends()
                            .any(|end| r.contains(self.active_layout().anchor(end)))
                })
                .map(|(&id, _)| id)
                .collect();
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
                    start.unit,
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
        if !self.in_canvas(s) {
            return Ok(None);
        }
        let mut found = Vec::new();
        let camera = self.active_camera();
        for b in self.active_layout().blocks.values() {
            if b.size.y * camera.zoom < 23. {
                continue;
            }
            let corner = camera.screen(b.pos);
            let end = camera.screen(b.pos + b.size);
            if s.x < corner.x - 8. || s.y < corner.y - 8. || s.x > end.x + 8. || s.y > end.y + 8. {
                continue;
            }
            for pin in &b.pins {
                let pos = camera.screen(b.pos + pin.offset);
                let d = (s.x - pos.x).hypot(s.y - pos.y);
                if d <= 8. {
                    let valid = from.is_none_or(|e| self.doc.validate_drop(e, &pin.end).is_ok());
                    let pitch = if b.horizontal {
                        (b.size.x - 16.) / pin.count as f64
                    } else {
                        16.
                    };
                    found.push((!valid, d, &pin.end, pitch * camera.zoom));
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
        let width = |u: &'static str| a.layout.blocks[&UnitId::from(u)].size.x;
        assert!(width("DL241") < width("OCTOPRE") && width("OCTOPRE") < width("CR1604"));
    }
    #[test]
    fn ambiguous_and_dense_pins_are_refused_in_screen_coordinates() {
        let mut a = app();
        a.focus("PB-01");
        let center = End::new("PB-01", "rear-top-18");
        let next = End::new("PB-01", "rear-top-19");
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
        a.focus("PB-01");
        let from = End::new("PB-01", "rear-top-1");
        let s = a.camera.screen(a.layout.anchor(&from));
        let original = a.doc.cables.clone();
        let id = a.doc.attached(&from).unwrap();
        for t in [
            s + p(0., -33.),
            a.camera
                .screen(a.layout.anchor(&End::new("PB-01", "rear-top-2"))),
            p(-1., 80.),
        ] {
            a.press(1, s, false, false);
            a.motion(t);
            a.release();
            assert_eq!(a.doc.cables, original);
        }
        let dest = End::new("PB-01", "rear-top-17");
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
        assert!(a.doc.drop_end(&dest, End::new("CR1604", "mic1")).is_err());
    }
    #[test]
    fn box_selection_uses_jacks_and_undo_is_collective() {
        let mut a = app();
        a.focus("PB-01");
        let anchor = |n| {
            a.camera
                .screen(a.layout.anchor(&End::new("PB-01", format!("rear-top-{n}"))))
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
    fn ordered_ranges_are_atomic_and_undoable() {
        for n in [8, 16] {
            let mut a = app();
            let u = if n == 8 { "UMC1820" } else { "CR1604" };
            let src: Vec<_> = (1..=n)
                .map(|i| End::new(u, format!("{}{i}", if n == 8 { "in" } else { "line" })))
                .collect();
            for e in &src {
                if let Some(id) = a.doc.attached(e) {
                    a.doc.cables.remove(&id);
                }
            }
            let old = a.doc.cables.clone();
            let start = End::new("PB-02", "rear-top-18");
            a.sel = Selection::Ports(src.clone());
            a.range_start = Some(start);
            a.commit_range();
            assert_eq!(a.doc.cables, old);
            // Empty a row for the 16-channel test. Keep point 2 occupied to exercise skipping.
            for i in 1..=24 {
                let e = End::new("PB-01", format!("rear-bottom-{i}"));
                if i != 2 {
                    if let Some(id) = a.doc.attached(&e) {
                        a.doc.cables.remove(&id);
                    }
                }
            }
            let start = End::new("PB-01", "rear-bottom-1");
            assert!(a.doc.plan_range(&src, &start, false).is_err());
            let (dst, skipped) = a.doc.plan_range(&src, &start, true).unwrap();
            assert_eq!(skipped, 1);
            assert_eq!(dst[1].socket, "rear-bottom-3");
            a.layout.rotate(&a.doc, "PB-01".into());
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
