//! Physical shelves and the legacy flat frames used by older projects.
use super::{App, Drag, Selection, View};
use crate::{
    commands::Command,
    instance::UnitId,
    layout::{p, Block, Viewport, P},
};
use std::collections::BTreeSet;
use wirebay::document::project::{RackPlacement, StudioFrame};

const RACK_WIDTH: f64 = 720.;
const RACK_PAD: f64 = 12.;
const RACK_HEADER: f64 = 36.;
const RACK_GAP: f64 = 12.;

impl App {
    pub(crate) fn selected_units(&self) -> BTreeSet<UnitId> {
        match &self.sel {
            Selection::Unit(id) => BTreeSet::from([*id]),
            Selection::Units(ids) => ids.clone(),
            Selection::Frame(id) => self
                .frames
                .get(id)
                .map(|f| f.members.clone())
                .unwrap_or_default(),
            _ => BTreeSet::new(),
        }
    }
    pub(crate) fn frame_for(&self, unit: UnitId) -> Option<u32> {
        self.frames
            .iter()
            .find(|(_, f)| f.members.contains(&unit))
            .map(|(&id, _)| id)
    }
    pub(crate) fn folded_owner(&self, u: UnitId) -> Option<u32> {
        self.frame_for(u).filter(|id| self.frames[id].folded)
    }
    pub(crate) fn rack_for(&self, unit: UnitId) -> Option<u32> {
        self.frame_for(unit)
            .filter(|id| self.frames[id].rack.is_some())
    }

    pub(crate) fn hidden_in(&self, unit: UnitId, face: View) -> bool {
        self.folded_owner(unit)
            .is_some_and(|id| face == View::Rear || self.frames[&id].rack.is_some())
    }

    pub(crate) fn preview_rack_move(&mut self, id: u32, origin: [i32; 2]) {
        let frame = self.frames.get_mut(&id).unwrap();
        let rack = frame.rack.as_mut().unwrap();
        if rack.origin != origin {
            let (pos, _) = self.rack_bounds.get_mut(&id).unwrap();
            let next = p(f64::from(origin[0]), f64::from(origin[1]));
            let delta = next - *pos;
            *pos = next;
            rack.origin = origin;
            for unit in &frame.members {
                for layout in [&mut self.layout, &mut self.front_layout] {
                    let block = layout.blocks.get_mut(unit).unwrap();
                    block.pos = block.pos + delta;
                }
            }
        }
    }

    fn rack_slots(&self, unit: UnitId) -> u8 {
        let instance = self.doc.instance(unit).unwrap();
        match instance.library_key.as_str() {
            "PRE73" => 6,
            "MICROVERB" | "generic-sink-monitor" => 4,
            key if key.starts_with("pedal-") => 3,
            key if key.starts_with("di-")
                || key.starts_with("source-")
                || self.doc.instrument(unit).is_some() =>
            {
                4
            }
            _ => 12,
        }
    }

    fn shelves(&self, rack: &RackPlacement) -> (Vec<(UnitId, P, P)>, P) {
        let origin = p(f64::from(rack.origin[0]), f64::from(rack.origin[1]));
        let width = rack.order.iter().fold(RACK_WIDTH, |width, &unit| {
            // A large custom patchbay keeps at least the standard jack spacing.
            width.max(self.doc.patch_pairs(unit) as f64 * 24. + 16.)
        });
        let slot_width = (width + RACK_GAP) / 12.;
        let (mut slot, mut y, mut tallest) = (0, RACK_HEADER, 0_f64);
        let mut blocks = Vec::with_capacity(rack.order.len());
        for &unit in &rack.order {
            let span = self.rack_slots(unit);
            let height = if self.doc.is_bay(unit) { 168. } else { 80. };
            if slot + span > 12 {
                y += tallest + RACK_GAP;
                slot = 0;
                tallest = 0.;
            }
            blocks.push((
                unit,
                origin + p(RACK_PAD + f64::from(slot) * slot_width, y),
                p(f64::from(span) * slot_width - RACK_GAP, height),
            ));
            slot += span;
            tallest = tallest.max(height);
        }
        (
            blocks,
            p(width + 2. * RACK_PAD, (y + tallest + RACK_PAD).max(100.)),
        )
    }

    pub(crate) fn sync_racks(&mut self) {
        self.rack_bounds.clear();
        for (&id, frame) in &self.frames {
            let Some(rack) = &frame.rack else { continue };
            let (members, size) = self.shelves(rack);
            let origin = p(f64::from(rack.origin[0]), f64::from(rack.origin[1]));
            self.rack_bounds.insert(id, (origin, size));
            for (unit, pos, size) in members {
                self.layout
                    .blocks
                    .insert(unit, Block::rack(&self.doc, unit, pos, size, false));
                self.front_layout
                    .blocks
                    .insert(unit, Block::rack(&self.doc, unit, pos, size, true));
            }
        }
    }

    pub(crate) fn release_rack_block(&mut self, unit: UnitId) {
        let Some(block) = self.layout.blocks.remove(&unit) else {
            return;
        };
        let pos = block.pos;
        if !self.doc.front_source(unit) {
            self.layout
                .blocks
                .insert(unit, Block::new(&self.doc, unit, pos, true, false));
        }
        if self.doc.has_front_block(unit) {
            self.front_layout
                .blocks
                .insert(unit, Block::new(&self.doc, unit, pos, true, true));
        } else {
            self.front_layout.blocks.remove(&unit);
        }
    }

    fn rack_drop(&self, point: P) -> Option<u32> {
        self.rack_bounds
            .iter()
            .rev()
            .find_map(|(&id, &(origin, size))| {
                let local = point - origin;
                (local.x >= 0. && local.y >= 0. && local.x < size.x && local.y < size.y)
                    .then_some(id)
            })
    }

    pub(crate) fn drop_rack_module(&mut self, unit: UnitId, origin: P, at: P) -> bool {
        let source = self.rack_for(unit);
        let dest = self.rack_drop(at);
        let allowed = !self.move_locked(unit)
            && dest.is_none_or(|id| !self.frames[&id].locked && !self.frames[&id].folded)
            && (source.is_some() || self.frame_for(unit).is_none());
        if source.is_none() && (!allowed || dest.is_none()) {
            return false;
        }
        // The drag preview never enters history; record from the pre-drag geometry.
        self.active_layout_mut().blocks.get_mut(&unit).unwrap().pos = origin;
        if !allowed {
            return true;
        }
        let mut changes = std::collections::BTreeMap::new();
        if let Some(id) = source {
            let mut frame = self.frames[&id].clone();
            frame.members.remove(&unit);
            frame
                .rack
                .as_mut()
                .unwrap()
                .order
                .retain(|&member| member != unit);
            changes.insert(id, Some(frame));
        }
        if let Some(id) = dest {
            let mut frame = changes
                .remove(&id)
                .flatten()
                .unwrap_or_else(|| self.frames[&id].clone());
            let rack = frame.rack.as_mut().unwrap();
            let (blocks, _) = self.shelves(rack);
            let index = blocks
                .iter()
                .position(|&(_, pos, size)| {
                    let shelf_bottom = blocks
                        .iter()
                        .filter(|&&(_, other, _)| other.y == pos.y)
                        .map(|&(_, other, size)| other.y + size.y)
                        .fold(pos.y, f64::max);
                    at.y < pos.y || at.y <= shelf_bottom && at.x < pos.x + size.x / 2.
                })
                .unwrap_or(blocks.len());
            frame.members.insert(unit);
            rack.order.insert(index, unit);
            changes.insert(id, Some(frame));
        }
        self.edit_frames(changes.into_iter().collect());
        if dest.is_none() {
            for block in [
                self.layout.blocks.get_mut(&unit),
                self.front_layout.blocks.get_mut(&unit),
            ]
            .into_iter()
            .flatten()
            {
                block.pos = (at - block.size * 0.5).snap();
            }
        }
        self.status = if dest.is_some() {
            "Module rangé / Ctrl+Z : annuler"
        } else {
            "Module sorti du rack / Ctrl+Z : annuler"
        }
        .into();
        true
    }

    pub(crate) fn move_locked(&self, unit: UnitId) -> bool {
        self.frame_for(unit)
            .is_some_and(|id| self.frames[&id].locked)
    }
    pub(crate) fn frame_bounds(&self, id: u32, face: View) -> Option<Viewport> {
        let frame = &self.frames[&id];
        if let Some(&(origin, size)) = self.rack_bounds.get(&id) {
            let camera = self.camera_for(face);
            let a = camera.screen(origin);
            let b = camera.screen(origin + size);
            return Some(Viewport {
                x: a.x.round() as i32,
                y: a.y.round() as i32,
                width: (b.x - a.x).round() as i32,
                height: if frame.folded {
                    26
                } else {
                    (b.y - a.y).round() as i32
                },
            });
        }
        if face != View::Rear {
            return None;
        }
        let mut blocks = frame
            .members
            .iter()
            .filter_map(|unit| self.layout.blocks.get(unit));
        let first = blocks.next()?;
        let (mut a, mut b) = (first.pos, first.pos + first.size);
        for block in blocks {
            let end = block.pos + block.size;
            a = p(a.x.min(block.pos.x), a.y.min(block.pos.y));
            b = p(b.x.max(end.x), b.y.max(end.y));
        }
        let a = self.camera.screen(a - p(10., 10.));
        let b = self.camera.screen(b + p(10., 10.));
        Some(Viewport {
            x: a.x.round() as i32,
            y: a.y.round() as i32 - 17,
            width: if frame.folded {
                (frame.name.chars().count() as i32 * 6 + 74).clamp(110, 220)
            } else {
                (b.x - a.x).round() as i32
            },
            height: if frame.folded {
                26
            } else {
                (b.y - a.y).round() as i32 + 17
            },
        })
    }
    pub(crate) fn frame_at(&self, s: P) -> Option<u32> {
        self.frames.keys().rev().find_map(|&id| {
            let bounds = self.frame_bounds(id, self.view)?;
            Viewport {
                height: self.frame_header_height(id, self.view),
                ..bounds
            }
            .contains(s)
            .then_some(id)
        })
    }

    pub(crate) fn frame_header_height(&self, id: u32, face: View) -> i32 {
        let frame = &self.frames[&id];
        if frame.rack.is_none() || frame.folded {
            16
        } else {
            ((RACK_HEADER * self.camera_for(face).zoom).floor() as i32 - 4).clamp(0, 16)
        }
    }
    pub(crate) fn select_frame_membership(&mut self, id: u32) {
        self.reset_edit();
        self.frame_target = Some(id);
        self.sel = Selection::Frame(id);
        self.status = format!("{} / Suppr : dissocier le conteneur", self.frames[&id].name);
    }

    pub(crate) fn select_frame(&mut self, id: u32, start: P) {
        let frame = &self.frames[&id];
        if let Some(rack) = &frame.rack {
            let origin = rack.origin;
            let movable = !frame.locked;
            self.select_frame_membership(id);
            if movable {
                self.drag = Some(Drag::Rack { id, start, origin });
            }
            return;
        }
        let origins = frame
            .members
            .iter()
            .map(|&u| (u, self.layout.blocks[&u].pos))
            .collect();
        let movable = !frame.locked;
        self.select_frame_membership(id);
        if movable {
            self.drag = Some(Drag::Blocks { start, origins });
        }
    }
    pub(crate) fn change_frame(&mut self, cmd: Command) {
        use Command::*;
        let members = self.selected_units();
        if cmd == CreateFrame {
            let Some(id) = self
                .frames
                .keys()
                .last()
                .copied()
                .unwrap_or(0)
                .checked_add(1)
            else {
                return;
            };
            let origin = members
                .iter()
                .filter_map(|unit| self.active_layout().blocks.get(unit))
                .map(|block| block.pos)
                .reduce(|a, b| p(a.x.min(b.x), a.y.min(b.y)))
                .map_or_else(
                    || {
                        let camera = self.active_camera();
                        let start = camera.world(p(
                            f64::from(camera.viewport.x + 24),
                            f64::from(camera.viewport.y + 32),
                        ));
                        self.rack_bounds
                            .values()
                            .fold(start, |position, &(origin, size)| {
                                p(position.x, position.y.max(origin.y + size.y + RACK_GAP))
                            })
                    },
                    |pos| pos - p(RACK_PAD, RACK_HEADER),
                );
            let mut order: Vec<_> = members.iter().copied().collect();
            order.sort_by(|a, b| {
                let at = |id| {
                    self.active_layout()
                        .blocks
                        .get(id)
                        .map_or(origin, |block| block.pos)
                };
                let (a, b) = (at(a), at(b));
                a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
            });
            self.edit_frame(
                id,
                Some(StudioFrame {
                    name: format!("Rack {id}"),
                    members,
                    color: (id as usize - 1) % 10,
                    locked: false,
                    folded: false,
                    rack: Some(RackPlacement {
                        origin: [origin.x.round() as i32, origin.y.round() as i32],
                        order,
                    }),
                }),
            );
            self.select_frame_membership(id);
        } else if let Some(id) = self.frame_target {
            let Some(mut f) = self.frames.get(&id).cloned() else {
                return;
            };
            match cmd {
                RenameFrame => {
                    self.frame_name =
                        Some((id, crate::text_input::TextInput::new(f.name, 48, false)));
                    self.dock.tab = super::dock::DockTab::Item;
                    self.dock.open = true;
                    self.update_viewports();
                    return;
                }
                ColorFrame => f.color = (f.color + 1) % 10,
                FoldFrame => {
                    f.folded = !f.folded;
                }
                LockFrame => f.locked = !f.locked,
                AddFrameMembers => f.members.extend(members),
                RemoveFrameMembers => f.members.retain(|u| !members.contains(u)),
                DissolveFrame => f.members.clear(),
                _ => return,
            }
            if let Some(rack) = &mut f.rack {
                rack.order.retain(|unit| f.members.contains(unit));
                rack.order.extend(
                    f.members
                        .iter()
                        .filter(|unit| !self.frames[&id].members.contains(unit)),
                );
            }
            self.edit_frame(
                id,
                (cmd != DissolveFrame && (f.rack.is_some() || !f.members.is_empty())).then_some(f),
            );
        }
    }
    pub(crate) fn arrange(&mut self, cmd: Command) {
        use Command::*;
        let mut ids: Vec<_> = self.selected_units().into_iter().collect();
        if ids.len() < 2 || ids.iter().any(|&u| self.move_locked(u)) {
            return;
        }
        let origins = ids
            .iter()
            .map(|&id| (id, self.layout.blocks[&id].pos))
            .collect();
        let vertical = cmd == DistributeY;
        let axis = |v: P| if vertical { v.y } else { v.x };
        ids.sort_by(|a, b| {
            axis(self.layout.blocks[a].pos).total_cmp(&axis(self.layout.blocks[b].pos))
        });
        let lo = axis(self.layout.blocks[&ids[0]].pos);
        let hi = ids
            .iter()
            .map(|id| {
                let b = &self.layout.blocks[id];
                axis(b.pos + b.size)
            })
            .fold(lo, f64::max);
        let total: f64 = ids.iter().map(|id| axis(self.layout.blocks[id].size)).sum();
        let gap = (hi - lo - total) / (ids.len() - 1) as f64;
        let mut cursor = lo;
        for id in ids {
            let block = self.layout.blocks.get_mut(&id).unwrap();
            let size = axis(block.size);
            let at = match cmd {
                AlignLeft => lo,
                AlignRight => hi - size,
                AlignCenter => (lo + hi - size) / 2.,
                _ => cursor,
            };
            if vertical {
                block.pos.y = at.round();
            } else {
                block.pos.x = at.round();
            }
            cursor += size + gap;
        }
        self.record_positions(origins);
    }
}

#[test]
fn frame_membership_move_and_dissolve_leave_cables_and_front_intact() {
    use crate::document::Document;
    let mut doc = Document::empty();
    let a = doc.install_patchbay(4).unwrap();
    let b = doc.install_patchbay(3).unwrap();
    doc.connect(
        crate::document::End::new(a, "rear-top-1"),
        crate::document::End::new(b, "rear-bottom-1"),
    )
    .unwrap();
    let mut app = App::with_document(1024, 600, doc);
    let wiring = app.doc.cables.clone();
    app.set_units(BTreeSet::from([a, b]));
    app.execute(Command::CreateFrame);
    let id = app.frame_target.unwrap();
    app.execute(Command::FoldFrame);
    let pin = crate::document::End::new(a, "rear-top-1");
    assert_eq!(app.folded_owner(a), Some(id));
    assert!(app
        .pick_pin(app.camera.screen(app.layout.anchor(&pin)), None)
        .unwrap()
        .is_none());
    assert!(app.rear_badges().is_empty());
    assert_eq!(app.doc.cables, wiring);
    app.undo(false);
    assert!(app.folded_owner(a).is_none());
    let at = app.frame_bounds(id, View::Rear).unwrap();
    let header = p((at.x + 14) as f64, (at.y + 6) as f64);
    let before = app.layout.blocks[&a].pos;
    let front = app.front_layout.blocks[&a].pos;
    app.select_frame(id, app.camera.world(header));
    app.motion(header + p(18., 24.));
    app.release();
    assert_ne!(before, app.layout.blocks[&a].pos);
    assert_ne!(front, app.front_layout.blocks[&a].pos);
    assert_eq!(app.layout.blocks[&a].pos, app.front_layout.blocks[&a].pos);
    app.undo(false);
    assert_eq!(before, app.layout.blocks[&a].pos);
    app.execute(Command::LockFrame);
    app.select_frame(id, app.camera.world(header));
    assert!(app.drag.is_none());
    app.select_unit(a);
    app.delete();
    assert!(!app.frames[&id].members.contains(&a));
    app.undo(false);
    assert_eq!(app.frames[&id].members, BTreeSet::from([a, b]));
    app.execute(Command::DissolveFrame);
    assert!(app.frames.is_empty());
    assert_eq!(app.doc.cables, wiring);
    app.undo(false);
    assert!(app.frames[&id].locked);
}

#[test]
fn delete_on_selected_container_keeps_members_and_cables() {
    use crate::document::{Document, End};
    let mut doc = Document::empty();
    let a = doc.install_patchbay(4).unwrap();
    let b = doc.install_patchbay(4).unwrap();
    let id = doc
        .connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
        .unwrap();
    let mut app = App::with_document(1024, 600, doc);
    app.execute(Command::Rear);
    app.set_units(BTreeSet::from([a, b]));
    app.execute(Command::CreateFrame);
    let frame = app.frame_target.unwrap();
    app.select_frame_membership(frame);
    app.execute(Command::Delete);
    assert!(app.frames.is_empty());
    assert_eq!(app.doc.units().collect::<Vec<_>>(), vec![a, b]);
    assert!(app.doc.cables.contains_key(&id));
    app.execute(Command::Undo);
    assert_eq!(app.frames[&frame].members, BTreeSet::from([a, b]));
    app.set_units(BTreeSet::from([a, b]));
    app.execute(Command::Delete);
    assert!(app.frames[&frame].members.is_empty());
    assert_eq!(app.doc.count(), 0);
    assert!(app.doc.cables.is_empty());
}

#[test]
fn shelves_share_both_faces_and_transfer_is_one_undo() {
    use crate::document::{Definition, Document, End, Role};
    use wirebay::document::project::Project;
    let mut doc = Document::empty();
    let mut install = |key| {
        let mut def = Definition::new(key);
        def.add_series("IN", 1, Role::Input, "TS").unwrap();
        def.add_series("OUT", 1, Role::Output, "TS").unwrap();
        doc.install(key, key.into(), def).unwrap()
    };
    let half = install("PRE73");
    let third = install("MICROVERB");
    let quarter = install("pedal-delay");
    let full = install("DL241");
    let from = End::new(half, &doc.device(half).unwrap().sockets[1].id);
    let to = End::new(third, &doc.device(third).unwrap().sockets[0].id);
    doc.connect(from, to).unwrap();
    let wiring = doc.cables.clone();
    let mut app = App::with_document(1024, 600, doc);
    app.set_units(BTreeSet::from([half, third, quarter, full]));
    app.execute(Command::CreateFrame);
    let first = app.frame_target.unwrap();
    let origin = app.layout.blocks[&half].pos;
    assert_eq!(app.layout.blocks[&third].pos.y, origin.y);
    assert_eq!(app.layout.blocks[&third].pos.x, origin.x + 366.);
    assert!(app.layout.blocks[&quarter].pos.y > origin.y);
    assert_eq!(app.layout.blocks[&quarter].size.x, 171.);
    assert_eq!(app.layout.blocks[&full].size.x, 720.);
    for &unit in &app.frames[&first].members {
        let rear = &app.layout.blocks[&unit];
        let front = &app.front_layout.blocks[&unit];
        assert_eq!((rear.pos, rear.size), (front.pos, front.size));
        assert!(front.pins.is_empty());
    }

    app.sel = Selection::None;
    app.execute(Command::CreateFrame);
    let second = app.frame_target.unwrap();
    assert!(app.frames[&second].members.is_empty());
    let (rack_pos, _) = app.rack_bounds[&second];
    app.activate(View::Front);
    assert!(app.drop_rack_module(half, origin, rack_pos + p(20., 45.)));
    assert_eq!(app.rack_for(half), Some(second));
    assert_eq!(app.doc.cables, wiring);
    app.undo(false);
    assert_eq!(app.rack_for(half), Some(first));
    assert_eq!(app.front_layout.blocks[&half].pos, origin);
    app.undo(true);
    assert_eq!(app.rack_for(half), Some(second));

    let file = std::env::temp_dir().join(format!(
        "wirebay-shelves-{}.wirebay.json",
        std::process::id()
    ));
    app.project().save(&file, false).unwrap();
    let project = Project::load(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let restored = App::from_project(1024, 600, file, project);
    assert_eq!(restored.frames, app.frames);
    assert_eq!(
        restored.front_layout.blocks[&half].pos,
        app.layout.blocks[&half].pos
    );
    assert_eq!(restored.doc.cables, wiring);
}

#[derive(Clone, Copy)]
pub(crate) enum ParcRow {
    Unit(UnitId),
    Frame(u32),
    Unassigned,
}

impl App {
    pub(crate) fn frame_field_area(&self) -> Option<crate::layout::Viewport> {
        (self.dock.open && self.dock.tab == super::dock::DockTab::Item).then(|| {
            let x = self.canvas_area().right() + 9;
            crate::layout::Viewport {
                x,
                y: crate::layout::HEADER + 11,
                width: self.width - super::dock::RAIL - x - 6,
                height: 14,
            }
        })
    }

    pub(crate) fn parc_search_area(&self) -> crate::layout::Viewport {
        crate::layout::Viewport {
            x: 10,
            y: crate::layout::HEADER + 13,
            width: self.left_width() - 22,
            height: 14,
        }
    }

    pub(super) fn commit_frame_name(&mut self) {
        let Some((id, input)) = self.frame_name.take() else {
            return;
        };
        let name = input.value.trim();
        if let Some(mut frame) = self
            .frames
            .get(&id)
            .cloned()
            .filter(|frame| !name.is_empty() && frame.name != name)
        {
            frame.name = name.into();
            self.edit_frame(id, Some(frame));
        }
    }

    pub(crate) fn parc_rows(&self) -> Vec<ParcRow> {
        let query = self.parc_filter.value.to_lowercase();
        let matches = |id| {
            query.is_empty()
                || self.doc.name(id).to_lowercase().contains(&query)
                || self.doc.alias(id).to_lowercase().contains(&query)
        };
        if self.frames.is_empty() {
            return self
                .visible_units()
                .filter(|&u| matches(u))
                .map(ParcRow::Unit)
                .collect();
        }
        let mut rows = Vec::new();
        for (&id, frame) in &self.frames {
            if self.view == View::Front && frame.rack.is_none() {
                continue;
            }
            let whole = query.is_empty() || frame.name.to_lowercase().contains(&query);
            if whole || frame.members.iter().any(|&u| matches(u)) {
                rows.push(ParcRow::Frame(id));
                for &unit in &frame.members {
                    if whole || matches(unit) {
                        rows.push(ParcRow::Unit(unit));
                    }
                }
            }
        }
        let mut free = self
            .visible_units()
            .filter(|&u| {
                self.frame_for(u)
                    .is_none_or(|id| self.view == View::Front && self.frames[&id].rack.is_none())
                    && matches(u)
            })
            .peekable();
        if free.peek().is_some() {
            rows.push(ParcRow::Unassigned);
            rows.extend(free.map(ParcRow::Unit));
        }
        rows
    }
}
