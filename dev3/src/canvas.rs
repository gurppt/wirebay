use crate::{
    chrome::{self, Action, FOOTER, HEADER, SplitMenu},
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
mod inventory;
mod library;
mod sidebar;
mod wiring;
use library::Library;
use sidebar::Sidebar;

pub struct Canvas {
    frame: Bitmap,
    studio: Studio,
    panes: Vec<Pane>,
    active: usize,
    split: Option<Split>,
    split_menu: Option<SplitMenu>,
    names: Vec<String>,
    movement: Option<Movement>,
    history: History,
    wiring: Wiring,
    hover: Option<(usize, Jack)>,
    rename: Option<Rename>,
    sidebar: Sidebar,
    library: Option<Library>,
    next_device: u32,
    selected: Option<Device>,
}

impl Canvas {
    pub fn open(&mut self, path: &std::path::Path) -> Result<(), String> {
        let session = crate::project::Session::load(path)?;
        let (studio, names) = session.studio();
        let mut wiring = Wiring::reference();
        wiring.patch = session.patch();
        wiring.next_id = crate::project::NEW;
        let doc = &session.project.document;
        wiring.bay.aliases = doc
            .units()
            .map(|id| (Device::Real(id), doc.alias(id).into()))
            .collect();
        wiring.session = Some(session);
        self.studio = studio;
        self.names = names;
        self.wiring = wiring;
        self.panes.clear();
        self.add_pane(self.viewport(), Side::Rear);
        Ok(())
    }
    pub fn new(width: usize, height: usize) -> Self {
        let wiring = Wiring::reference();
        let studio = Studio::new(&wiring.bay);
        let mut canvas = Self {
            frame: Bitmap::new(width, height),
            studio,
            panes: Vec::with_capacity(2),
            active: 0,
            split: None,
            split_menu: None,
            names: vec!["Patch / Conversion".into(), "Dynamics".into()],
            movement: None,
            history: History::default(),
            wiring,
            hover: None,
            rename: None,
            sidebar: Sidebar::default(),
            library: None,
            next_device: crate::catalog::initial::NEXT,
            selected: None,
        };
        canvas.add_pane(canvas.viewport(), Side::Rear);
        canvas
    }

    fn viewport(&self) -> Rect {
        let left = if self.sidebar.collapsed || self.wiring.session.is_some() {
            0
        } else {
            sidebar::WIDTH.min(self.frame.width as i32)
        };
        Rect::new(
            left,
            HEADER,
            self.frame.width as i32 - left,
            (self.frame.height as i32 - HEADER - FOOTER).max(0),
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
        if let Some(library) = &mut self.library {
            library.constrain(self.frame.bounds());
        }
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
            Action::Link => {
                let before = self.studio.independent_front.take();
                if before.is_none() {
                    self.studio.independent_front = Some(self.studio.placement.clone());
                } else {
                    self.arrange_studio();
                    if let Some(device) = self.selected {
                        self.reveal_row(device);
                    }
                }
                self.history.record(Edit::Link(before));
            }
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
        if self.library.is_some() || self.split_menu.is_some() || self.on_devices_tab(point) {
            return None;
        }
        self.panes.iter().position(|p| p.view.contains(point))
    }

    fn dividing(&self) -> bool {
        self.split.as_ref().is_some_and(Split::dragging)
    }

    pub fn dragging(&self) -> bool {
        self.library.as_ref().is_some_and(Library::dragging)
            || self.wiring.drag.is_some()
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
        if let Some(library) = &mut self.library {
            let result = library.press(point, &self.studio);
            self.library_result(result);
            return true;
        }
        if self.split_menu.take().is_some() {
            if let Some(axis) = SplitMenu::hit(point) {
                self.action(Action::Split(axis));
            }
            return true;
        }
        self.rename = None;
        let view = self.viewport();
        if self.on_devices_tab(point) {
            self.toggle_sidebar();
            return true;
        }
        if !view.contains(point) {
            if (HEADER..view.bottom()).contains(&point.1) && view.x > 0 {
                self.sidebar_press(point);
            } else if let Some(action) = chrome::hit(&self.panes, self.active, point) {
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
        self.selected = None;
        if self.wire_press(i, point, ctrl) {
            return true;
        }
        let pane = &self.panes[i];
        let layout = self.studio.layout(pane.side);
        let at = pane.camera.logical_pixel(point);
        let Some(pick) = layout.pick(self.studio.placement_for(pane.side), at) else {
            return false;
        };
        let side = pane.side;
        let physical = layout.physical(at);
        if let Pick::Device(device @ Device::Native(..)) = pick {
            let rect = layout.rect(device);
            if crate::panel::tag_rect(rect, &self.wiring.bay.tag(device)).contains(at) {
                self.rename_device(device);
                self.reveal_row(device);
                return true;
            }
            if device.is_bay() {
                let local = (at.0 - rect.x, at.1 - rect.y);
                if let Some(section) = layout.sections.iter().find(|s| s.rect.contains(local)) {
                    self.rename = Some(Rename {
                        target: Name::Section(device, section.strip),
                        text: self.wiring.bay.states[&device].names[section.strip as usize].clone(),
                        selected: true,
                    });
                    return true;
                }
                if let Some(pair) = (1..=PAIRS).find(|&n| layout.switch(n).contains(local)) {
                    self.cycle_mode(device, pair - 1);
                    return true;
                }
            }
            self.selected = Some(device);
            self.reveal_row(device);
        }
        self.movement = Some(Movement::start(&self.studio, side, pick, physical));
        true
    }

    pub fn release(&mut self, point: Point) {
        self.point_at(Some(point));
        if let Some(library) = &mut self.library {
            library.release();
            return;
        } else if self.dividing() {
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
                if &movement.before != self.studio.placement_for(movement.side) {
                    self.history
                        .record(Edit::Move(movement.side, movement.before));
                    if let Some(device) = self.selected {
                        self.reveal_row(device);
                    }
                }
            } else {
                *self.studio.placement_for_mut(movement.side) = movement.before;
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
                    .background(self.studio.placement_for(pane.side), at)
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
        if self.dragging()
            || self.rename.is_some()
            || self.library.is_some()
            || self.split_menu.is_some()
        {
            return false;
        }
        let Some(edit) = self.history.step(&mut self.studio, &mut self.wiring, redo) else {
            return false;
        };
        self.wiring.tools = Default::default();
        self.selected = None;
        match *edit {
            Edit::Mode(device, ..) | Edit::Rename(device, _) => self.update_face(device),
            Edit::Inventory { device, .. } => self.sync_inventory(device),
            Edit::Move(..) | Edit::Link(_) => self.arrange_studio(),
            Edit::Patch(_) => {}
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
            Name::Section(_, strip) => self.studio.rear.name_limit(strip),
            Name::Rack(_) => 20,
            Name::Device(d) => {
                if d.is_pedal() {
                    8
                } else {
                    15
                }
            }
        }
    }

    pub fn key(&mut self, sym: u32) -> bool {
        if self.split_menu.is_some() {
            if sym == 0xff1b {
                self.split_menu = None;
                return true;
            }
            return false;
        }
        if let Some(library) = &mut self.library {
            let result = library.key(sym, &self.studio);
            self.library_result(result);
            return true;
        }
        if sym == 0xff1b {
            if self.dividing() {
                self.split.as_mut().unwrap().end();
                return true;
            }
            if let Some(movement) = self.movement.take() {
                *self.studio.placement_for_mut(movement.side) = movement.before;
                self.studio.arrange();
                return true;
            }
            return self.wiring.drag.take().is_some()
                || self.rename.take().is_some()
                || self.selected.take().is_some()
                || self.wiring.command(sym);
        }
        let Some(mut edit) = self.rename.take() else {
            return !matches!(sym, 0x6d | 0x4d) && self.command(sym);
        };
        if matches!(sym, 0xff0d | 0xff8d) && !edit.text.trim().is_empty() {
            match edit.target {
                Name::Section(device, strip) => {
                    self.wiring.bay.states.get_mut(&device).unwrap().names[strip as usize] =
                        edit.text;
                    self.update_face(device);
                }
                Name::Device(device) => {
                    let name = edit.text.trim();
                    if name != self.wiring.bay.tag(device) {
                        let before = self.wiring.bay.aliases.insert(device, name.into());
                        self.history.record(Edit::Rename(device, before));
                        self.update_face(device);
                    }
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

    fn update_face(&mut self, device: Device) {
        for pane in &mut self.panes {
            pane.update_face(self.studio.layout(pane.side), &self.wiring.bay, device);
        }
    }

    pub fn point_at(&mut self, point: Option<Point>) -> bool {
        if let Some(menu) = &mut self.split_menu {
            let next = point.and_then(SplitMenu::hit);
            return std::mem::replace(&mut menu.hovered, next) != next;
        }
        if let Some(library) = &mut self.library {
            return library.motion(point, self.frame.bounds());
        }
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
                .hit(self.studio.placement_for(pane.side), at)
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
        let changed = std::mem::replace(&mut self.active, i) != i;
        self.panes[i].camera.pan(delta);
        changed || delta != (0, 0)
    }

    pub fn zoom(&mut self, point: Point, up: bool) -> bool {
        if self.library.is_some() || self.split_menu.is_some() {
            return false;
        }
        let view = self.viewport();
        if point.0 < view.x && (HEADER..view.bottom()).contains(&point.1) {
            return self.scroll_sidebar(up);
        }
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
            pane.draw(
                &mut self.frame,
                &self.studio,
                self.movement.as_ref(),
                self.selected,
            );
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
        let hint = self
            .split_menu
            .as_ref()
            .map(|m| {
                match m.hovered {
                    Some(crate::split::Axis::Columns) => "Vertical split",
                    Some(crate::split::Axis::Rows) => "Horizontal split",
                    None => "Choose split orientation  Esc: cancel",
                }
                .into()
            })
            .or_else(|| self.inventory_hint())
            .or_else(|| self.wiring.hint())
            .or_else(|| Some(self.wiring.session.as_ref()?.hint(self.hover?.1)));
        let edit = self
            .rename
            .as_ref()
            .map(|edit| (edit, self.name_limit(edit.target)));
        chrome::draw(
            &mut self.frame,
            &self.panes,
            self.active,
            self.studio.linked(),
        );
        chrome::status(
            &mut self.frame,
            &self.panes[self.active],
            &self.wiring.bay,
            self.hover.map(|(_, j)| j),
            hint,
            edit,
        );
        if self.wiring.session.is_none() {
            self.draw_sidebar();
        }
        if let Some(menu) = &self.split_menu {
            menu.draw(&mut self.frame);
        }
        if let Some(library) = &self.library {
            library.draw(&mut self.frame);
        }
        &self.frame
    }
}

#[cfg(test)]
mod tests;
