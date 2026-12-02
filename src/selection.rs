//! Selection rectangles in canvas coordinates.
use crate::layout::P;

#[derive(Clone, Copy)]
pub struct Rect {
    pub a: P,
    pub b: P,
}
impl Rect {
    pub fn contains(&self, p: P) -> bool {
        p.x >= self.a.x.min(self.b.x)
            && p.x <= self.a.x.max(self.b.x)
            && p.y >= self.a.y.min(self.b.y)
            && p.y <= self.a.y.max(self.b.y)
    }
}
