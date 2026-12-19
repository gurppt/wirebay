use crate::{
    camera::Camera,
    draw::{Bitmap, Point, Rect, rgb, text_width},
    drawmer::{Drawmer, Port, Side},
};

const HEADER: i32 = 42;
const FOOTER: i32 = 28;
const GRID: i32 = 20;
const TABS: [(Rect, Side); 2] = [
    (Rect::new(122, 8, 63, 26), Side::Front),
    (Rect::new(191, 8, 63, 26), Side::Rear),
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
            (self.frame.height as i32 - HEADER - FOOTER).max(0),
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
        self.face = self.drawmer.draw(self.side, self.hover);
        true
    }

    pub fn point_at(&mut self, point: Option<Point>) -> bool {
        let hover = point
            .filter(|&p| self.viewport().contains(p))
            .and_then(|p| self.drawmer.hit(self.side, self.camera.logical_pixel(p)));
        if self.hover == hover {
            return false;
        }
        self.hover = hover;
        self.face = self.drawmer.draw(self.side, hover);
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
        self.point_at(Some(point));
        true
    }

    pub fn render(&mut self) -> &Bitmap {
        let view = self.viewport();
        self.frame.pixels.fill(rgb(0x121722));
        if view.w > 0 && view.h > 0 {
            self.draw_grid(view);
            self.draw_face(view);
        }
        self.draw_chrome();
        &self.frame
    }

    fn draw_grid(&mut self, view: Rect) {
        let first = self.camera.logical_pixel((view.x, view.y));
        let last = self
            .camera
            .logical_pixel((view.right() - 1, view.bottom() - 1));
        for y in (first.1.div_euclid(GRID)..=last.1.div_euclid(GRID)).map(|n| n * GRID) {
            for x in (first.0.div_euclid(GRID)..=last.0.div_euclid(GRID)).map(|n| n * GRID) {
                let dot = self.camera.project(Rect::new(x, y, 2, 2)).intersect(view);
                self.frame.fill(dot, rgb(0x252e40));
            }
        }
    }

    fn draw_face(&mut self, view: Rect) {
        let area = self.camera.project(self.face.bounds()).intersect(view);
        for y in area.y..area.bottom() {
            let (_, row) = self.camera.logical_pixel((area.x, y));
            for x in area.x..area.right() {
                let (col, _) = self.camera.logical_pixel((x, y));
                *self.frame.pixel(x, y) =
                    self.face.pixels[row as usize * self.face.width + col as usize];
            }
        }
    }

    fn draw_chrome(&mut self) {
        let width = self.frame.width as i32;
        let footer = self.viewport().bottom();
        let frame = &mut self.frame;
        frame.fill(Rect::new(0, 0, width, HEADER), rgb(0x191f2c));
        frame.fill(Rect::new(0, HEADER - 1, width, 1), rgb(0x394659));
        frame.fill(Rect::new(0, footer, width, FOOTER), rgb(0x191f2c));
        frame.fill(Rect::new(0, footer, width, 1), rgb(0x394659));
        frame.fill(Rect::new(12, 14, 3, 14), rgb(0x79c6be));
        frame.text((21, 14), "WIREBAY", 1, true, rgb(0xe4eaf3));
        frame.text((74, 14), "DEV3", 1, false, rgb(0x8e9db4));
        for (rect, side) in TABS {
            let active = side == self.side;
            let (border, bg, ink) = if active {
                (0x579e98, 0x294446, 0xcbf2ec)
            } else {
                (0x415069, 0x222b3c, 0xb9c6d9)
            };
            frame.fill(rect, rgb(border));
            frame.fill(
                Rect::new(rect.x + 1, rect.y + 1, rect.w - 2, rect.h - 2),
                rgb(bg),
            );
            let x = rect.x + (rect.w - text_width(side.name(), 1)) / 2;
            frame.text((x, rect.y + 6), side.name(), 1, active, rgb(ink));
        }
        let zoom = format!("{}%", self.camera.percent());
        frame.text(
            (width - 13 - text_width(&zoom, 1), 14),
            &zoom,
            1,
            true,
            rgb(0xe4eaf3),
        );
        let left = match self.hover {
            Some(port) => format!("{}  /  {}  /  TRS", port.label(), port.id()),
            None if self.side == Side::Front => "FRONT  /  Rear I/O projection".into(),
            None => "REAR  /  Physical TRS jacks".into(),
        };
        frame.text((12, footer + 7), &left, 1, false, rgb(0xc3cfdf));
        let help = "Drag to pan  /  Wheel to zoom";
        let x = width - 12 - text_width(help, 1);
        if x > 24 + text_width(&left, 1) {
            frame.text((x, footer + 7), help, 1, false, rgb(0x9caec6));
        }
    }
}
