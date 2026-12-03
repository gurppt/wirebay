use super::{App, View};
use crate::{document::End, selection::Rect};
use crate::{
    document::{Cable, Document},
    instance::UnitId,
    layout::{p, P},
};
use std::collections::{BTreeMap, BTreeSet};
use wirebay::simulation::{Contact, Signal};

pub type DevicePair = (UnitId, UnitId);

pub struct RelationPicker {
    pub pairs: Vec<DevicePair>,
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

pub struct RearTrace {
    pub id: u32,
    pub points: [P; 6],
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
        let neighbors = std::iter::once(cable.b.unit)
            .chain(cable.insert_y.as_ref().map(|insert| insert.return_end.unit));
        for b in neighbors.filter(|&b| b != a) {
            groups.entry((a.min(b), a.max(b))).or_default().insert(id);
        }
    }
    groups
}

impl App {
    pub(crate) fn toggle_relation(&mut self, pair: DevicePair) {
        let opened = self.open_relations.insert(pair);
        if !opened {
            self.open_relations.remove(&pair);
        }
        self.status = format!(
            "{} / {} / {} câbles / {}",
            self.doc.alias(pair.0),
            self.doc.alias(pair.1),
            self.rear_links[&pair].len(),
            if opened { "Déployés" } else { "Repliés" }
        );
    }

    pub(crate) fn rear_badges(&self) -> Vec<(DevicePair, P)> {
        let area = self.camera.viewport;
        let mut result = Vec::new();
        for (&pair, ids) in &self.rear_links {
            let (_, _, center) = self.rear_line(pair);
            if !area.contains(center) {
                continue;
            }
            let room = |candidate: P| {
                area.contains(candidate)
                    && result.iter().all(|(other, pos): &(DevicePair, P)| {
                        let gap =
                            badge_width(ids.len()).max(badge_width(self.rear_links[other].len()));
                        (pos.x - candidate.x).abs() >= f64::from(gap + 9)
                            || (pos.y - candidate.y).abs() >= 19.
                    })
            };
            let point = std::iter::once(center)
                .chain((1..=8).flat_map(|i| {
                    let dy = f64::from(i * 19);
                    [
                        center + p(0., dy),
                        center - p(0., dy),
                        center + p(34., dy),
                        center + p(-34., -dy),
                    ]
                }))
                .find(|&at| room(at))
                .or_else(|| {
                    ((area.y + 10)..(area.bottom() - 8))
                        .step_by(19)
                        .flat_map(|y| {
                            ((area.x + 17)..(area.right() - 16))
                                .step_by(35)
                                .map(move |x| p(f64::from(x), f64::from(y)))
                        })
                        .find(|&at| room(at))
                })
                .unwrap_or(center);
            result.push((pair, point));
        }
        result
    }

    pub(crate) fn rear_traces(&self) -> Vec<RearTrace> {
        let area = self.camera.viewport;
        let visible = Rect {
            a: p(area.x.into(), area.y.into()),
            b: p(area.right().into(), area.bottom().into()),
        };
        let pin_exit = |end: &End, step: f64| {
            let block = &self.layout.blocks[&end.unit];
            let pin = block
                .pins
                .iter()
                .find(|pin| pin.end == *end)
                .expect("physical pin");
            let point = self.camera.screen(block.pos + pin.offset);
            let step = if pin.far_side { step } else { -step };
            let exit = point
                + if block.horizontal {
                    p(0., step)
                } else {
                    p(step, 0.)
                };
            (point, exit)
        };
        let mut paths = Vec::new();
        for pair in &self.open_relations {
            let Some(ids) = self.rear_links.get(pair) else {
                continue;
            };
            for (lane, &id) in ids.iter().enumerate() {
                let cable = &self.doc.cables[&id];
                if self.shown_multipair.is_some_and(|assembly| {
                    self.doc
                        .multipair_for(id)
                        .is_some_and(|(owner, _)| owner == assembly)
                }) {
                    // The selected assembly has its own fan-out.
                    continue;
                }
                for end in
                    std::iter::once(&cable.b).chain(cable.insert_y.iter().map(|y| &y.return_end))
                {
                    if (cable.a.unit.min(end.unit), cable.a.unit.max(end.unit)) != *pair {
                        continue;
                    }
                    let clearance = 9. + lane as f64 * 5.;
                    let (a, out) = pin_exit(&cable.a, clearance);
                    let (b, into) = pin_exit(end, clearance);
                    let mean = |a, b| (a + b) * 0.5;
                    let offset = (lane as f64 - (ids.len() - 1) as f64 / 2.) * 5.;
                    let (turn, next) = if (a.x - b.x).abs() >= (a.y - b.y).abs() {
                        let axis = mean(out.x, into.x) + offset;
                        (p(axis, out.y), p(axis, into.y))
                    } else {
                        let axis = mean(out.y, into.y) + offset;
                        (p(out.x, axis), p(into.x, axis))
                    };
                    let points = [a, out, turn, next, into, b];
                    if points
                        .windows(2)
                        .any(|line| visible.intersects_segment(line[0], line[1]))
                    {
                        paths.push(RearTrace { id, points });
                    }
                }
            }
        }
        paths
    }
    pub(crate) fn rear_cable_signal(&self, pair: DevicePair, cable: &Cable) -> Option<&Signal> {
        let simulation = self.signal.as_ref()?;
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
        } else {
            simulation.contact(&cable.b, Contact::Jack)?;
            simulation
                .contact(&cable.a, Contact::Jack)
                .filter(|s| s.conflict || !s.confirmed.is_empty() || !s.possible.is_empty())
        }
    }

    pub fn rear_line(&self, pair: DevicePair) -> (P, P, P) {
        let a = &self.layout.blocks[&pair.0];
        let b = &self.layout.blocks[&pair.1];
        let (ax, bx) = if a.pos.x + a.size.x <= b.pos.x {
            (a.size.x, 0.)
        } else if b.pos.x + b.size.x <= a.pos.x {
            (0., b.size.x)
        } else {
            (a.size.x / 2., b.size.x / 2.)
        };
        let start = self.camera.screen(a.pos + p(ax, a.size.y / 2.));
        let end = self.camera.screen(b.pos + p(bx, b.size.y / 2.));
        (
            start,
            end,
            p((start.x + end.x) / 2., (start.y + end.y) / 2.),
        )
    }

    pub(super) fn rear_hit(&self, screen: P) -> Option<DevicePair> {
        self.rear_badge_candidates(screen).first().copied()
    }

    fn rear_badge_candidates(&self, screen: P) -> Vec<DevicePair> {
        if self.view != View::Rear || !self.show_rear_links {
            return Vec::new();
        }
        let mut candidates: Vec<_> = self
            .rear_badges()
            .into_iter()
            .filter(|(key, center)| {
                (screen.x - center.x).abs()
                    <= f64::from(badge_width(self.rear_links[key].len())) / 2. + 4.
                    && (screen.y - center.y).abs() <= 9.
            })
            .map(|(key, center)| (key, (screen.x - center.x).hypot(screen.y - center.y)))
            .collect();
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));
        candidates.into_iter().map(|(pair, _)| pair).collect()
    }

    pub(super) fn click_relation(&mut self, screen: P, fallback: DevicePair) {
        let pairs = self.rear_badge_candidates(screen);
        if pairs.len() <= 1 {
            self.toggle_relation(fallback);
            return;
        }
        let viewport = self.camera.viewport;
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
                self.toggle_relation(pair);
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
                self.toggle_relation(pair);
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

pub fn badge_width(count: usize) -> i32 {
    (count.max(1).ilog10() as i32 + 2) * 5 + 6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Definition, End, Role};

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
    assert!(a.rear_traces().is_empty());
    a.toggle_relation(first);
    a.toggle_relation(second);
    for trace in a.rear_traces() {
        assert!(
            a.rear_links[&first].contains(&trace.id) || a.rear_links[&second].contains(&trace.id)
        );
        assert!(trace
            .points
            .windows(2)
            .all(|p| p[0].x == p[1].x || p[0].y == p[1].y));
    }
    assert!(matches!(a.sel, Selection::Units(_)));
    assert!(selection == a.sel);
    a.toggle_relation(first);
    assert!(a
        .rear_traces()
        .into_iter()
        .all(|trace| a.rear_links[&second].contains(&trace.id)));
    assert_eq!(a.doc.cables, counts);
}
