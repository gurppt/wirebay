use super::{
    cords::{viewport_bounds, CROSS_STUB},
    App, View,
};
use crate::{
    document::{Cable, Document},
    instance::UnitId,
    layout::{p, Camera, P, SCENE_BITMAP_VISIBLE, SCENE_TITLE_PIXEL},
};
use std::collections::{BTreeMap, BTreeSet};
use wirebay::simulation::{Contact, Signal};

pub type DevicePair = (UnitId, UnitId);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RelationKey {
    Rear(DevicePair),
    Front(DevicePair),
    Cross { rear: UnitId, front: UnitId },
}

impl RelationKey {
    pub fn units(self) -> DevicePair {
        match self {
            Self::Rear(pair) | Self::Front(pair) => pair,
            Self::Cross { rear, front } => (rear, front),
        }
    }

    fn shows_on(self, face: View) -> bool {
        matches!(
            (self, face),
            (Self::Rear(_), View::Rear) | (Self::Front(_), View::Front)
        ) || matches!(self, Self::Cross { .. })
    }
}

pub(crate) struct RelationBadge {
    pub key: RelationKey,
    pub start: P,
    pub end: P,
    pub anchor: P,
    pub center: P,
}

pub struct RelationPicker {
    pub pairs: Vec<RelationKey>,
    pub area: crate::layout::Viewport,
    pub selected: usize,
}

impl RelationPicker {
    pub const ROW: usize = 19;
    pub fn first(&self) -> usize {
        self.selected.saturating_sub(self.rows().saturating_sub(1))
    }

    pub fn rows(&self) -> usize {
        (self.area.height.saturating_sub(24) as usize / Self::ROW).max(1)
    }
}

pub fn segment_distance(at: P, a: P, b: P) -> f64 {
    let d = b - a;
    let q = at - a;
    let span = d.x * d.x + d.y * d.y;
    let t = if span == 0. {
        0.
    } else {
        ((d.x * q.x + d.y * q.y) / span).clamp(0., 1.)
    };
    (q.x - d.x * t).hypot(q.y - d.y * t)
}

pub fn groups(doc: &Document) -> BTreeMap<DevicePair, BTreeSet<u32>> {
    let mut groups = BTreeMap::<_, BTreeSet<_>>::new();
    for (&id, cable) in &doc.cables {
        if cable.is_front() {
            continue;
        }
        let a = cable.a.unit;
        let neighbors = std::iter::once(cable.b.unit).chain(cable.third_end().map(|end| end.unit));
        for b in neighbors {
            groups.entry((a.min(b), a.max(b))).or_default().insert(id);
        }
    }
    groups
}

pub fn other_groups(doc: &Document) -> BTreeMap<RelationKey, BTreeSet<u32>> {
    let mut groups = BTreeMap::<_, BTreeSet<_>>::new();
    for (&id, cable) in &doc.cables {
        let pair = (cable.a.unit, cable.b.unit);
        let key = match (cable.a.is_front(), cable.b.is_front()) {
            (false, false) => continue,
            (true, true) => RelationKey::Front((pair.0.min(pair.1), pair.0.max(pair.1))),
            (false, true) => RelationKey::Cross {
                rear: pair.0,
                front: pair.1,
            },
            (true, false) => RelationKey::Cross {
                rear: pair.1,
                front: pair.0,
            },
        };
        groups.entry(key).or_default().insert(id);
    }
    groups
}

impl App {
    pub fn relation_ids(&self, key: RelationKey) -> Option<&BTreeSet<u32>> {
        match key {
            RelationKey::Rear(pair) => self.rear_links.get(&pair),
            _ => self.other_links.get(&key),
        }
    }

    pub(crate) fn connection_unfolded(&self, (a, b): DevicePair) -> bool {
        self.unfolded.contains(&a) || self.unfolded.contains(&b)
    }

    #[cfg(test)]
    pub(crate) fn toggle_relation(&mut self, pair: DevicePair) {
        self.toggle_relation_key(RelationKey::Rear(pair));
    }

    /// Unfold both devices of a synthetic relation, or fold them back when
    /// both are already unfolded.
    fn toggle_relation_key(&mut self, key: RelationKey) {
        let Some(count) = self.relation_ids(key).map(BTreeSet::len) else {
            return;
        };
        let pair = key.units();
        let units = [pair.0, pair.1];
        let unfold = units.iter().any(|unit| !self.unfolded.contains(unit));
        for &unit in &units {
            if unfold {
                self.unfolded.insert(unit);
            } else {
                self.unfolded.remove(&unit);
            }
        }
        self.status = format!(
            "{} / {} / {} câbles / {}",
            self.doc.alias(pair.0),
            self.doc.alias(pair.1),
            count,
            if unfold { "Déployés" } else { "Repliés" }
        );
    }

    /// Fold or unfold the connections of every selected device. If at least
    /// one selected device is folded, the whole selection unfolds.
    pub(crate) fn toggle_connection_fold(&mut self) {
        let units = self.selected_units();
        if units.is_empty() {
            self.status = "Sélectionner un appareil pour déployer ses connexions".into();
            return;
        }
        let unfold = units.iter().any(|unit| !self.unfolded.contains(unit));
        for unit in &units {
            if unfold {
                self.unfolded.insert(*unit);
            } else {
                self.unfolded.remove(unit);
            }
        }
        self.status = format!(
            "{} appareil(s) / connexions {}",
            units.len(),
            if unfold { "déployées" } else { "repliées" }
        );
    }

    pub(crate) fn rear_badges(&self) -> Vec<(DevicePair, P)> {
        self.relation_badges(View::Rear)
            .into_iter()
            .filter_map(|badge| match badge.key {
                RelationKey::Rear(pair) => Some((pair, badge.center)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn relation_badges(&self, face: View) -> Vec<RelationBadge> {
        self.relation_badges_for(face, self.camera_for(face))
    }

    pub(crate) fn relation_badges_for(&self, face: View, camera: &Camera) -> Vec<RelationBadge> {
        let area = camera.viewport;
        let bounds = viewport_bounds(camera);
        let pixel = camera.zoom * SCENE_TITLE_PIXEL;
        let step = Self::badge_height(pixel) + 6;
        let mut result = Vec::new();
        let rear = self.rear_links.keys().copied().map(RelationKey::Rear);
        let others = self.other_links.keys().copied();
        for key in rear.chain(others).filter(|key| key.shows_on(face)) {
            if self.connection_unfolded(key.units()) {
                continue;
            }
            let Some((start, end)) = self.relation_line(key, face, camera) else {
                continue;
            };
            let Some([visible_start, visible_end]) = bounds.clip_segment(start, end) else {
                continue;
            };
            let center = (visible_start + visible_end) * 0.5;
            let width = self.badge_width(key, pixel);
            let room = |candidate: P| {
                area.contains(candidate)
                    && result.iter().all(|other: &RelationBadge| {
                        let gap = width.max(self.badge_width(other.key, pixel));
                        (other.center.x - candidate.x).abs() >= f64::from(gap + 9)
                            || (other.center.y - candidate.y).abs() >= f64::from(step)
                    })
            };
            let point = std::iter::once(center)
                .chain((1..=3).flat_map(|i| {
                    let dy = f64::from(i * step);
                    let dx = f64::from(width + 10);
                    [
                        center + p(0., dy),
                        center - p(0., dy),
                        center + p(dx, dy),
                        center + p(-dx, -dy),
                    ]
                }))
                .find(|&at| room(at))
                .unwrap_or(center);
            result.push(RelationBadge {
                key,
                start,
                end,
                anchor: center,
                center: point,
            });
        }
        result
    }

    fn badge_width(&self, key: RelationKey, pixel: f64) -> i32 {
        if pixel < SCENE_BITMAP_VISIBLE {
            5
        } else {
            let chars = self.relation_ids(key).unwrap().len().max(1).ilog10() + 2;
            let chars = chars
                + if matches!(key, RelationKey::Cross { .. }) {
                    3
                } else {
                    0
                };
            ((5. * f64::from(chars) + 4.) * pixel).ceil() as i32
        }
    }

    fn badge_height(pixel: f64) -> i32 {
        if pixel < SCENE_BITMAP_VISIBLE {
            5
        } else {
            (11. * pixel).ceil() as i32
        }
    }

    pub(crate) fn relation_cable_signal(&self, key: RelationKey, cable: &Cable) -> Option<&Signal> {
        let simulation = self.signal.as_ref()?;
        let pair = key.units();
        let joins = |unit: UnitId| (cable.a.unit.min(unit), cable.a.unit.max(unit)) == pair;
        if let Some(insert) = &cable.insert_y {
            [
                (&cable.b, Contact::Send),
                (&insert.return_end, Contact::Return),
            ]
            .into_iter()
            .filter(|(end, _)| joins(end.unit))
            .filter_map(|(_, contact)| simulation.contact(&cable.a, contact))
            .filter(|s| s.conflict || !s.confirmed.is_empty() || !s.possible.is_empty())
            .max_by_key(|s| (s.conflict, s.confirmed.len(), s.possible.len()))
        } else if let Some(y) = &cable.distribution_y {
            [&cable.b, &y.branch]
                .into_iter()
                .filter(|end| joins(end.unit))
                .chain(std::iter::once(&cable.a))
                .filter_map(|end| simulation.contact(end, Contact::Jack))
                .filter(|s| s.conflict || !s.confirmed.is_empty() || !s.possible.is_empty())
                .max_by_key(|s| (s.conflict, s.confirmed.len(), s.possible.len()))
        } else {
            simulation.contact(&cable.b, Contact::Jack)?;
            simulation
                .contact(&cable.a, Contact::Jack)
                .filter(|s| s.conflict || !s.confirmed.is_empty() || !s.possible.is_empty())
        }
    }

    pub(crate) fn relation_signal(&self, key: RelationKey) -> Option<&Signal> {
        self.signal.as_ref()?;
        self.relation_ids(key)?
            .iter()
            .filter_map(|id| self.relation_cable_signal(key, &self.doc.cables[id]))
            .max_by_key(|s| (s.conflict, s.confirmed.len(), s.possible.len()))
    }

    pub(crate) fn rear_line(&self, pair: DevicePair) -> (P, P, P) {
        let camera = self.camera_for(View::Rear);
        let (start, end) = self
            .relation_line(RelationKey::Rear(pair), View::Rear, camera)
            .unwrap_or((p(0., 0.), p(0., 0.)));
        (start, end, (start + end) * 0.5)
    }

    pub(crate) fn rear_cable_signal(&self, pair: DevicePair, cable: &Cable) -> Option<&Signal> {
        self.relation_cable_signal(RelationKey::Rear(pair), cable)
    }

    #[cfg(test)]
    pub(crate) fn relation_badge_width(&self, key: RelationKey, face: View) -> i32 {
        self.badge_width(key, self.camera_for(face).zoom * SCENE_TITLE_PIXEL)
    }

    #[cfg(test)]
    pub(crate) fn rear_badge_width(&self, pair: DevicePair) -> i32 {
        self.relation_badge_width(RelationKey::Rear(pair), View::Rear)
    }

    fn relation_line(&self, key: RelationKey, face: View, camera: &Camera) -> Option<(P, P)> {
        let layout = self.layout_for(face);
        let pair = key.units();
        if matches!(key, RelationKey::Cross { .. }) || pair.0 == pair.1 {
            let id = self.relation_ids(key)?.first()?;
            let cable = &self.doc.cables[id];
            let local = if cable.a.is_front() == (face == View::Front) {
                &cable.a
            } else {
                &cable.b
            };
            if self.hidden_in(local.unit, face) {
                return None;
            }
            let (start, direction) = layout.terminal(local);
            return Some((
                camera.screen(start),
                camera.screen(start + direction * CROSS_STUB),
            ));
        }
        if self.hidden_in(pair.0, face) || self.hidden_in(pair.1, face) {
            return None;
        }
        let a = layout.blocks.get(&pair.0)?;
        let b = layout.blocks.get(&pair.1)?;
        let (ax, bx) = if a.pos.x + a.size.x <= b.pos.x {
            (a.size.x, 0.)
        } else if b.pos.x + b.size.x <= a.pos.x {
            (0., b.size.x)
        } else {
            (a.size.x / 2., b.size.x / 2.)
        };
        let start = camera.screen(a.pos + p(ax, a.size.y / 2.));
        let end = camera.screen(b.pos + p(bx, b.size.y / 2.));
        Some((start, end))
    }

    pub(super) fn relation_hit_in(&self, screen: P, face: View) -> Option<RelationKey> {
        self.relation_badge_candidates(screen, face)
            .first()
            .copied()
    }

    fn relation_badge_candidates(&self, screen: P, face: View) -> Vec<RelationKey> {
        let camera = self.camera_at(screen, face);
        if !camera.viewport.contains(screen) {
            return Vec::new();
        }
        let pixel = camera.zoom * SCENE_TITLE_PIXEL;
        let mut candidates: Vec<_> = self
            .relation_badges_for(face, camera)
            .into_iter()
            .filter(|badge| {
                (screen.x - badge.center.x).abs()
                    <= f64::from(self.badge_width(badge.key, pixel)) / 2. + 4.
                    && (screen.y - badge.center.y).abs()
                        <= f64::from(Self::badge_height(pixel)) / 2. + 3.
            })
            .map(|badge| {
                (
                    badge.key,
                    (screen.x - badge.center.x).hypot(screen.y - badge.center.y),
                )
            })
            .collect();
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
        candidates.into_iter().map(|(pair, _)| pair).collect()
    }

    pub(super) fn click_relation(&mut self, screen: P, fallback: RelationKey) {
        let face = self.view_at(screen).unwrap_or(self.view);
        let pairs = self.relation_badge_candidates(screen, face);
        if pairs.len() <= 1 {
            self.toggle_relation_key(fallback);
            return;
        }
        let viewport = self.camera_at(screen, face).viewport;
        let width = viewport.width.clamp(1, 268);
        let height =
            (24 + pairs.len() as i32 * RelationPicker::ROW as i32).min(viewport.height.max(1));
        self.relation_picker = Some(RelationPicker {
            pairs,
            selected: 0,
            area: crate::layout::Viewport {
                x: (screen.x as i32).clamp(viewport.x, viewport.right() - width),
                y: (screen.y as i32).clamp(viewport.y, viewport.bottom() - height),
                width,
                height,
            },
        });
    }

    pub(super) fn relation_picker_press(&mut self, button: u8, at: P) {
        let picker = self.relation_picker.as_mut().unwrap();
        if matches!(button, 4 | 5) {
            picker.selected = picker
                .selected
                .saturating_add_signed(if button == 4 { -3 } else { 3 })
                .min(picker.pairs.len() - 1);
            return;
        }
        let picker = self.relation_picker.take().unwrap();
        let row = at.y as i32 - picker.area.y - 24;
        if button == 1 && row >= 0 && picker.area.contains(at) {
            if let Some(&pair) = picker
                .pairs
                .get(picker.first() + row as usize / RelationPicker::ROW)
            {
                self.toggle_relation_key(pair);
            }
        }
    }

    pub(super) fn relation_picker_key(&mut self, chord: crate::commands::Chord) {
        let picker = self.relation_picker.as_mut().unwrap();
        match chord.key() {
            crate::commands::ESC => self.relation_picker = None,
            crate::commands::ENTER => {
                let pair = picker.pairs[picker.selected];
                self.relation_picker = None;
                self.toggle_relation_key(pair);
            }
            0xff52 | 0xff54 => {
                picker.selected = picker
                    .selected
                    .saturating_add_signed(if chord.key() == 0xff52 { -1 } else { 1 })
                    .min(picker.pairs.len() - 1);
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Definition, End, Role};

    #[test]
    fn a_relation_unfolds_per_device_and_folds_back() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        doc.connect(End::new(a, "rear-top-2"), End::new(b, "rear-bottom-2"))
            .unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.layout.blocks.get_mut(&a).unwrap().pos = p(0., 0.);
        app.layout.blocks.get_mut(&b).unwrap().pos = p(500., 180.);
        app.activate(View::Rear);
        app.overview();

        assert!(app.rear_badge_width((a, b)) >= 5);
        app.toggle_relation((a, b));
        assert!(app.unfolded.contains(&a) && app.unfolded.contains(&b));
        assert!(app.rear_badges().is_empty());
        assert_eq!(app.rear_geometry().paths.len(), 1);
        app.toggle_relation((a, b));
        assert!(!app.unfolded.contains(&a) && !app.unfolded.contains(&b));
        assert_eq!(app.rear_badges().len(), 1);
    }

    #[test]
    fn front_and_cross_relations_are_presentation_only_and_selectable() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        let front_id = doc
            .connect(End::new(a, "front-top-1"), End::new(b, "front-bottom-1"))
            .unwrap();
        let cross_id = doc
            .connect(End::new(a, "rear-top-2"), End::new(a, "front-bottom-2"))
            .unwrap();
        let before = doc.cables.clone();
        let mut app = App::with_document(1024, 600, doc);
        let front = RelationKey::Front((a.min(b), a.max(b)));
        let cross = RelationKey::Cross { rear: a, front: a };
        assert!(app.relation_ids(front).unwrap().contains(&front_id));
        assert!(app.relation_ids(cross).unwrap().contains(&cross_id));
        assert_eq!(app.front_paths().count(), 0);
        assert_eq!(app.cross_paths(View::Rear).count(), 0);
        app.toggle_relation_key(front);
        assert_eq!(app.front_paths().count(), 1);
        assert_eq!(app.cross_paths(View::Rear).count(), 1);
        app.toggle_relation_key(front);
        assert_eq!(app.front_paths().count(), 0);
        assert_eq!(app.cross_paths(View::Rear).count(), 0);
        assert_eq!(app.doc.cables, before);
    }

    #[test]
    fn rear_link_load_keeps_250_and_500_connections_selectable_by_pair() {
        let mut doc = Document::dense_console();
        let mut source = Definition::new("Source de test");
        source.add_series("OUT", 24, Role::Output, "TRS").unwrap();
        let mut destination = Definition::new("Destination de test");
        destination
            .add_series("IN", 24, Role::Input, "TRS")
            .unwrap();

        let add_pair = |doc: &mut Document| {
            let index = doc.count();
            let from = doc
                .install("SOURCE", format!("Source {index}"), source.clone())
                .unwrap();
            let to = doc
                .install("DEST", format!("Destination {index}"), destination.clone())
                .unwrap();
            (from, to)
        };
        let (mut from, mut to) = add_pair(&mut doc);
        let mut port = 1;
        for (start, end) in [(116, 250), (250, 500)] {
            for _ in start..end {
                if port > 24 {
                    (from, to) = add_pair(&mut doc);
                    port = 1;
                }
                let socket = format!("user-{port}");
                doc.connect(End::new(from, &socket), End::new(to, socket))
                    .unwrap();
                port += 1;
            }
            let grouped = groups(&doc);
            assert_eq!(grouped.values().map(BTreeSet::len).sum::<usize>(), end);
            let ids = &grouped[&(from.min(to), from.max(to))];
            assert_eq!(ids.len(), port - 1);
            assert!(ids
                .iter()
                .all(|id| doc.cables[id].a.unit == from && doc.cables[id].b.unit == to));
        }
    }
}

#[cfg(test)]
#[test]
fn contextual_geometry_does_not_change_module_selection_or_the_document() {
    use crate::{app::Selection, document::Document};
    let mut a = App::with_document(1024, 600, Document::dense_console());
    let first = *a.rear_links.first_key_value().unwrap().0;
    let second = *a.rear_links.last_key_value().unwrap().0;
    a.set_units(BTreeSet::from([first.0, second.1]));
    let selection = a.sel.clone();
    let counts = a.doc.cables.clone();
    assert!(a.rear_geometry().paths.is_empty());
    a.toggle_relation(first);
    a.toggle_relation(second);
    let geometry = a.rear_geometry();
    assert!(!geometry.paths.is_empty());
    for trace in &geometry.paths {
        let cable = &a.doc.cables[&trace.id];
        assert!(
            a.unfolded.contains(&cable.a.unit)
                || cable
                    .ends()
                    .skip(1)
                    .any(|end| a.unfolded.contains(&end.unit))
        );
        assert!(trace
            .points
            .windows(2)
            .any(|p| p[0].x != p[1].x && p[0].y != p[1].y));
    }
    assert!(matches!(a.sel, Selection::Units(_)));
    assert!(selection == a.sel);
    a.toggle_relation(first);
    assert_eq!(a.unfolded, BTreeSet::from([second.0, second.1]));
    assert!(!a.rear_geometry().paths.is_empty());
    assert_eq!(a.doc.cables, counts);
}
