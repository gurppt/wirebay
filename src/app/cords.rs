//! Screen projection shared by drawing, hit-testing and flow markers.
use super::{App, View};
use crate::{
    document::{Cable, End, Role},
    instance::UnitId,
    layout::{p, P},
    selection::Rect,
};

pub(super) const SAMPLES: usize = 25;

pub(crate) struct FrontTrace {
    pub id: u32,
    pub points: [P; SAMPLES],
}

pub(crate) struct CrossTrace {
    pub id: u32,
    pub points: [P; 2],
    pub starts_at_a: bool,
}

pub(crate) fn curve(a: P, dir_a: P, b: P, dir_b: P) -> [P; SAMPLES] {
    let span = b - a;
    let length = span.x.hypot(span.y);
    let tangent = (0.25 * length).min(60.);
    let sag = (0.14 * length).min(54.);
    let c = a + dir_a * tangent;
    let d = b + dir_b * tangent;
    std::array::from_fn(|i| {
        let t = i as f64 / (SAMPLES - 1) as f64;
        let s = 1. - t;
        a * (s * s * s)
            + c * (3. * s * s * t)
            + d * (3. * s * t * t)
            + b * (t * t * t)
            + p(0., sag * 16. * s * s * t * t)
    })
}

pub(crate) fn on_path(path: &[P], distance: f64, reverse: bool) -> (P, f64) {
    let mut left = distance;
    let mut length = 0.;
    let mut at = if reverse {
        path[0]
    } else {
        path[path.len() - 1]
    };
    for i in 1..path.len() {
        let (a, b) = if reverse {
            (path[path.len() - i], path[path.len() - i - 1])
        } else {
            (path[i - 1], path[i])
        };
        let d = b - a;
        let segment = d.x.hypot(d.y);
        if left >= 0. && left < segment {
            at = a + d * (left / segment);
        }
        left -= segment;
        length += segment;
    }
    (at, length)
}

impl App {
    pub(crate) fn front_pin(&self, end: &End) -> (P, P) {
        let (anchor, direction) = self.front_layout.terminal(end);
        (self.camera_for(View::Front).screen(anchor), direction)
    }

    pub(crate) fn front_paths(&self) -> impl Iterator<Item = FrontTrace> + '_ {
        let area = self.camera_for(View::Front).viewport;
        let bounds = Rect {
            a: p(area.x.into(), area.y.into()),
            b: p(area.right().into(), area.bottom().into()),
        };
        self.doc.cables.iter().filter_map(move |(&id, cable)| {
            if !cable.is_front()
                || cable.is_cross_face()
                || cable
                    .ends()
                    .any(|end| self.hidden_in(end.unit, super::View::Front))
            {
                return None;
            }
            let (a, dir_a) = self.front_pin(&cable.a);
            let (b, dir_b) = self.front_pin(&cable.b);
            // 60 px for tangents and 54 px for sag. Bounds reject offscreen cords before sampling.
            if a.x.max(b.x) + 60. < bounds.a.x
                || a.x.min(b.x) - 60. >= bounds.b.x
                || a.y.max(b.y) + 114. < bounds.a.y
                || a.y.min(b.y) - 60. >= bounds.b.y
            {
                return None;
            }
            Some(FrontTrace {
                id,
                points: curve(a, dir_a, b, dir_b),
            })
        })
    }

    pub(crate) fn cross_paths(&self, face: View) -> impl Iterator<Item = CrossTrace> + '_ {
        let camera = self.camera_for(face);
        let area = camera.viewport;
        self.doc.cables.iter().filter_map(move |(&id, cable)| {
            if !cable.is_cross_face() {
                return None;
            }
            let starts_at_a = cable.a.is_front() == (face == View::Front);
            let end = if starts_at_a { &cable.a } else { &cable.b };
            if self.hidden_in(end.unit, face) {
                return None;
            }
            let (at, direction) = self.layout_for(face).terminal(end);
            let at = camera.screen(at);
            area.contains(at).then_some(CrossTrace {
                id,
                points: [at, at + direction * 34.],
                starts_at_a,
            })
        })
    }

    pub(crate) fn cable_owner(&self, cable: &Cable) -> Option<UnitId> {
        let hardware_a = !self.doc.is_bay(cable.a.unit);
        let hardware_b = !self.doc.is_bay(cable.b.unit);
        match (hardware_a, hardware_b) {
            (true, false) => Some(cable.a.unit),
            (false, true) => Some(cable.b.unit),
            (true, true) => {
                let output_b = self
                    .doc
                    .socket(&cable.b)
                    .is_some_and(|s| s.role == Role::Output);
                let output_a = self
                    .doc
                    .socket(&cable.a)
                    .is_some_and(|s| s.role == Role::Output);
                Some(match (output_a, output_b) {
                    (true, false) => cable.a.unit,
                    (false, true) => cable.b.unit,
                    _ => cable.a.unit.min(cable.b.unit),
                })
            }
            _ => Some(cable.a.unit.min(cable.b.unit)),
        }
    }
}

#[test]
fn front_curve_keeps_anchors_and_facing_tangents() {
    let a = p(10., 50.);
    let b = p(110., 50.);
    let path = curve(a, p(1., 0.), b, p(-1., 0.));
    assert_eq!(path[0], a);
    assert_eq!(path[SAMPLES - 1], b);
    assert!(path[1].x > a.x && path[SAMPLES - 2].x < b.x);
    assert!(path[SAMPLES / 2].y > a.y + 10.);
    let c = p(11., 52.);
    let short = curve(a, p(0., -1.), c, p(0., 1.));
    assert!(short.iter().all(|q| (q.y - a.y).abs() < 4.));
    assert_eq!(on_path(&path, 0., true).0, b);
}
