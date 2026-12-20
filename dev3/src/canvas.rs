use crate::{
    chrome::{self, Action, HEADER},
    cords::Cords,
    draw::{Bitmap, Point, Rect, rgb},
    geometry::{Pick, Studio},
    history::{Edit, History},
    interaction::{Name, Rename, Wiring},
    model::{Device, Jack, PAIRS, Side},
    movement::Movement,
    pane::Pane,
    split::Split,
};
mod wiring;

pub struct Canvas {
    frame: Bitmap,
    studio: Studio,
    panes: Vec<Pane>,
    active: usize,
    split: Option<Split>,
    names: [String; 2],
    movement: Option<Movement>,
    history: History,
    wiring: Wiring,
    hover: Option<(usize, Jack)>,
    rename: Option<Rename>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let wiring = Wiring::reference();
        let studio = Studio::new(&wiring.bay);
        let mut canvas = Self {
            frame: Bitmap::new(width, height),
            studio,
            panes: Vec::with_capacity(2),
            active: 0,
            split: None,
            names: ["Patch / Conversion".into(), "Dynamics".into()],
            movement: None,
            history: History::default(),
            wiring,
            hover: None,
            rename: None,
        };
        canvas.add_pane(canvas.viewport(), Side::Rear);
        canvas
    }

    fn viewport(&self) -> Rect {
        Rect::new(
            0,
            HEADER,
            self.frame.width as i32,
            (self.frame.height as i32 - HEADER).max(0),
        )
    }

    fn add_pane(&mut self, view: Rect, side: Side) {
        let mut pane = Pane::new(view, side, self.studio.bounds(side));
        pane.update_faces(self.studio.layout(side), &self.wiring.bay, &self.names);
        self.panes.push(pane);
    }

    fn arrange_views(&mut self) {
        let view = self.viewport();
        if let Some(split) = &self.split {
            let [a, _, b] = split.areas(view);
            self.panes[0].resize(a);
            self.panes[1].resize(b);
        } else {
            self.panes[0].resize(view);
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) -> bool {
        if (width, height) == (self.frame.width, self.frame.height) {
            return false;
        }
        self.frame = Bitmap::new(width, height);
        self.arrange_views();
        true
    }

    fn action(&mut self, action: Action) {
        self.hover = None;
        self.wiring.tools.hot = None;
        self.wiring.tools.relation = None;
        if let Action::Tidy(i) = action {
            if self.panes[i].side == Side::Rear {
                self.active = i;
                let rear = &mut self.panes[i].rear;
                rear.reset(!rear.tidy);
            }
            return;
        }
        if self.wiring.tools.y.is_some()
            && !matches!(action,Action::Split(_) if self.split.is_some())
        {
            self.wiring.tools = Default::default();
        }
        match action {
            Action::Tidy(_) => unreachable!(),
            Action::Face(i, side) => {
                self.active = i;
                let pane = &mut self.panes[i];
                if pane.side != side {
                    pane.side = side;
                    pane.update_faces(self.studio.layout(side), &self.wiring.bay, &self.names);
                }
            }
            Action::Split(axis) => {
                if let Some(split) = &mut self.split {
                    split.axis = axis;
                    self.arrange_views();
                } else {
                    let split = Split::new(axis);
                    let [a, _, b] = split.areas(self.viewport());
                    let side = self.panes[0].side;
                    let rear = std::mem::take(&mut self.panes[0].rear);
                    self.panes.clear();
                    self.add_pane(a, side);
                    self.panes[0].rear = rear;
                    self.add_pane(b, side.opposite());
                    self.split = Some(split);
                }
            }
            Action::Close => {
                self.panes.remove(1 - self.active);
                self.active = 0;
                self.split = None;
                self.arrange_views();
            }
        }
    }

    pub fn pane_at(&self, point: Point) -> Option<usize> {
        self.panes.iter().position(|p| p.view.contains(point))
    }

    fn dividing(&self) -> bool {
        self.split.as_ref().is_some_and(Split::dragging)
    }

    pub fn dragging(&self) -> bool {
        self.wiring.drag.is_some()
            || self.wiring.tools.grab.is_some()
            || self.wiring.tools.pull.is_some()
            || self.movement.is_some()
            || self.dividing()
    }

    // Return false only for a press that should pan the viewport.
    pub fn press_with(&mut self, point: Point, ctrl: bool) -> bool {
        if self.dragging() {
            return true;
        }
        self.rename = None;
        let view = self.viewport();
        if !view.contains(point) {
            if let Some(action) = chrome::hit(view.w, &self.panes, point) {
                self.action(action);
            }
            return true;
        }
        self.hover = None;
        let Some(i) = self.pane_at(point) else {
            if let Some(split) = &mut self.split {
                split.start(view, point);
            }
            return true;
        };
        self.active = i;
        if self.wire_press(i, point, ctrl) {
            return true;
        }
        let pane = &self.panes[i];
        let layout = self.studio.layout(pane.side);
        let at = pane.camera.logical_pixel(point);
        let pick = layout.pick(&self.studio.placement, at);
        let local = layout.bay_local(at);
        let on_bay = pick == Some(Pick::Device(Device::Samson));
        if on_bay && let Some(section) = layout.sections.iter().find(|s| s.rect.contains(local)) {
            let device = section.device;
            self.rename = Some(Rename {
                target: Name::Section(device),
                text: self.wiring.bay.names[device as usize].clone(),
                selected: true,
            });
        } else if on_bay && let Some(pair) = (1..=PAIRS).find(|&n| layout.switch(n).contains(local))
        {
            self.cycle_mode(pair - 1);
        } else if let Some(pick) = pick {
            self.movement = Some(Movement::start(&self.studio, pick, layout.physical(at)));
        } else {
            return false;
        }
        true
    }

    pub fn release(&mut self, point: Point) {
        self.point_at(Some(point));
        if self.dividing() {
            self.split.as_mut().unwrap().end();
        } else if let Some(movement) = self.movement.take() {
            if self.panes[self.active].view.contains(point) {
                if movement.clicked
                    && let Pick::Rack(i) = movement.pick
                {
                    self.rename = Some(Rename {
                        target: Name::Rack(i),
                        text: self.names[i].clone(),
                        selected: true,
                    });
                }
                if movement.before != self.studio.placement {
                    self.history.record(Edit::Move(movement.before));
                }
            } else {
                self.studio.placement = movement.before;
            }
            self.arrange_studio();
        } else if let Some(pull) = self.wiring.tools.pull.take() {
            if self.pane_at(point) == Some(pull.pane) && pull.moved() {
                self.edit_patch(|w| w.patch.bend(pull));
            }
            return;
        } else if let Some(grab) = self.wiring.tools.grab.take() {
            if self.pane_at(point) == Some(grab.grip.pane)
                && let Some(offset) = grab.offset()
            {
                self.edit_patch(|w| w.move_joint(grab.grip.target, Some(offset)));
            }
            return;
        } else if self.wiring.drag.is_some() {
            if let Some(i) = self.pane_at(point) {
                let pane = &self.panes[i];
                let at = pane.camera.logical_pixel(point);
                let background = self
                    .studio
                    .layout(pane.side)
                    .background(&self.studio.placement, at)
                    .then_some(pane.side);
                let jack = self.hover.map(|(_, j)| j);
                self.edit_patch(|w| w.finish(jack, i, background));
            } else {
                self.wiring.drag = None;
            }
        }
        self.point_at(Some(point));
    }

    pub fn history(&mut self, redo: bool, pointer: Option<Point>) -> bool {
        let modes = self.wiring.bay.modes;
        if self.dragging()
            || self.rename.is_some()
            || !self
                .history
                .step(&mut self.studio.placement, &mut self.wiring, redo)
        {
            return false;
        }
        self.wiring.tools = Default::default();
        if modes != self.wiring.bay.modes {
            self.update_bay();
        } else {
            self.arrange_studio();
        }
        self.point_at(pointer);
        true
    }

    fn arrange_studio(&mut self) {
        self.studio.arrange();
        for pane in &mut self.panes {
            pane.refresh_positions(self.studio.layout(pane.side), &self.wiring.bay);
        }
    }

    fn name_limit(&self, name: Name) -> usize {
        match name {
            Name::Section(d) => self.studio.rear.name_limit(d),
            Name::Rack(_) => 20,
        }
    }

    pub fn key(&mut self, sym: u32) -> bool {
        if sym == 0xff1b {
            if self.dividing() {
                self.split.as_mut().unwrap().end();
                return true;
            }
            if let Some(movement) = self.movement.take() {
                self.studio.placement = movement.before;
                self.studio.arrange();
                return true;
            }
            return self.wiring.drag.take().is_some()
                || self.rename.take().is_some()
                || self.wiring.command(sym);
        }
        let Some(mut edit) = self.rename.take() else {
            return !matches!(sym, 0x6d | 0x4d) && self.command(sym);
        };
        if matches!(sym, 0xff0d | 0xff8d) && !edit.text.trim().is_empty() {
            match edit.target {
                Name::Section(device) => {
                    self.wiring.bay.names[device as usize] = edit.text;
                    self.update_bay();
                }
                Name::Rack(i) => {
                    self.names[i] = edit.text.trim().into();
                    for pane in &mut self.panes {
                        pane.update_title(i, &self.names[i]);
                    }
                }
            }
        } else {
            edit.type_key(sym, self.name_limit(edit.target));
            self.rename = Some(edit);
        }
        true
    }

    fn update_bay(&mut self) {
        for pane in &mut self.panes {
            pane.update_bay(self.studio.layout(pane.side), &self.wiring.bay);
        }
    }

    pub fn point_at(&mut self, point: Option<Point>) -> bool {
        let view = self.viewport();
        if let Some(split) = &mut self.split
            && split.dragging()
        {
            let changed = point.is_some_and(|p| split.drag(view, p));
            if changed {
                self.arrange_views();
            }
            return changed;
        }
        if let Some(movement) = &mut self.movement {
            let pane = &self.panes[self.active];
            return point.is_some_and(|p| {
                let at = self
                    .studio
                    .layout(pane.side)
                    .physical(pane.camera.logical_pixel(p));
                movement.follow(&mut self.studio, at)
            });
        }
        if self.wiring.tools.pull.is_some() || self.wiring.tools.grab.is_some() {
            return self.wire_motion(point, false);
        }
        let hover = point.and_then(|p| {
            let i = self.pane_at(p)?;
            let pane = &self.panes[i];
            let at = pane.camera.logical_pixel(p);
            self.studio
                .layout(pane.side)
                .hit(&self.studio.placement, at)
                .map(|j| (i, j))
        });
        let mut changed = self.hover != hover;
        changed |= self.wire_motion(point, hover.is_some());
        if let Some(drag) = &mut self.wiring.drag
            && let Some(p) = point
        {
            changed |= drag.tip != p;
            drag.tip = p;
        }
        self.hover = hover;
        changed
    }

    pub fn pan(&mut self, i: usize, delta: Point) -> bool {
        self.active = i;
        self.panes[i].camera.pan(delta);
        delta != (0, 0)
    }

    pub fn zoom(&mut self, point: Point, up: bool) -> bool {
        let Some(i) = self.pane_at(point) else {
            return false;
        };
        let pane = &mut self.panes[i];
        if !pane.camera.zoom_at(point, up) {
            return false;
        }
        self.active = i;
        pane.update_faces(self.studio.layout(pane.side), &self.wiring.bay, &self.names);
        self.point_at(Some(point));
        true
    }

    pub fn render(&mut self) -> &Bitmap {
        let view = self.viewport();
        self.frame.pixels.fill(rgb(0x0d1222));
        for pane in &self.panes {
            self.frame.set_clip(pane.view);
            pane.draw(&mut self.frame, &self.studio, self.movement.as_ref());
        }
        self.frame.set_clip(view);
        if let Some(split) = &self.split {
            split.draw(&mut self.frame, view);
        }
        Cords {
            studio: &self.studio,
            panes: &self.panes,
            split: self.split.as_ref(),
            view,
            wiring: &self.wiring,
            hover: self.hover,
        }
        .draw(&mut self.frame);
        self.frame.set_clip(self.frame.bounds());
        let edit = self
            .rename
            .as_ref()
            .map(|edit| (edit, self.name_limit(edit.target)));
        chrome::draw(
            &mut self.frame,
            &self.panes,
            self.active,
            self.split.as_ref().map(|s| s.axis),
            &self.wiring.bay,
            chrome::Status {
                hover: self.hover.map(|(_, j)| j),
                hint: self.wiring.hint(),
            },
            edit,
        );
        &self.frame
    }
}

#[cfg(test)]
mod tests;
