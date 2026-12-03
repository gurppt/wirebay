use super::{rear::segment_distance, App, Selection, View};
use crate::{document::End, instance::UnitId, layout::P, selection::Rect};
use std::collections::BTreeSet;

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

    pub(super) fn cable_hit(&self, screen: P) -> Option<u32> {
        let distance = |line: &[P]| {
            line.windows(2)
                .map(|p| segment_distance(screen, p[0], p[1]))
                .min_by(f64::total_cmp)
                .unwrap_or(f64::INFINITY)
        };
        if self.view == View::Rear {
            return self
                .rear_traces()
                .into_iter()
                .map(|path| (path.id, distance(&path.points)))
                .filter(|(_, d)| *d <= 5.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id);
        }
        let camera = self.front_camera;
        self.doc
            .cables
            .iter()
            .filter(|(_, c)| c.is_front())
            .map(|(&id, c)| {
                (
                    id,
                    distance(&[
                        camera.screen(self.front_layout.anchor(&c.a)),
                        camera.screen(self.front_layout.anchor(&c.b)),
                    ]),
                )
            })
            .filter(|(_, d)| *d <= 5.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    pub(crate) fn finish_canvas_box(&mut self, screen: Rect, toggle: bool) {
        let camera = *self.active_camera();
        let world = Rect {
            a: camera.world(screen.a),
            b: camera.world(screen.b),
        };
        let layout = self.active_layout();
        if self.view == View::Rear {
            let hits: BTreeSet<_> = layout
                .blocks
                .iter()
                .filter(|(_, block)| {
                    world.contains(block.pos) && world.contains(block.pos + block.size)
                })
                .map(|(&id, _)| id)
                .collect();
            if !hits.is_empty() {
                let previous = match &self.sel {
                    Selection::Unit(unit) => BTreeSet::from([*unit]),
                    Selection::Units(units) => units.clone(),
                    _ => BTreeSet::new(),
                };
                self.set_units(if toggle {
                    previous.symmetric_difference(&hits).copied().collect()
                } else {
                    hits
                });
                return;
            }
        }
        let mut pins: BTreeSet<_> = layout
            .blocks
            .values()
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
            if let Selection::Ports(ends) = &self.sel {
                if toggle {
                    for end in ends {
                        if !pins.remove(end) {
                            pins.insert(end.clone());
                        }
                    }
                }
            }
            self.set_ports(pins.into_iter().collect());
            return;
        }
        let crosses = |path: &[P]| {
            path.windows(2)
                .any(|line| screen.intersects_segment(line[0], line[1]))
        };
        let cables = if self.view == View::Rear {
            let mut ids: BTreeSet<_> = self
                .rear_traces()
                .into_iter()
                .filter(|path| crosses(&path.points))
                .map(|path| path.id)
                .collect();
            if self.show_rear_links {
                for (pair, at) in self.rear_badges() {
                    if screen.contains(at) {
                        ids.extend(&self.rear_links[&pair]);
                    }
                }
            }
            ids
        } else {
            self.doc
                .cables
                .iter()
                .filter(|(_, c)| {
                    c.is_front()
                        && crosses(&[
                            camera.screen(layout.anchor(&c.a)),
                            camera.screen(layout.anchor(&c.b)),
                        ])
                })
                .map(|(&id, _)| id)
                .collect()
        };
        self.set_cables(cables, toggle);
    }
}
