//! World-space cord geometry and its projection for drawing, hit-testing and flow.
use super::{App, View};
use crate::{
    document::{Cable, Role},
    instance::UnitId,
    layout::{p, Camera, P},
    selection::Rect,
};

pub(super) const SAMPLES: usize = 25;

pub(crate) struct FrontTrace {
    pub id: u32,
    pub points: [P; SAMPLES],
}

pub(crate) struct CrossTrace {
    pub id: u32,
    pub points: [P; SAMPLES],
    pub starts_at_a: bool,
}

pub(crate) const CROSS_STUB: f64 = 34.;
const MAX_TANGENT: f64 = 60.;
const MAX_SAG: f64 = 54.;

pub(crate) fn cord_world(a: P, dir_a: P, b: P, dir_b: P, slack: u8) -> [P; SAMPLES] {
    let span = b - a;
    let length = span.x.hypot(span.y);
    let tangent = (0.25 * length).min(MAX_TANGENT);
    let sag = (0.14 * length).min(MAX_SAG) * f64::from(slack.min(100)) / 50.;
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

pub(crate) fn curve(a: P, dir_a: P, b: P, dir_b: P) -> [P; SAMPLES] {
    cord_world(a, dir_a, b, dir_b, 50)
}

pub(super) fn viewport_bounds(camera: &Camera) -> Rect {
    let area = camera.viewport;
    Rect {
        a: p(area.x.into(), area.y.into()),
        b: p(area.right().into(), area.bottom().into()),
    }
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
    pub(crate) fn front_paths(&self) -> impl Iterator<Item = FrontTrace> + '_ {
        self.front_paths_for(self.camera_for(View::Front))
    }

    pub(super) fn front_paths_for<'a>(
        &'a self,
        camera: &'a Camera,
    ) -> impl Iterator<Item = FrontTrace> + 'a {
        let bounds = viewport_bounds(camera);
        let slack = self.preferences.cable_slack;
        let side = MAX_TANGENT * camera.zoom;
        let down = side + MAX_SAG * camera.zoom * f64::from(slack.min(100)) / 50.;
        self.doc.cables.iter().filter_map(move |(&id, cable)| {
            if !cable.is_front()
                || cable.is_cross_face()
                || !self.connection_unfolded((cable.a.unit, cable.b.unit))
                || cable
                    .ends()
                    .any(|end| self.hidden_in(end.unit, View::Front))
            {
                return None;
            }
            let (a, dir_a) = self.front_layout.terminal(&cable.a);
            let (b, dir_b) = self.front_layout.terminal(&cable.b);
            let (start, end) = (camera.screen(a), camera.screen(b));
            if start.x.max(end.x) + side < bounds.a.x
                || start.x.min(end.x) - side >= bounds.b.x
                || start.y.max(end.y) + down < bounds.a.y
                || start.y.min(end.y) - side >= bounds.b.y
            {
                return None;
            }
            Some(FrontTrace {
                id,
                points: cord_world(a, dir_a, b, dir_b, slack).map(|p| camera.screen(p)),
            })
        })
    }

    pub(crate) fn cross_paths(&self, face: View) -> impl Iterator<Item = CrossTrace> + '_ {
        self.cross_paths_for(face, self.camera_for(face))
    }

    pub(super) fn cross_paths_for<'a>(
        &'a self,
        face: View,
        camera: &'a Camera,
    ) -> impl Iterator<Item = CrossTrace> + 'a {
        let bounds = viewport_bounds(camera);
        self.doc.cables.iter().filter_map(move |(&id, cable)| {
            if !cable.is_cross_face() || !self.connection_unfolded((cable.a.unit, cable.b.unit)) {
                return None;
            }
            let starts_at_a = cable.a.is_front() == (face == View::Front);
            let end = if starts_at_a { &cable.a } else { &cable.b };
            if self.hidden_in(end.unit, face) {
                return None;
            }
            let (at, direction) = self.layout_for(face).terminal(end);
            let points = cord_world(
                at,
                direction,
                at + direction * CROSS_STUB,
                p(0., 0.),
                self.preferences.cable_slack,
            )
            .map(|p| camera.screen(p));
            points
                .windows(2)
                .any(|line| bounds.intersects_segment(line[0], line[1]))
                .then_some(CrossTrace {
                    id,
                    points,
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
fn slack_changes_sag_without_moving_anchors_or_facing_tangents() {
    let a = p(10., 50.);
    let b = p(110., 50.);
    let paths = [0, 50, 100].map(|slack| cord_world(a, p(1., 0.), b, p(-1., 0.), slack));
    for path in &paths {
        assert_eq!((path[0], path[SAMPLES - 1]), (a, b));
        assert!(path[1].x > a.x && path[SAMPLES - 2].x < b.x);
    }
    let middle = paths.map(|path| path[SAMPLES / 2].y);
    assert_eq!(middle, [50., 64., 78.]);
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
