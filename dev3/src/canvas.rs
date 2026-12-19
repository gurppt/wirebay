use crate::{
    camera::Camera,
    draw::{Bitmap, Font, Point, Rect, rgb},
    drawmer::{Drawmer, Port, Side},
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
    drawmer: Drawmer,
    face: Bitmap,
    side: Side,
    hover: Option<Port>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let drawmer = Drawmer::new();
        let side = Side::Front;
        let face = drawmer.draw(side, None);
        let mut canvas = Self {
            frame: Bitmap::new(width, height),
            camera: Camera::new(),
            drawmer,
            face,
            side,
            hover: None,
        };
        canvas.camera.pan(canvas.centered());
        canvas
    }

    fn centered(&self) -> Point {
        let view = self.viewport();
        let module = self.drawmer.bounds();
        (
            view.x + (view.w - module.w) / 2,
            view.y + (view.h - module.h) / 2,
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

    pub fn select(&mut self, point: Point) -> bool {
        let Some((_, side)) = TABS.iter().find(|(rect, _)| rect.contains(point)) else {
            return false;
        };
        if *side == self.side {
            return false;
        }
        self.side = *side;
        self.hover = None;
        self.update_face();
        true
    }

    fn update_face(&mut self) {
        self.face = self
            .camera
            .rasterize(self.drawmer.draw(self.side, self.hover));
    }

    fn hit(&self, point: Option<Point>) -> Option<Port> {
        point
            .filter(|&p| self.viewport().contains(p))
            .and_then(|p| self.drawmer.hit(self.side, self.camera.logical_pixel(p)))
    }

    pub fn point_at(&mut self, point: Option<Point>) -> bool {
        let hover = self.hit(point);
        if self.hover == hover {
            return false;
        }
        self.hover = hover;
        self.update_face();
        true
    }

    pub fn pan(&mut self, delta: Point) -> bool {
        self.camera.pan(delta);
        delta != (0, 0)
    }

    pub fn zoom(&mut self, point: Point, up: bool) -> bool {
        if !self.viewport().contains(point) || !self.camera.zoom_at(point, up) {
            return false;
        }
        self.hover = self.hit(Some(point));
        self.update_face();
        true
    }

    pub fn render(&mut self) -> &Bitmap {
        let view = self.viewport();
        self.frame.pixels.fill(rgb(0x0d1222));
        if view.w > 0 && view.h > 0 {
            self.draw_grid(view);
            self.draw_face(view);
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

    fn draw_face(&mut self, view: Rect) {
        let origin = self.camera.project(self.drawmer.bounds());
        let area = Rect::new(
            origin.x,
            origin.y,
            self.face.width as i32,
            self.face.height as i32,
        )
        .intersect(view);
        if area.w == 0 {
            return;
        }
        for y in area.y..area.bottom() {
            let src = (y - origin.y) as usize * self.face.width + (area.x - origin.x) as usize;
            let dst = y as usize * self.frame.width + area.x as usize;
            self.frame.pixels[dst..dst + area.w as usize]
                .copy_from_slice(&self.face.pixels[src..src + area.w as usize]);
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
            let (top, bg, bottom, ink) = if side == self.side {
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
        if let Some(port) = self.hover
            && width >= 460
        {
            let detail = format!("{} / TRS", port.id());
            frame.text((275, 10), &detail, label, rgb(0xffce68));
        }
    }
}
