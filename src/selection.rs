//! Rectangle tests use the same polyline that X11 draws, including curved bends.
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
    pub fn intersects(&self, path: &[P]) -> bool {
        path.windows(2).any(|s| {
            let mut enter = 0_f64;
            let mut leave = 1_f64;
            for (v, d, min, max) in [
                (
                    s[0].x,
                    s[1].x - s[0].x,
                    self.a.x.min(self.b.x),
                    self.a.x.max(self.b.x),
                ),
                (
                    s[0].y,
                    s[1].y - s[0].y,
                    self.a.y.min(self.b.y),
                    self.a.y.max(self.b.y),
                ),
            ] {
                if d.abs() < f64::EPSILON {
                    if v < min || v > max {
                        return false;
                    }
                } else {
                    let t = (min - v) / d;
                    let u = (max - v) / d;
                    enter = enter.max(t.min(u));
                    leave = leave.min(t.max(u));
                }
            }
            enter <= leave
        })
    }
}
