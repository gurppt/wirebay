//! Sparse offsets on the existing parametric samples, in 1/64 world pixels.
//! A crossing has two independent paths, keyed by terminal, never by camera.
use crate::{
    assembly::Patch,
    cable::{Coord, Path, SAMPLES},
    draw::Point,
    tools::Target,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Cord,
    Fan(usize),
    Trunk,
    Y(usize),
    Span(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Segment(pub u64, pub Part);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shape {
    pub segment: Segment,
    offsets: [Point; SAMPLES],
}

#[derive(Clone, Copy)]
pub struct Hit {
    pub target: Target,
    pub part: Option<Part>,
    pub sample: f64,
}

#[derive(Clone, Copy)]
pub struct Pull {
    pub segment: Segment,
    pub pane: usize,
    pub start: Point,
    pub tip: Point,
    pub scale: f64,
    pub sample: f64,
}

impl Pull {
    pub fn moved(self) -> bool {
        self.tip
            .0
            .abs_diff(self.start.0)
            .max(self.tip.1.abs_diff(self.start.1))
            >= 3
    }

    fn delta(self, i: usize) -> Point {
        let last = (SAMPLES - 1) as f64;
        let at = self.sample.clamp(2., last - 2.);
        let side = if (i as f64) < at { at } else { last - at };
        let radius = last * 0.55;
        let t = (1. - (i as f64 - at).abs() / side.min(radius)).max(0.);
        // Near a pin let the exit tangent rotate rather than concentrating
        // the turn at the pointer. Match curvature on both sides of the pull.
        let slope = 3. * (1. - (side / radius).min(1.).powi(2));
        let weight = t * (t * (3. - 2. * t) + slope * (1. - t).powi(2)) * 64. / self.scale;
        let axis = |d: i32| (f64::from(d) * weight).round() as i32;
        (
            axis(self.tip.0 - self.start.0),
            axis(self.tip.1 - self.start.1),
        )
    }
}

impl Patch {
    pub fn bend(&mut self, pull: Pull) {
        let index = self
            .bends
            .iter()
            .position(|s| s.segment == pull.segment)
            .unwrap_or_else(|| {
                self.bends.push(Shape {
                    segment: pull.segment,
                    offsets: [(0, 0); SAMPLES],
                });
                self.bends.len() - 1
            });
        for (i, p) in self.bends[index].offsets.iter_mut().enumerate() {
            let d = pull.delta(i);
            p.0 += d.0;
            p.1 += d.1;
        }
    }

    pub fn reshape(&self, path: &mut Path, segment: Segment, scale: f64, pull: Option<Pull>) {
        let saved = self.bends.iter().find(|s| s.segment == segment);
        let pull = pull.filter(|p| p.segment == segment && p.moved());
        if saved.is_none() && pull.is_none() {
            return;
        }
        let base = *path;
        for (i, p) in path.iter_mut().enumerate() {
            let (x, y) = saved.map_or((0, 0), |s| s.offsets[i]);
            let d = pull.map_or((0, 0), |p| p.delta(i));
            p.0 += f64::from(x + d.0) * scale / 64.;
            p.1 += f64::from(y + d.1) * scale / 64.;
        }
        // Extreme pulls can fold a short branch back across itself. Relax
        // toward the chord, keeping both pins fixed even after a rack moves.
        if crosses(path) {
            let a = base[0];
            let b = base[SAMPLES - 1];
            for _ in 0..5 {
                for (i, p) in path.iter_mut().enumerate().take(SAMPLES - 1).skip(1) {
                    let t = i as f64 / (SAMPLES - 1) as f64;
                    p.0 = 0.5 * (p.0 + a.0 + t * (b.0 - a.0));
                    p.1 = 0.5 * (p.1 + a.1 + t * (b.1 - a.1));
                }
                if !crosses(path) {
                    return;
                }
            }
            *path = base;
        }
    }
}

fn crosses(path: &Path) -> bool {
    let turn = |a: Coord, b: Coord, p: Coord| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    for (i, ab) in path.windows(2).enumerate() {
        let (a, b) = (ab[0], ab[1]);
        for cd in path[i + 2..].windows(2) {
            let (c, d) = (cd[0], cd[1]);
            if a.0.min(b.0) > c.0.max(d.0) || a.0.max(b.0) < c.0.min(d.0) {
                continue;
            }
            if turn(a, b, c) * turn(a, b, d) < 0. && turn(c, d, a) * turn(c, d, b) < 0. {
                return true;
            }
        }
    }
    false
}

#[test]
fn local_offsets_follow_the_world_and_leave_pins_fixed() {
    let mut patch = Patch::default();
    let segment = Segment(0, Part::Cord);
    let mut pull = Pull {
        segment,
        pane: 0,
        start: (32, 0),
        tip: (32, 40),
        scale: 2.,
        sample: 16.,
    };
    patch.bend(pull);
    let mut path = std::array::from_fn(|i| (100. + i as f64, 60.));
    let original = path;
    patch.reshape(&mut path, segment, 1., None);
    assert_eq!(path[0], original[0]);
    assert_eq!(path[16], (116., 80.));
    assert_eq!(path[55..], original[55..]);
    pull.tip = (-350, -180);
    pull.sample = 46.;
    patch.reshape(&mut path, segment, 1., Some(pull));
    assert!(!crosses(&path));
    assert_eq!(path[64], original[64]);
}
