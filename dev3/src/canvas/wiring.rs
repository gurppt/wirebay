use super::*;

impl Canvas {
    pub(super) fn edit_patch<T>(&mut self, edit: impl FnOnce(&mut Wiring) -> T) -> T {
        let before = self.wiring.patch.clone();
        let result = edit(&mut self.wiring);
        if before != self.wiring.patch {
            self.history.record(Edit::Patch(before));
        }
        result
    }

    pub fn command(&mut self, key: u32) -> bool {
        !self.dragging() && self.rename.is_none() && self.edit_patch(|w| w.command(key))
    }

    pub(super) fn wire_press(&mut self, i: usize, point: Point, ctrl: bool) -> bool {
        if self.wiring.tools.preview.is_some() {
            return true;
        }
        let pane = &self.panes[i];
        let jack = self
            .studio
            .layout(pane.side)
            .hit(&self.studio.placement, pane.camera.logical_pixel(point));
        self.hover = jack.map(|j| (i, j));
        if self.wiring.tools.y.is_some() {
            if let Some(j) = jack {
                self.edit_patch(|w| w.y_click(i, j));
            }
            return true;
        }
        if let Some(j) = jack {
            if ctrl {
                if let Some(id) = self.wiring.patch.occupied(j) {
                    self.wiring.tools.select(id, true);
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
        let cords = Cords {
            studio: &self.studio,
            panes: &self.panes,
            split: self.split.as_ref(),
            view: self.viewport(),
            wiring: &self.wiring,
            hover: None,
        };
        if let Some(id) = cords.hit(point) {
            self.wiring.tools.select(id, ctrl);
            return true;
        }
        if !ctrl {
            self.wiring.tools = Default::default();
        }
        ctrl
    }
}
