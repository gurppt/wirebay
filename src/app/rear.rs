use super::{App, View};
use crate::{
    document::{Cable, Document},
    instance::UnitId,
    layout::{p, P},
};
use std::collections::{BTreeMap, BTreeSet};
use wirebay::simulation::{Contact, Signal};

pub type DevicePair = (UnitId, UnitId);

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
        if self.view != View::Rear || !self.show_rear_links {
            return None;
        }
        let mut badges = self.rear_links.iter().filter(|(key, ids)| {
            let (_, _, center) = self.rear_line(**key);
            (screen.x - center.x).abs() <= badge_width(ids.len()) as f64 / 2.
                && (screen.y - center.y).abs() <= 7.
        });
        let (&first, _) = badges.next()?;
        badges.next().is_none().then_some(first)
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
