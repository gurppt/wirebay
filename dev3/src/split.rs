use crate::draw::{Bitmap, Point, Rect, rgb};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Columns,
    Rows,
}

impl Axis {
    fn along(self, (x, y): Point) -> i32 {
        match self {
            Self::Columns => x,
            Self::Rows => y,
        }
    }
}

pub struct Split {
    pub axis: Axis,
    ratio: f64,
    grab: Option<i32>,
}

impl Split {
    pub fn new(axis: Axis) -> Self {
        Self {
            axis,
            ratio: 0.5,
            grab: None,
        }
    }

    fn available(&self, view: Rect) -> i32 {
        (self.axis.along((view.w, view.h)) - 6).max(0)
    }

    pub fn areas(&self, view: Rect) -> [Rect; 3] {
        let total = self.available(view);
        let min = 96.min(total / 2);
        let first = ((f64::from(total) * self.ratio).round() as i32).clamp(min, total - min);
        let last = total - first;
        let Rect { x, y, w, h } = view;
        match self.axis {
            Axis::Columns => [
                Rect::new(x, y, first, h),
                Rect::new(x + first, y, w - total, h),
                Rect::new(x + w - last, y, last, h),
            ],
            Axis::Rows => [
                Rect::new(x, y, w, first),
                Rect::new(x, y + first, w, h - total),
                Rect::new(x, y + h - last, w, last),
            ],
        }
    }

    pub fn start(&mut self, view: Rect, point: Point) {
        let divider = self.areas(view)[1];
        self.grab = Some(self.axis.along(point) - self.axis.along((divider.x, divider.y)));
    }

    pub fn dragging(&self) -> bool {
        self.grab.is_some()
    }

    pub fn drag(&mut self, view: Rect, point: Point) -> bool {
        let Some(grab) = self.grab else { return false };
        let before = self.areas(view)[1];
        let pos = self.axis.along(point) - self.axis.along((view.x, view.y)) - grab;
        self.ratio = (f64::from(pos) / f64::from(self.available(view).max(1))).clamp(0., 1.);
        before != self.areas(view)[1]
    }

    pub fn end(&mut self) {
        self.grab = None;
    }

    pub fn draw(&self, frame: &mut Bitmap, view: Rect) {
        let divider = self.areas(view)[1];
        frame.bevel(divider, rgb(0x637b93), rgb(0x33465d), rgb(0x060b16));
        let (x, y) = divider.center();
        for i in -3..=3 {
            let dot = match self.axis {
                Axis::Columns => Rect::new(x - 1, y + i * 5, 2, 2),
                Axis::Rows => Rect::new(x + i * 5, y - 1, 2, 2),
            };
            frame.fill(dot.intersect(divider), rgb(0xbde2e2));
        }
    }

    // Distribute crossings along the divider, stable under either camera.
    pub fn seam(&self, view: Rect, id: u64) -> Point {
        let divider = self.areas(view)[1];
        let (x, y) = divider.center();
        let lane = (id % 23 * 9 % 23) as i32 - 11;
        match self.axis {
            // Let cords hang below the patch rows instead of arching over them.
            Axis::Columns => (x, y + (14 - lane) * divider.h / 56),
            Axis::Rows => (x + lane * divider.w / 28, y),
        }
    }
}
