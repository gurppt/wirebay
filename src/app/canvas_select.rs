use super::{rear::segment_distance, App, Selection, View};
use crate::{document::End, instance::UnitId, layout::P, selection::Rect};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(crate) enum BoxSelection {
    Replace,
    Extend,
    Toggle,
}

impl BoxSelection {
    fn combine<T: Ord>(self, mut previous: BTreeSet<T>, hits: BTreeSet<T>) -> BTreeSet<T> {
        match self {
            Self::Replace => hits,
            Self::Extend => {
                previous.extend(hits);
                previous
            }
            Self::Toggle => {
                for hit in hits {
                    if !previous.remove(&hit) {
                        previous.insert(hit);
                    }
                }
                previous
            }
        }
    }
}

impl App {
    pub(super) fn set_units(&mut self, units: BTreeSet<UnitId>) {
        self.reset_edit();
        let count = units.len();
        self.sel = match count {
            0 => Selection::None,
            1 => Selection::Unit(*units.first().unwrap()),
            _ => Selection::Units(units),
        };
        self.status = format!("{count} module(s) / Maj+clic : ajuster / Glisser : déplacer");
    }

    fn set_ports(&mut self, mut ends: Vec<End>) {
        // Both explicit picks and rectangles order by instance then by the physical definition.
        ends.sort_by_key(|end| {
            let order = self.doc.device(end.unit).and_then(|device| {
                device
                    .sockets
                    .iter()
                    .position(|socket| socket.id == end.socket)
            });
            (end.unit, order)
        });
        self.reset_edit();
        self.status = format!(
            "{} prises / Glisser vers une baie ou J pour saisir une adresse",
            ends.len()
        );
        self.sel = if ends.is_empty() {
            Selection::None
        } else {
            Selection::Ports(ends)
        };
    }

    pub(super) fn toggle_port(&mut self, end: End) {
        let mut ends = match &self.sel {
            Selection::Ports(ends) => ends.clone(),
            _ => Vec::new(),
        };
        if let Some(i) = ends.iter().position(|point| *point == end) {
            ends.remove(i);
        } else {
            ends.push(end);
        }
        self.set_ports(ends);
    }

    pub(crate) fn set_cables(&mut self, ids: BTreeSet<u32>, toggle: bool) {
        let ids = if toggle {
            self.selected_ids()
                .symmetric_difference(&ids)
                .copied()
                .collect()
        } else {
            ids
        };
        self.reset_edit();
        self.status = format!("{} câble(s) / F3 : propriétés / Suppr : retirer", ids.len());
        self.sel = match ids.len() {
            0 => Selection::None,
            1 => Selection::Cable(*ids.first().unwrap()),
            _ => Selection::Group(ids),
        };
    }

    pub(super) fn cable_hit_in(&self, screen: P, face: View) -> Option<u32> {
        let distance = |line: &[P]| {
            line.windows(2)
                .map(|p| segment_distance(screen, p[0], p[1]))
                .min_by(f64::total_cmp)
                .unwrap_or(f64::INFINITY)
        };
        let best = |choices: &mut dyn Iterator<Item = (u32, f64)>| {
            choices
                .filter(|(_, d)| *d <= 5.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let detailed = if face == View::Rear {
            best(
                &mut self
                    .rear_geometry_at(screen)
                    .paths
                    .iter()
                    .map(|path| (path.id, path.distance(screen))),
            )
        } else {
            best(
                &mut self
                    .front_paths()
                    .map(|path| (path.id, distance(&path.points))),
            )
        };
        self.cross_paths(face)
            .map(|path| (path.id, distance(&path.points)))
            .filter(|(_, d)| *d <= 5.)
            .chain(detailed)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    pub(super) fn cycle_rear_cable_at(&self, at: P, closest: u32) -> u32 {
        let Selection::Cable(selected) = self.sel else {
            return closest;
        };
        let geometry = self.rear_geometry_at(at);
        let distance = |path: &super::rear_geometry::RearTrace| path.distance(at);
        let limit = geometry
            .paths
            .iter()
            .filter(|path| path.id == closest)
            .map(distance)
            .reduce(f64::min)
            .unwrap_or(0.)
            + 1.;
        let hits = || {
            geometry
                .paths
                .iter()
                .filter(|path| distance(path) <= limit.min(5.))
        };
        if !hits().any(|path| path.id == selected) {
            return closest;
        }
        hits()
            .find(|path| path.id > selected)
            .or_else(|| hits().next())
            .map_or(closest, |path| path.id)
    }

    pub(crate) fn finish_canvas_box(&mut self, screen: Rect, mode: BoxSelection) {
        let camera = *self.active_camera();
        let world = Rect {
            a: camera.world(screen.a),
            b: camera.world(screen.b),
        };
        let layout = self.active_layout();
        let hits: BTreeSet<_> = layout
            .blocks
            .iter()
            .filter(|(unit, block)| {
                !self.hidden_in(**unit, self.view)
                    && world.contains(block.pos)
                    && world.contains(block.pos + block.size)
            })
            .map(|(&id, _)| id)
            .collect();
        if !hits.is_empty() {
            let previous = match &self.sel {
                Selection::Unit(unit) => BTreeSet::from([*unit]),
                Selection::Units(units) => units.clone(),
                _ => BTreeSet::new(),
            };
            self.set_units(mode.combine(previous, hits));
            return;
        }
        let pins: BTreeSet<_> = layout
            .blocks
            .iter()
            .filter(|(u, _)| !self.hidden_in(**u, self.view))
            .map(|(_, block)| block)
            .filter(|block| block.ports_visible(&camera))
            .flat_map(|block| {
                block
                    .pins
                    .iter()
                    .filter(|pin| world.contains(block.pos + pin.offset))
            })
            .map(|pin| pin.end.clone())
            .collect();
        if !pins.is_empty() {
            let previous = match &self.sel {
                Selection::Ports(ends) => ends.iter().cloned().collect(),
                _ => BTreeSet::new(),
            };
            self.set_ports(mode.combine(previous, pins).into_iter().collect());
            return;
        }
        let crosses = |path: &[P]| {
            path.windows(2)
                .any(|line| screen.intersects_segment(line[0], line[1]))
        };
        let mut cables: BTreeSet<_> = if self.view == View::Rear {
            self.rear_geometry_for_active_pane()
                .paths
                .iter()
                .filter(|path| crosses(&path.points))
                .map(|path| path.id)
                .collect()
        } else {
            self.front_paths()
                .filter(|path| crosses(&path.points))
                .map(|path| path.id)
                .collect()
        };
        cables.extend(
            self.cross_paths(self.view)
                .filter(|path| crosses(&path.points))
                .map(|path| path.id),
        );
        if !cables.is_empty() || matches!(mode, BoxSelection::Replace) {
            self.set_cables(mode.combine(self.selected_ids(), cables), false);
        }
    }
}
