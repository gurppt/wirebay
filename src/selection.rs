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
        self.segment_interval(a, b).is_some()
    }

    pub fn clip_segment(&self, a: P, b: P) -> Option<[P; 2]> {
        let (low, high) = self.segment_interval(a, b)?;
        Some([a + (b - a) * low, a + (b - a) * high])
    }

    fn segment_interval(&self, a: P, b: P) -> Option<(f64, f64)> {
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
                    return None;
                }
            } else {
                let (t, u) = ((min - start) / delta, (max - start) / delta);
                low = low.max(t.min(u));
                high = high.min(t.max(u));
            }
        }
        (low <= high).then_some((low, high))
    }
}

#[test]
fn clips_large_canvas_coordinates_before_protocol_conversion() {
    use crate::layout::p;
    let area = Rect {
        a: p(0., 0.),
        b: p(1024., 600.),
    };
    let [start, end] = area.clip_segment(p(-40000., 50.), p(60000., 550.)).unwrap();
    assert!(start.x.abs() < 1e-8);
    assert!((start.y - 250.).abs() < 1e-8);
    assert!((end.x - 1024.).abs() < 1e-8);
    assert!((end.y - 255.12).abs() < 1e-8);
    assert!(area
        .clip_segment(p(-40000., -1000.), p(60000., -500.))
        .is_none());
}
