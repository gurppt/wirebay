use crate::{
    bay, cable,
    camera::Camera,
    draw::{Bitmap, Font, Point, Rect, rgb},
    equipment,
    geometry::{Layout, Pick},
    history::History,
    interaction::{Name, Rename, Wiring},
    model::{Bay, Device, Jack, PAIRS, Port, Side},
    movement::Movement,
    placement::Layer,
    rack,
};

const HEADER: i32 = 38;
const GRID: i32 = 20;
const TABS: [(Rect, Side); 2] = [
    (Rect::new(122, 6, 66, 25), Side::Front),
    (Rect::new(191, 6, 66, 25), Side::Rear),
];

pub struct Canvas {
    frame: Bitmap,
    camera: Camera,
    bay: Bay,
    layout: Layout,
    faces: Vec<(Device, Bitmap)>,
    names: [String; 2],
    titles: [Bitmap; 2],
    movement: Option<Movement>,
    history: History,
    wiring: Wiring,
    hover: Option<Jack>,
    rename: Option<Rename>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let bay = Bay::reference();
        let layout = Layout::new(&bay, Side::Rear);
        let mut canvas = Self {
            frame: Bitmap::new(width, height),
            camera: Camera::new(),
            bay,
            layout,
            faces: Vec::new(),
            names: ["Patch / Conversion".into(), "Dynamics".into()],
            titles: std::array::from_fn(|_| Bitmap::new(0, 0)),
            movement: None,
            history: History::default(),
            wiring: Wiring::reference(),
            hover: None,
            rename: None,
        };
        canvas.camera.pan(canvas.centered());
        canvas.update_faces();
        canvas
    }

    fn centered(&self) -> Point {
        let view = self.viewport();
        // Include the hanging loop below the last pair of sockets.
        let height = self.layout.rack(1).bounds.bottom() + 12;
        (
            view.x + (view.w - self.layout.rack(0).bounds.w) / 2,
            view.y + (view.h - height) / 2,
        )
    }

    pub fn viewport(&self) -> Rect {
        Rect::new(
            0,
            HEADER,
            self.frame.width as i32,
            (self.frame.height as i32 - HEADER).max(0),
        )
    }

    pub fn resize(&mut self, width: usize, height: usize) -> bool {
        if (width, height) == (self.frame.width, self.frame.height) {
            return false;
        }
        let before = self.centered();
        self.frame = Bitmap::new(width, height);
        let after = self.centered();
        self.camera.pan((after.0 - before.0, after.1 - before.1));
        true
    }

    pub fn dragging(&self) -> bool {
        self.wiring.drag.is_some() || self.movement.is_some()
    }

    // Return false only for a press that should pan the viewport.
    pub fn press(&mut self, point: Point) -> bool {
        self.rename = None;
        if !self.viewport().contains(point) {
            if let Some((_, side)) = TABS.iter().find(|(rect, _)| rect.contains(point))
                && *side != self.layout.side
            {
                let mut next = Layout::new(&self.bay, *side);
                next.placement = self.layout.placement.clone();
                next.arrange();
                self.layout = next;
                self.update_faces();
            }
            self.hover = None;
            return true;
        }
        let at = self.camera.logical_pixel(point);
        let pick = self.layout.pick(at);
        let local = self.layout.bay_local(at);
        let on_bay = pick == Some(Pick::Device(Device::Samson));
        if let Some(jack) = self.layout.hit(at) {
            self.wiring.start(jack, at);
            self.hover = Some(jack);
        } else if on_bay
            && let Some(section) = self.layout.sections.iter().find(|s| s.rect.contains(local))
        {
            let device = section.device;
            self.rename = Some(Rename {
                target: Name::Section(device),
                text: self.bay.names[device as usize].clone(),
                selected: true,
            });
        } else if on_bay
            && let Some(pair) = (1..=PAIRS).find(|&n| self.layout.switch(n).contains(local))
        {
            let mode = &mut self.bay.modes[pair - 1];
            *mode = mode.next();
            self.update_bay();
        } else if let Some(pick) = pick {
            self.hover = None;
            self.movement = Some(Movement::start(&self.layout, pick, at));
        } else {
            return false;
        }
        true
    }

    pub fn release(&mut self, point: Point) {
        let drop = self
            .viewport()
            .contains(point)
            .then(|| self.camera.logical_pixel(point));
        if let Some(mut movement) = self.movement.take() {
            if let Some(at) = drop {
                movement.follow(&mut self.layout, at);
                if movement.clicked
                    && let Pick::Rack(i) = movement.pick
                {
                    self.rename = Some(Rename {
                        target: Name::Rack(i),
                        text: self.names[i].clone(),
                        selected: true,
                    });
                }
                self.history.record(movement.before, &self.layout.placement);
            } else {
                self.layout.placement = movement.before;
            }
            self.layout.arrange();
        } else {
            self.wiring.finish(&self.layout, drop);
        }
        self.point_at(Some(point));
    }

    pub fn history(&mut self, redo: bool, pointer: Option<Point>) -> bool {
        if self.dragging()
            || self.rename.is_some()
            || !self.history.step(&mut self.layout.placement, redo)
        {
            return false;
        }
        self.layout.arrange();
        self.point_at(pointer);
        true
    }

    fn name_limit(&self, name: Name) -> usize {
        match name {
            Name::Section(d) => self.layout.name_limit(d),
            Name::Rack(_) => 20,
        }
    }

    pub fn key(&mut self, sym: u32) -> bool {
        if sym == 0xff1b {
            if let Some(movement) = self.movement.take() {
                self.layout.placement = movement.before;
                self.layout.arrange();
                return true;
            }
            return self.wiring.drag.take().is_some() || self.rename.take().is_some();
        }
        let Some(mut edit) = self.rename.take() else {
            return false;
        };
        if matches!(sym, 0xff0d | 0xff8d) && !edit.text.trim().is_empty() {
            match edit.target {
                Name::Section(device) => {
                    self.bay.names[device as usize] = edit.text;
                    self.update_bay();
                }
                Name::Rack(i) => {
                    self.names[i] = edit.text.trim().into();
                    self.titles[i] = self.camera.rasterize(rack::title(&self.names[i]));
                }
            }
        } else {
            edit.type_key(sym, self.name_limit(edit.target));
            self.rename = Some(edit);
        }
        true
    }

    fn update_faces(&mut self) {
        self.faces.clear();
        self.titles = self
            .names
            .each_ref()
            .map(|name| self.camera.rasterize(rack::title(name)));
        for module in &self.layout.modules {
            let rect = module.rect;
            let camera = self.camera.at((rect.x, rect.y));
            self.faces.push((
                module.device,
                camera.rasterize(equipment::draw(module, self.layout.side)),
            ));
        }
        self.update_bay();
    }

    fn update_bay(&mut self) {
        self.faces.truncate(self.layout.modules.len());
        self.faces.push((
            Device::Samson,
            self.camera
                .at((self.layout.bay.x, self.layout.bay.y))
                .rasterize(bay::draw(&self.bay, &self.layout)),
        ));
    }

    pub fn point_at(&mut self, point: Option<Point>) -> bool {
        if let Some(movement) = &mut self.movement {
            return point
                .is_some_and(|p| movement.follow(&mut self.layout, self.camera.logical_pixel(p)));
        }
        let position = point
            .filter(|&p| self.viewport().contains(p))
            .map(|p| self.camera.logical_pixel(p));
        let hover = position.and_then(|p| self.layout.hit(p));
        let mut changed = self.hover != hover;
        if let Some(drag) = &mut self.wiring.drag
            && let Some(p) = position
        {
            changed |= drag.tip != p;
            drag.tip = p;
        }
        self.hover = hover;
        changed
    }

    pub fn pan(&mut self, delta: Point) -> bool {
        self.camera.pan(delta);
        delta != (0, 0)
    }

    pub fn zoom(&mut self, point: Point, up: bool) -> bool {
        if !self.viewport().contains(point) || !self.camera.zoom_at(point, up) {
            return false;
        }
        self.point_at(Some(point));
        self.update_faces();
        true
    }

    pub fn render(&mut self) -> &Bitmap {
        let view = self.viewport();
        self.frame.pixels.fill(rgb(0x0d1222));
        if view.w > 0 && view.h > 0 {
            self.draw_grid(view);
            self.draw_scene();
        }
        self.draw_chrome();
        &self.frame
    }

    fn draw_grid(&mut self, view: Rect) {
        let size = i32::from((self.camera.percent() + 50) / 100);
        let first = self.camera.logical_pixel((view.x, view.y));
        let last = self
            .camera
            .logical_pixel((view.right() - 1, view.bottom() - 1));
        for y in (first.1.div_euclid(GRID)..=last.1.div_euclid(GRID)).map(|n| n * GRID) {
            for x in (first.0.div_euclid(GRID)..=last.0.div_euclid(GRID)).map(|n| n * GRID) {
                let dot = self.camera.project(Rect::new(x, y, 1, 1));
                self.frame.fill(
                    Rect::new(dot.x, dot.y, size, size).intersect(view),
                    rgb(0x33405b),
                );
            }
        }
    }

    fn draw_scene(&mut self) {
        let active = self.movement.as_ref().filter(|m| m.moved());
        let picked = active.map(|m| m.pick);
        let paint = |frame: &mut Bitmap, device| {
            let origin = self.camera.project(self.layout.rect(device));
            let (_, face) = self.faces.iter().find(|(d, _)| *d == device).unwrap();
            frame.blit(face, (origin.x, origin.y));
        };
        for &layer in &self.layout.placement.layers {
            match layer {
                Layer::Rack(i) => {
                    rack::draw(
                        &mut self.frame,
                        &self.camera,
                        self.layout.rack(i),
                        &self.titles[i],
                        picked == Some(Pick::Rack(i)),
                    );
                    for &d in &self.layout.placement.racks[i].devices {
                        if picked != Some(Pick::Device(d)) {
                            paint(&mut self.frame, d);
                        }
                    }
                }
                Layer::Free(d, _) if picked != Some(Pick::Device(d)) => paint(&mut self.frame, d),
                _ => {}
            }
        }
        if let Some(Pick::Device(d)) = picked {
            paint(&mut self.frame, d);
            rack::outline(&mut self.frame, &self.camera, self.layout.rect(d), 0xffc15d);
            if let Some(slot) = active.and_then(|m| m.slot) {
                rack::outline(&mut self.frame, &self.camera, slot, 0x4bd8c3);
            }
        }
        let drag = self.wiring.drag;
        let anchor = |jack| self.layout.anchor(jack);
        for (i, c) in self.wiring.cables.iter().enumerate() {
            if c.a.side() == self.layout.side && drag.and_then(|d| d.moving) != Some(i) {
                cable::draw(
                    &mut self.frame,
                    &self.camera,
                    &self.layout,
                    anchor(c.a),
                    anchor(c.b),
                    c.color,
                );
            }
        }
        if let Some(drag) = drag {
            let tip = self
                .hover
                .filter(|&j| self.wiring.accepts(j))
                .map_or(drag.tip, anchor);
            cable::draw(
                &mut self.frame,
                &self.camera,
                &self.layout,
                anchor(drag.fixed),
                tip,
                drag.color,
            );
        }
        if let Some(jack) = self.hover {
            cable::highlight(
                &mut self.frame,
                &self.camera,
                &self.layout,
                jack,
                self.wiring.accepts(jack),
            );
        }
    }

    fn draw_chrome(&mut self) {
        let width = self.frame.width as i32;
        let edit = self
            .rename
            .as_ref()
            .map(|edit| (edit, self.name_limit(edit.target)));
        let frame = &mut self.frame;
        let label = Font::Label;
        frame.fill(Rect::new(0, 0, width, HEADER), rgb(0x192338));
        frame.fill(Rect::new(0, HEADER - 2, width, 1), rgb(0x42546d));
        frame.fill(Rect::new(0, HEADER - 1, width, 1), rgb(0x060b16));
        for i in 0..3 {
            for y in 0..12 {
                frame.fill(Rect::new(18 + i * 6 - y / 2, 12 + y, 4, 1), rgb(0xffb345));
            }
        }
        frame.text((42, 10), "WIREBAY", label, rgb(0xfff3db));
        frame.fill(Rect::new(109, 7, 1, 23), rgb(0x40516b));
        for (rect, side) in TABS {
            let (top, bg, bottom, ink) = if side == self.layout.side {
                (0x9ff4e3, 0x4bd8c3, 0x248e8e, 0x0c2331)
            } else {
                (0x556884, 0x2a3952, 0x0a1021, 0xd6e0ea)
            };
            frame.bevel(rect, rgb(top), rgb(bg), rgb(bottom));
            let x = rect.x + (rect.w - label.width(side.name())) / 2;
            frame.text((x, 10), side.name(), label, rgb(ink));
        }
        let zoom = format!("{}%", self.camera.percent());
        if width >= 320 {
            frame.text(
                (width - 14 - label.width(&zoom), 10),
                &zoom,
                label,
                rgb(0xe1eaf4),
            );
        }
        if let Some((edit, limit)) = edit
            && width >= 640
        {
            let prompt = match edit.target {
                Name::Section(_) => "ID:",
                Name::Rack(_) => "Rack:",
            };
            frame.text((275, 10), prompt, label, rgb(0xffce68));
            let field = Rect::new(323, 7, limit as i32 * 8 + 14, 23);
            let bg = if edit.selected { 0x385e7c } else { 0x0b1528 };
            frame.bevel(field, rgb(0x0a1021), rgb(bg), rgb(0x8294aa));
            frame.text((330, 10), &edit.text, label, rgb(0xfff4dc));
            if !edit.selected {
                frame.fill(
                    Rect::new(330 + label.width(&edit.text), 12, 1, 13),
                    rgb(0xffce68),
                );
            }
            frame.text(
                (field.right() + 12, 10),
                if width >= 760 {
                    "Enter: OK  Esc: Cancel"
                } else {
                    "Enter: OK"
                },
                label,
                rgb(0xe4eaf0),
            );
        } else if let Some(port) = self.hover {
            let detail = match port {
                Jack::Bay(_, row, n) => {
                    let point = &self.bay.rows[row as usize][n - 1];
                    format!(
                        "{} / {} {} / TRS",
                        port.id(),
                        self.bay.names[point.device as usize],
                        point.point
                    )
                }
                Jack::Unit(device, id) => {
                    let connector = if device == Device::Behringer
                        && matches!(id, Port::Line(_) | Port::In(_))
                    {
                        "Combo"
                    } else {
                        "TRS"
                    };
                    format!(
                        "{} / {} / {connector}",
                        self.bay.names[device as usize],
                        port.id()
                    )
                }
            };
            if label.width(&detail) + 350 > width {
                return;
            }
            frame.text((275, 10), &detail, label, rgb(0xffce68));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Device::*, Row};

    fn screen(canvas: &Canvas, p: Point) -> Point {
        canvas.camera.project(Rect::new(p.0, p.1, 1, 1)).center()
    }

    #[test]
    fn rack_follows_grab_at_zoom_and_escape_restores_all_anchors() {
        let mut c = Canvas::new(1024, 600);
        c.zoom((510, 270), true);
        c.pan((28, -80));
        let before = c.layout.placement.clone();
        let title = c.layout.rack(0).title;
        // Bring the title into view, then grab it well away from its origin.
        c.pan((0, 170));
        let grab = screen(&c, title.center());
        let jack = Jack::Bay(Side::Rear, Row::Bottom, 7);
        let line = Jack::Unit(Behringer, Port::Line(1));
        let anchors = [jack, line].map(|j| c.layout.anchor(j));
        assert!(c.press(grab));
        assert!(c.point_at(Some((grab.0 - 100, grab.1 + 50))));
        for (j, (x, y)) in [jack, line].into_iter().zip(anchors) {
            assert_eq!(c.layout.anchor(j), (x - 80, y + 40));
        }
        assert!(c.key(0xff1b));
        assert_eq!(c.layout.placement, before);
        assert!(!c.history(false, None));
        for (j, p) in [jack, line].into_iter().zip(anchors) {
            c.point_at(Some(screen(&c, p)));
            assert_eq!(c.hover, Some(j));
        }
    }

    #[test]
    fn transfer_is_one_edit_across_faces_and_preserves_wiring() {
        let mut c = Canvas::new(800, 600);
        let before = c.layout.placement.clone();
        let cables = c.wiring.cables.clone();
        let drawmer = c.layout.rect(Drawmer);
        c.press(screen(&c, (drawmer.x + 45, drawmer.y + 12)));
        let target = c.layout.rect(Behringer);
        let drop = screen(&c, (target.x + 500, target.y + 10));
        c.point_at(Some(drop));
        let slot = c.movement.as_ref().unwrap().slot.unwrap();
        assert_ne!(slot, c.layout.rect(Drawmer));
        assert!(c.layout.rack(0).bounds.bottom() < c.layout.rack(1).title.y);
        c.release(drop);
        assert_eq!(c.layout.rect(Drawmer), slot);
        let after = c.layout.placement.clone();
        assert_eq!(after.racks[0].devices, [Samson, Drawmer, Behringer]);
        c.press(TABS[0].0.center());
        assert_eq!(c.layout.rect(Drawmer), slot);
        assert!(c.history(false, None));
        assert_eq!(c.layout.placement, before);
        assert_eq!(c.layout.rect(Drawmer), drawmer);
        assert!(!c.history(false, None));
        assert!(c.history(true, None));
        c.press(TABS[1].0.center());
        assert_eq!(c.layout.placement, after);
        assert_eq!(c.wiring.cables, cables);
        for cable in cables {
            for jack in [cable.a, cable.b] {
                assert_eq!(c.layout.hit(c.layout.anchor(jack)), Some(jack));
            }
        }
    }

    #[test]
    fn free_device_can_rejoin_a_rack_without_duplicating_it() {
        let mut c = Canvas::new(800, 600);
        let d = c.layout.rect(Drawmer);
        c.press(screen(&c, (d.x + 40, d.y + 12)));
        c.release((520, 450));
        assert_eq!(c.layout.placement.racks[1].devices, [Alesis]);
        assert_eq!(
            screen(&c, c.layout.rect(Drawmer).center()),
            (480 + d.w / 2, 438 + d.h / 2)
        );
        c.press((520, 450));
        let rack = c.layout.rack(1).bounds;
        c.release(screen(&c, (rack.x + 32, rack.bottom() - 3)));
        assert_eq!(c.layout.placement.layers.len(), 2);
        assert_eq!(c.layout.placement.racks[1].devices, [Alesis, Drawmer]);
        assert!(c.history(false, None));
        c.press((520, 450));
        c.release((550, 418));
        assert!(!c.history(true, None));
    }
}
