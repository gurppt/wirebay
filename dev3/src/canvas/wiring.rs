use super::*;
use crate::bend::{Pull, Segment};
use crate::fanout::Grab;

impl Canvas {
    pub fn local_view(&mut self, point: Point, detail: bool) -> bool {
        if self.rename.is_some() || self.dragging() || self.library.is_some() {
            return false;
        }
        if self.split_menu.is_some() {
            return self.press_with(point, false);
        }
        if chrome::SPLIT.contains(point) {
            self.point_at(None);
            self.split_menu = Some(SplitMenu::default());
            return true;
        }
        if self.rename_row(point, false) {
            return true;
        }
        if let Some(Action::Tidy(i)) = chrome::hit(&self.panes, self.active, point) {
            let rear = &mut self.panes[i].rear;
            rear.reset(rear.tidy);
            self.active = i;
        } else if let Some(i) = self.pane_at(point)
            && self.panes[i].side == Side::Rear
            && let Some(Pick::Device(d)) = self.studio.rear.pick(
                &self.studio.placement,
                self.panes[i].camera.logical_pixel(point),
            )
        {
            self.panes[i].rear.toggle(d, detail);
            self.active = i;
        } else {
            return false;
        }
        self.point_at(Some(point));
        true
    }

    pub(super) fn cycle_mode(&mut self, device: Device, index: usize) {
        let modes = &mut self.wiring.bay.states.get_mut(&device).unwrap().modes;
        let before = modes[index];
        modes[index] = before.next();
        if let Err(reason) = self
            .wiring
            .patch
            .check_splits(&self.wiring.bay, None, &[], false)
        {
            self.wiring.bay.states.get_mut(&device).unwrap().modes[index] = before;
            self.wiring.tools.error = Some(reason);
            return;
        }
        self.history.record(Edit::Mode(device, index, before));
        self.update_face(device);
    }

    pub(super) fn edit_patch<T>(&mut self, edit: impl FnOnce(&mut Wiring) -> T) -> T {
        let before = self.wiring.patch.clone();
        let result = edit(&mut self.wiring);
        if before != self.wiring.patch {
            self.history.record(Edit::Patch(before));
        }
        result
    }

    pub fn command(&mut self, key: u32) -> bool {
        if self.dragging()
            || self.rename.is_some()
            || self.library.is_some()
            || self.split_menu.is_some()
        {
            return false;
        }
        if matches!(key, 0xffff | 0xff08)
            && let Some(d) = self.selected
        {
            self.delete_device(d);
            return true;
        }
        if self.edit_patch(|w| w.command(key)) {
            self.selected = None;
            return true;
        }
        false
    }

    pub(super) fn cords(&self) -> Cords<'_> {
        Cords {
            studio: &self.studio,
            panes: &self.panes,
            split: self.split.as_ref(),
            view: self.viewport(),
            wiring: &self.wiring,
            hover: None,
        }
    }

    pub(super) fn wire_motion(&mut self, point: Option<Point>, socket: bool) -> bool {
        let t = &mut self.wiring.tools;
        if let Some(g) = &mut t.pull {
            return point.is_some_and(|p| std::mem::replace(&mut g.tip, p) != p);
        }
        if let Some(g) = &mut t.grab {
            return point.is_some_and(|p| std::mem::replace(&mut g.tip, p) != p);
        }
        if let Some(y) = &t.y {
            return !y.is_empty() && std::mem::replace(&mut t.pointer, point) != point;
        }
        let mut hot = None;
        let mut relation = None;
        if !socket
            && self.wiring.drag.is_none()
            && t.preview.is_none()
            && let Some(p) = point
            && let Some(i) = self.pane_at(p)
        {
            hot = self.cords().grip(i, p).map(|g| (i, g.target));
            if hot.is_none() && self.panes[i].has_groups() {
                relation = self
                    .cords()
                    .relation_at(i, p)
                    .filter(|_| !self.panes[i].rear.mixed() || self.cords().hit(p).is_none())
                    .map(|r| (i, r));
            }
        }
        let t = &mut self.wiring.tools;
        let changed = t.hot != hot || t.relation != relation;
        t.hot = hot;
        t.relation = relation;
        changed
    }

    pub(super) fn wire_press(&mut self, i: usize, point: Point, ctrl: bool) -> bool {
        if self.wiring.tools.preview.is_some() {
            return true;
        }
        let pane = &self.panes[i];
        let jack = self.studio.layout(pane.side).hit(
            self.studio.placement_for(pane.side),
            pane.camera.logical_pixel(point),
        );
        self.hover = jack.map(|j| (i, j));
        if self.wiring.tools.y.is_some() {
            if let Some(j) = jack {
                self.wiring.tools.pointer = Some(point);
                self.edit_patch(|w| w.y_click(i, j));
            }
            return true;
        }
        if let Some(j) = jack {
            if ctrl {
                if let Some(id) = self.wiring.patch.occupied(j) {
                    self.wiring.tools.select(self.wiring.patch.target(id), true);
                }
            } else {
                if self.wiring.tools.refill.is_none() {
                    self.wiring.tools = Default::default();
                }
                self.wiring
                    .start(j, point, i, self.panes.get(1 - i).map(|p| p.side));
            }
            return true;
        }
        if let Some(grip) = self.cords().grip(i, point) {
            self.wiring.tools.select(grip.target, ctrl);
            if !ctrl {
                self.wiring.tools.grab = Some(Grab {
                    grip,
                    start: point,
                    tip: point,
                });
            }
            return true;
        }
        if let Some(hit) = self.cords().hit(point) {
            let t = &mut self.wiring.tools;
            t.select(hit.target, ctrl);
            if !ctrl && let Some(part) = hit.part {
                let segment = Segment(hit.target.id(), part);
                t.segment = Some(segment);
                t.pull = Some(Pull {
                    segment,
                    pane: i,
                    start: point,
                    tip: point,
                    scale: pane.camera.scale(),
                    sample: hit.sample,
                });
            }
            return true;
        }
        if pane.has_groups()
            && let Some(r) = self.cords().relation_at(i, point)
        {
            let targets = r.targets();
            let tools = &mut self.wiring.tools;
            let remove = ctrl && targets.iter().all(|t| tools.selected.contains(t));
            if !ctrl {
                tools.selected.clear();
            }
            for target in targets {
                if remove || !tools.selected.contains(&target) {
                    tools.select(target, true);
                }
            }
            return true;
        }
        if !ctrl {
            self.wiring.tools = Default::default();
        }
        ctrl
    }
}
