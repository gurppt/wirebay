//! Curves for expanded Rear relations. Routing guides are retained in the file
//! for compatibility with older releases; they are not inputs to these curves.
use super::{cords, rear::segment_distance, App, Drag, Selection, View};
use crate::{
    layout::{p, P},
    selection::Rect,
};
use std::{
    collections::{hash_map::DefaultHasher, BTreeSet},
    hash::{Hash, Hasher},
    rc::Rc,
};
use wirebay::document::project::{RouteDrawing, RouteKey};

#[derive(Default)]
pub(crate) struct RearGeometry {
    pub paths: Vec<RearTrace>,
}

pub(crate) struct RearTrace {
    pub id: u32,
    pub ret: bool,
    pub points: [P; cords::SAMPLES],
}

impl RearTrace {
    pub fn key(&self) -> RouteKey {
        (self.id, self.ret)
    }

    pub fn distance(&self, at: P) -> f64 {
        self.points
            .windows(2)
            .map(|pair| segment_distance(at, pair[0], pair[1]))
            .fold(f64::INFINITY, f64::min)
    }
}

impl App {
    pub(crate) fn invalidate_rear_paths(&mut self) {
        self.rear_geometry_cache.get_mut().take();
    }

    pub(crate) fn rear_geometry(&self) -> Rc<RearGeometry> {
        if self.unfolded.is_empty() {
            return Rc::default();
        }
        let camera = *self.camera_for(View::Rear);
        let area = camera.viewport;
        let mut hash = DefaultHasher::new();
        self.unfolded.hash(&mut hash);
        for (&id, block) in &self.layout.blocks {
            id.hash(&mut hash);
            self.folded_owner(id).hash(&mut hash);
            block.horizontal.hash(&mut hash);
            for coord in [block.pos.x, block.pos.y, block.size.x, block.size.y] {
                coord.to_bits().hash(&mut hash);
            }
        }
        self.ribbon_transition
            .as_ref()
            .filter(|transition| transition.releasing)
            .map(|transition| transition.id)
            .hash(&mut hash);
        [area.x, area.y, area.width, area.height].hash(&mut hash);
        [camera.origin.x, camera.origin.y, camera.zoom]
            .map(f64::to_bits)
            .hash(&mut hash);
        let stamp = hash.finish();
        if let Some((_, paths)) = self
            .rear_geometry_cache
            .borrow()
            .as_ref()
            .filter(|(cached, _)| *cached == stamp)
        {
            return Rc::clone(paths);
        }

        let bounds = Rect {
            a: p(area.x.into(), area.y.into()),
            b: p(area.right().into(), area.bottom().into()),
        };
        let covered: BTreeSet<_> = self
            .ribbons()
            .flat_map(|ribbon| ribbon.branches.into_iter().map(|(id, _, _)| id))
            .collect();
        let mut paths = Vec::new();
        for (&(left, right), ids) in &self.rear_links {
            if !self.unfolded.contains(&left) && !self.unfolded.contains(&right) {
                continue;
            }
            if self.folded_owner(left).is_some() || self.folded_owner(right).is_some() {
                continue;
            }
            for &id in ids {
                if covered.contains(&id) {
                    continue;
                }
                let cable = &self.doc.cables[&id];
                for (ret, to) in std::iter::once((false, &cable.b))
                    .chain(cable.third_end().map(|end| (true, end)))
                {
                    if (left, right) != (cable.a.unit.min(to.unit), cable.a.unit.max(to.unit)) {
                        continue;
                    }
                    let (a, out) = self.layout.terminal(&cable.a);
                    let (b, into) = self.layout.terminal(to);
                    let points = cords::curve(camera.screen(a), out, camera.screen(b), into);
                    if points
                        .windows(2)
                        .any(|line| bounds.intersects_segment(line[0], line[1]))
                    {
                        paths.push(RearTrace { id, ret, points });
                    }
                }
            }
        }
        let geometry = Rc::new(RearGeometry { paths });
        self.rear_geometry_cache
            .replace(Some((stamp, Rc::clone(&geometry))));
        geometry
    }

    pub(crate) fn label_fraction(&self, path: &RearTrace) -> f64 {
        self.route_draft(path.key())
            .or_else(|| self.routes.get(&path.key()))
            .and_then(|route| route.label)
            .unwrap_or(0.55)
    }

    pub(crate) fn route_draft(&self, key: RouteKey) -> Option<&RouteDrawing> {
        match &self.drag {
            Some(Drag::CableLabel { key: active, draft }) if *active == key => Some(draft),
            _ => None,
        }
    }

    pub(super) fn gesture_on_drawing(&mut self, at: P, extend: bool) -> bool {
        let Selection::Cable(id) = self.sel else {
            return false;
        };
        if self.view != View::Rear || extend {
            return false;
        }
        let geometry = self.rear_geometry();
        for path in geometry.paths.iter().filter(|path| path.id == id) {
            let (_, run) = cords::on_path(&path.points, 0., false);
            let (mark, _) = cords::on_path(&path.points, run * self.label_fraction(path), false);
            if (mark.x - at.x).abs() < 15. && (mark.y - at.y).abs() < 8. {
                let key = path.key();
                let draft = self.routes.get(&key).cloned().unwrap_or_default();
                self.drag = Some(Drag::CableLabel { key, draft });
                return true;
            }
        }
        false
    }
}

pub(super) fn path_fraction(path: &[P], at: P) -> f64 {
    let (mut closest, mut nearest, mut total) = (f64::INFINITY, 0., 0.);
    for pair in path.windows(2) {
        let delta = pair[1] - pair[0];
        let length = delta.x.hypot(delta.y);
        if length == 0. {
            continue;
        }
        let point = at - pair[0];
        let fraction = ((point.x * delta.x + point.y * delta.y) / (length * length)).clamp(0., 1.);
        let away = point - delta * fraction;
        let distance = away.x * away.x + away.y * away.y;
        if distance < closest {
            closest = distance;
            nearest = total + fraction * length;
        }
        total += length;
    }
    if total > 0. {
        (nearest / total).clamp(0.05, 0.95)
    } else {
        0.5
    }
}

#[test]
fn rear_curve_ignores_legacy_guides_but_project_preserves_them() {
    use crate::document::{project::Project, Document, End};
    let mut doc = Document::empty();
    let left = doc.install_patchbay(4).unwrap();
    let right = doc.install_patchbay(4).unwrap();
    let from = End::new(left, "rear-top-1");
    let to = End::new(right, "rear-bottom-1");
    let id = doc.connect(from.clone(), to.clone()).unwrap();
    let mut app = App::with_document(1024, 600, doc);
    app.overview();
    app.toggle_relation((left, right));
    let points = app.rear_geometry().paths[0].points;
    assert_eq!(points[0], app.camera.screen(app.layout.anchor(&from)));
    assert_eq!(
        points[cords::SAMPLES - 1],
        app.camera.screen(app.layout.anchor(&to))
    );
    let key = (id, false);
    let drawing = RouteDrawing {
        guides: vec![([300., 200.], true)],
        label: Some(0.7),
    };
    app.edit_drawing(key, Some(drawing.clone()));
    assert_eq!(app.rear_geometry().paths[0].points, points);
    let file = std::env::temp_dir().join(format!(
        "wirebay-rear-curves-{}.wirebay.json",
        std::process::id()
    ));
    app.project().save(&file, false).unwrap();
    let saved = Project::load(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(saved.layout.routes[&key], drawing);
    assert_eq!(saved.document.cables, app.doc.cables);
    app.sel = Selection::Cable(id);
    app.delete();
    assert!(!app.routes.contains_key(&key));
    app.undo(false);
    assert_eq!(app.routes[&key], drawing);
}
