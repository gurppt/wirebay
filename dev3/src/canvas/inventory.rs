use super::*;
use crate::{camera::Camera, catalog::Model, geometry::Module, placement::Layer};

impl Canvas {
    pub(super) fn rename_device(&mut self, device: Device) {
        self.hover = None;
        self.selected = Some(device);
        self.wiring.tools = Default::default();
        self.rename = Some(Rename {
            target: Name::Device(device),
            text: self.wiring.bay.tag(device),
            selected: true,
        });
    }

    pub(super) fn library_result(&mut self, result: library::Outcome) {
        match result {
            library::Outcome::Stay => {}
            library::Outcome::Close => self.library = None,
            library::Outcome::Add(model) => self.insert_device(model),
        }
    }

    fn insert_device(&mut self, model: Model) {
        let device = Device::Native(self.next_device, model);
        let side = self.panes[self.active].side;
        let layout = self.studio.layout(side);
        let size = Module::native(device, layout).rect;
        let physical = layout.reflect(self.free_space(side, size));
        let other = (!self.studio.linked()).then(|| {
            let side = side.opposite();
            self.studio
                .layout(side)
                .reflect(self.free_space(side, size))
        });
        self.next_device += 1;
        self.history.record(Edit::Inventory {
            device,
            positions: self.studio.placement.clone(),
            independent_front: self.studio.independent_front.clone(),
            patch: None,
            state: None,
            alias: None,
        });
        self.studio
            .placement_for_mut(side)
            .place(device, None, (physical.x, physical.y));
        if let Some(rect) = other {
            self.studio
                .placement_for_mut(side.opposite())
                .place(device, None, (rect.x, rect.y));
        }
        if device.is_bay() {
            self.wiring.bay.states.entry(device).or_default();
        }
        self.sync_inventory(device);
        self.show_device(device);
    }

    // Scan the gaps between whole racks and free modules. Try existing rows
    // first; the last bottom edge always gives a free row even in a full view.
    fn free_space(&self, side: Side, size: Rect) -> Rect {
        const GAP: i32 = 3;
        let active = &self.panes[self.active];
        let pane = if active.side == side {
            active
        } else {
            self.panes.iter().find(|p| p.side == side).unwrap_or(active)
        };
        let layout = self.studio.layout(side);
        let placement = self.studio.placement_for(side);
        let view = pane.view;
        let (cx, cy) = pane.camera.logical_pixel(view.center());
        let (left, top) = pane.camera.logical_pixel((view.x, view.y));
        let (right, bottom) = pane.camera.logical_pixel((view.right(), view.bottom()));
        let left = left.min(cx - size.w / 2);
        let right = right.max(left + size.w);
        let mut occupied: Vec<_> = placement
            .layers
            .iter()
            .map(|layer| match *layer {
                Layer::Rack(i) => layout.rack(placement, i).bounds,
                Layer::Free(d, _) => layout.rect(d),
            })
            .filter(|r| r.right() + GAP > left && r.x < right + GAP && r.bottom() + GAP > top)
            .collect();
        occupied.sort_unstable_by_key(|r| r.x);
        let mut rows = vec![(top, false), ((cy - size.h / 2).max(top), false)];
        for r in &occupied {
            if r.y >= top && r.y + size.h <= bottom {
                rows.push((r.y, r.h == size.h));
            }
            rows.push((r.bottom() + GAP, false));
        }
        rows.sort_unstable_by_key(|&(y, aligned)| {
            (
                (y + size.h - bottom).max(0),
                !aligned,
                (y + size.h / 2 - cy).abs(),
                y,
            )
        });
        rows.dedup_by_key(|row| row.0);
        for (y, _) in rows {
            let mut x = left;
            for r in &occupied {
                if r.bottom() + GAP <= y || r.y >= y + size.h + GAP || r.right() + GAP <= x {
                    continue;
                }
                if x + size.w + GAP <= r.x {
                    return size.translated(((cx - size.w / 2).clamp(x, r.x - GAP - size.w), y));
                }
                x = r.right() + GAP;
            }
            if x + size.w <= right {
                return size.translated(((cx - size.w / 2).clamp(x, right - size.w), y));
            }
        }
        unreachable!("space below the last module")
    }

    pub(super) fn show_device(&mut self, device: Device) {
        let pane = &mut self.panes[self.active];
        let layout = self.studio.layout(pane.side);
        let rect = layout.rect(device);
        let screen = pane.camera.project(rect);
        let view = pane.view;
        if screen.w > view.w || screen.h > view.h {
            pane.camera = Camera::fit(view, rect);
            pane.update_faces(layout, &self.wiring.bay, &self.names);
        } else {
            pane.camera.pan((
                0.clamp(view.x - screen.x, view.right() - screen.right()),
                0.clamp(view.y - screen.y, view.bottom() - screen.bottom()),
            ));
        }
    }

    pub(super) fn delete_device(&mut self, device: Device) {
        let mut after = self.wiring.patch.clone();
        after.disconnect(device);
        // Removing a Front plug can close a normal feeding another split.
        if let Err(reason) = after.check_splits(&self.wiring.bay, None, &[], false) {
            self.wiring.tools.error = Some(reason);
            return;
        }
        self.history.record(Edit::Inventory {
            device,
            positions: self.studio.placement.clone(),
            independent_front: self.studio.independent_front.clone(),
            patch: (after != self.wiring.patch)
                .then(|| std::mem::replace(&mut self.wiring.patch, after)),
            state: self.wiring.bay.states.remove(&device).map(Box::new),
            alias: self.wiring.bay.aliases.remove(&device),
        });
        self.studio.placement.remove(device);
        if let Some(front) = &mut self.studio.independent_front {
            front.remove(device);
        }
        self.sync_inventory(device);
    }

    pub(super) fn sync_inventory(&mut self, device: Device) {
        self.hover = None;
        self.wiring.tools = Default::default();
        self.selected = self.studio.placement.devices().find(|&d| d == device);
        if self.selected.is_some() {
            self.reveal_row(device);
        } else {
            for pane in &mut self.panes {
                pane.forget(device);
            }
        }
        self.studio.sync_modules();
        self.arrange_studio();
    }

    pub(super) fn inventory_hint(&self) -> Option<String> {
        if self.library.is_some() {
            return Some(match self.selected {
                Some(device) => format!(
                    "{} selected  Enter: add another  Esc: close",
                    self.wiring.bay.name(device)
                ),
                None => "Enter: add to canvas  Esc: close".into(),
            });
        }
        if self.hover.is_some() || self.wiring.tools.error.is_some() {
            return None;
        }
        Some(format!(
            "{}  Click name to rename  Del: remove",
            self.wiring.bay.name(self.selected?)
        ))
    }
}
