//! Selection rectangles in canvas coordinates.
use crate::layout::P;

#[derive(Clone, Copy, PartialEq)]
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

    pub fn intersects_segment(&self, a: P, b: P) -> bool {
        let mut low: f64 = 0.;
        let mut high: f64 = 1.;
        for (min, max, start, delta) in [
            (
                self.a.x.min(self.b.x),
                self.a.x.max(self.b.x),
                a.x,
                b.x - a.x,
            ),
            (
                self.a.y.min(self.b.y),
                self.a.y.max(self.b.y),
                a.y,
                b.y - a.y,
            ),
        ] {
            if delta == 0. {
                if !(min..=max).contains(&start) {
                    return false;
                }
            } else {
                let (t, u) = ((min - start) / delta, (max - start) / delta);
                low = low.max(t.min(u));
                high = high.min(t.max(u));
            }
        }
        low <= high
    }
}

impl Rect {
    /// An exact axis-aligned segment test which permits tangent contact with a
    /// rectangle perimeter. A path through an object's interior is invalid.
    pub(crate) fn intersects_interior(self, a: P, b: P) -> bool {
        if a.x == b.x {
            self.a.x < a.x
                && a.x < self.b.x
                && a.y.min(b.y).max(self.a.y) < a.y.max(b.y).min(self.b.y)
        } else if a.y == b.y {
            self.a.y < a.y
                && a.y < self.b.y
                && a.x.min(b.x).max(self.a.x) < a.x.max(b.x).min(self.b.x)
        } else {
            false
        }
    }
}
