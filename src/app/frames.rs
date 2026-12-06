//! Flat graphical containers in the rear view. Membership never changes the wiring.
use super::{App, Drag, Selection, View};
use crate::{
    commands::Command,
    instance::UnitId,
    layout::{p, Viewport, P},
};
use std::collections::BTreeSet;
use wirebay::document::project::StudioFrame;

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
    pub(crate) fn move_locked(&self, unit: UnitId) -> bool {
        self.frame_for(unit)
            .is_some_and(|id| self.frames[&id].locked)
    }
    pub(crate) fn frame_bounds(&self, frame: &StudioFrame) -> Option<Viewport> {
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
        if self.view != View::Rear {
            return None;
        }
        self.frames.iter().rev().find_map(|(&id, f)| {
            let bounds = self.frame_bounds(f)?;
            Viewport {
                height: 16,
                ..bounds
            }
            .contains(s)
            .then_some(id)
        })
    }
    pub(crate) fn select_frame_membership(&mut self, id: u32) {
        self.reset_edit();
        self.frame_target = Some(id);
        self.sel = Selection::Frame(id);
        self.status = format!("{} / Suppr : dissocier le conteneur", self.frames[&id].name);
    }

    pub(crate) fn select_frame(&mut self, id: u32, start: P) {
        let frame = &self.frames[&id];
        let origins = frame
            .members
            .iter()
            .map(|&u| (u, self.layout.blocks[&u].pos))
            .collect();
        let movable = !frame.locked;
        self.select_frame_membership(id);
        if movable {
            self.begin_block_move(Drag::Blocks { start, origins });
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
            self.edit_frame(
                id,
                Some(StudioFrame {
                    name: format!("Rack {id}"),
                    members,
                    color: (id as usize - 1) % 10,
                    locked: false,
                    folded: false,
                }),
            );
            self.frame_target = Some(id);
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
            self.edit_frame(id, (!f.members.is_empty()).then_some(f));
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
    let at = app.frame_bounds(&app.frames[&id]).unwrap();
    let header = p((at.x + 14) as f64, (at.y + 6) as f64);
    let before = app.layout.blocks[&a].pos;
    let front = app.front_layout.blocks[&a].pos;
    app.select_frame(id, app.camera.world(header));
    app.motion(header + p(18., 24.));
    app.release();
    assert_ne!(before, app.layout.blocks[&a].pos);
    assert_eq!(front, app.front_layout.blocks[&a].pos);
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
    assert!(app.frames.is_empty());
    assert_eq!(app.doc.count(), 0);
    assert!(app.doc.cables.is_empty());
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
        if self.view != View::Rear || self.frames.is_empty() {
            return self
                .visible_units()
                .filter(|&u| matches(u))
                .map(ParcRow::Unit)
                .collect();
        }
        let mut rows = Vec::new();
        for (&id, frame) in &self.frames {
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
            .filter(|&u| self.frame_for(u).is_none() && matches(u))
            .peekable();
        if free.peek().is_some() {
            rows.push(ParcRow::Unassigned);
            rows.extend(free.map(ParcRow::Unit));
        }
        rows
    }
}
