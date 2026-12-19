use crate::{
    bay, cable,
    camera::Camera,
    draw::{Bitmap, Font, Point, Rect, rgb},
    equipment,
    geometry::Layout,
    interaction::{Rename, Wiring},
    model::{Bay, Jack, PAIRS, Side},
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
    faces: Vec<(Rect, Bitmap)>,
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
        let height = self.layout.modules[1].rect.bottom() + 24;
        (
            view.x + (view.w - self.layout.bay.w) / 2,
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

    pub fn wiring(&self) -> bool {
        self.wiring.drag.is_some()
    }

    // Return false only for a press that should pan the viewport.
    pub fn press(&mut self, point: Point) -> bool {
        self.rename = None;
        if !self.viewport().contains(point) {
            if let Some((_, side)) = TABS.iter().find(|(rect, _)| rect.contains(point))
                && *side != self.layout.side
            {
                self.layout = Layout::new(&self.bay, *side);
                self.update_faces();
            }
            self.hover = None;
            return true;
        }
        let at = self.camera.logical_pixel(point);
        if let Some(jack) = self.layout.hit(at) {
            self.wiring.start(jack, at);
            self.hover = Some(jack);
        } else if let Some(section) = self.layout.sections.iter().find(|s| s.rect.contains(at)) {
            let device = section.device;
            self.rename = Some(Rename {
                device,
                text: self.bay.names[device as usize].clone(),
                selected: true,
            });
        } else if let Some(pair) = (1..=PAIRS).find(|&n| self.layout.switch(n).contains(at)) {
            let mode = &mut self.bay.modes[pair - 1];
            *mode = mode.next();
            self.update_bay();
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
        self.wiring.finish(&self.layout, drop);
        self.point_at(Some(point));
    }

    pub fn key(&mut self, sym: u32) -> bool {
        if sym == 0xff1b {
            return self.wiring.drag.take().is_some() || self.rename.take().is_some();
        }
        let Some(edit) = &mut self.rename else {
            return false;
        };
        if matches!(sym, 0xff0d | 0xff8d) && !edit.text.is_empty() {
            self.bay.names[edit.device as usize] = std::mem::take(&mut edit.text);
            self.rename = None;
            self.update_bay();
        } else {
            edit.type_key(sym, self.layout.name_limit(edit.device));
        }
        true
    }

    fn update_faces(&mut self) {
        self.faces.clear();
        for module in &self.layout.modules {
            let rect = module.rect;
            let camera = self.camera.at((rect.x, rect.y));
            self.faces.push((
                rect,
                camera.rasterize(equipment::draw(module, self.layout.side)),
            ));
        }
        self.update_bay();
    }

    fn update_bay(&mut self) {
        self.faces.truncate(self.layout.modules.len());
        self.faces.push((
            self.layout.bay,
            self.camera.rasterize(bay::draw(&self.bay, &self.layout)),
        ));
    }

    pub fn point_at(&mut self, point: Option<Point>) -> bool {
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
            self.draw_scene(view);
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

    fn draw_scene(&mut self, view: Rect) {
        for (rect, face) in &self.faces {
            let origin = self.camera.project(*rect);
            let area = face
                .bounds()
                .translated((origin.x, origin.y))
                .intersect(view);
            if area.w == 0 {
                continue;
            }
            for y in area.y..area.bottom() {
                let src = (y - origin.y) as usize * face.width + (area.x - origin.x) as usize;
                let dst = y as usize * self.frame.width + area.x as usize;
                self.frame.pixels[dst..dst + area.w as usize]
                    .copy_from_slice(&face.pixels[src..src + area.w as usize]);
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
        if let Some(edit) = &self.rename
            && width >= 640
        {
            let limit = self.layout.name_limit(edit.device);
            frame.text((275, 10), "ID:", label, rgb(0xffce68));
            let field = Rect::new(305, 7, limit as i32 * 8 + 14, 23);
            let bg = if edit.selected { 0x385e7c } else { 0x0b1528 };
            frame.bevel(field, rgb(0x0a1021), rgb(bg), rgb(0x8294aa));
            frame.text((312, 10), &edit.text, label, rgb(0xfff4dc));
            if !edit.selected {
                frame.fill(
                    Rect::new(312 + label.width(&edit.text), 12, 1, 13),
                    rgb(0xffce68),
                );
            }
            frame.text(
                (field.right() + 12, 10),
                "Enter: OK  Esc: Cancel",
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
                Jack::Unit(device, _) => {
                    format!("{} / {} / TRS", self.bay.names[device as usize], port.id())
                }
            };
            if label.width(&detail) + 350 > width {
                return;
            }
            frame.text((275, 10), &detail, label, rgb(0xffce68));
        }
    }
}
