//! Physical world geometry shared by studio rendering and hit-testing.
//! Slot widths and rack flow follow Wirebay 1's `App::shelves` rules.
use crate::paint::{Camera, Rect};
use wirebay::{
    document::{
        project::{Project, ProjectLayout, StudioFrame},
        Document,
    },
    instance::UnitId,
};

const RACK_WIDTH: i32 = 720;
pub(super) const HEADER: i32 = 36;
const PAD: i32 = 12;
const GAP: i32 = 12;

/// Project placement coordinates come from the original, smaller panels.
/// Give their anchors more room in this presentation without migrating projects.
pub const PLACEMENT_SCALE: f64 = 2.;

pub(super) struct Rack {
    pub id: u32,
    pub rect: Rect,
    pub name: String,
    pub members: Vec<(UnitId, Rect)>,
}

fn module_height(document: &Document, unit: UnitId, width: i32) -> i32 {
    if document.patch_pairs(unit) > 0 {
        crate::patchbay::HEIGHT
    } else {
        super::module::height(document, unit, width)
    }
}

fn bay_width(document: &Document, unit: UnitId) -> i32 {
    crate::patchbay::Geometry::width(document.patch_pairs(unit))
}

pub fn place_new(
    project: &mut Project,
    cam: &mut Camera,
    unit: UnitId,
    horizontal: bool,
    color: Option<usize>,
) {
    let doc = &project.document;
    let width = RACK_WIDTH.max(bay_width(doc, unit));
    let height = module_height(doc, unit, width);
    let occupied: Vec<_> = racks(project)
        .into_iter()
        .map(|rack| rack.rect)
        .chain(free(project).into_iter().map(|(_, rect)| rect))
        .collect();
    let view = cam.viewport;
    let (x, y) = cam.world((view.x + 16, view.y + 16));
    let (right, bottom) = cam.world((view.x + view.w - 16, view.y + view.h - 16));
    let (target_x, target_y) = cam.world((view.x + view.w / 2, view.y + view.h / 2));
    let fits = |[x, y]: [f64; 2]| {
        let area = Rect {
            x: x as i32 - GAP,
            y: y as i32 - GAP,
            w: width + 2 * GAP,
            h: height + 2 * GAP,
        };
        occupied
            .iter()
            .all(|other| !other.intersection(area).visible())
    };
    let (mut anchor, free) = wirebay::rack_geometry::near(
        [x.into(), y.into()],
        [right.into(), bottom.into()],
        [
            f64::from(target_x - width.min(140) / 2),
            f64::from(target_y - 28),
        ],
        [width.into(), height.into()],
        |point| point.map(f64::round),
        fits,
    );
    if !free && !fits(anchor) {
        anchor[0] = f64::from(
            occupied
                .iter()
                .map(|rect| rect.x + rect.w + GAP * 2)
                .max()
                .unwrap_or(x),
        );
    }
    let limit = f64::from(i32::MAX) / 4.;
    let position = anchor.map(|p| (p / PLACEMENT_SCALE).clamp(-limit, limit));
    project.layout.rear.insert(
        unit,
        wirebay::document::project::Placement {
            position,
            horizontal,
            color,
        },
    );
    if doc.has_front_block(unit) {
        project.layout.front.insert(unit, position);
    }
    if !free || cam.zoom < 0.65 {
        cam.x = position[0] * PLACEMENT_SCALE - 15.;
        cam.y = position[1] * PLACEMENT_SCALE - 15.;
        cam.zoom = 1.;
    }
}

pub(super) fn racks(project: &Project) -> Vec<Rack> {
    racks_in(project, &project.layout)
}

pub(super) fn racks_in(project: &Project, layout: &ProjectLayout) -> Vec<Rack> {
    layout
        .frames
        .iter()
        .filter_map(|(&id, frame)| rack(project, id, frame))
        .collect()
}

pub(super) fn rack(project: &Project, id: u32, frame: &StudioFrame) -> Option<Rack> {
    let rack = frame.rack.as_ref()?;
    let doc = &project.document;
    let width = rack
        .order
        .iter()
        .fold(RACK_WIDTH, |width, &id| width.max(bay_width(doc, id)));
    let [x, y] = rack
        .origin
        .map(|value| (f64::from(value) * PLACEMENT_SCALE) as i32);
    if frame.folded {
        return Some(Rack {
            id,
            rect: Rect {
                x,
                y,
                w: width + 2 * PAD,
                h: 44,
            },
            name: frame.name.clone(),
            members: Vec::new(),
        });
    }
    let edge = |slot: i32| (f64::from(slot * (width + GAP)) / 12.).round() as i32;
    let (mut slot, mut offset_y, mut tallest) = (0, HEADER, 0);
    let mut members = Vec::with_capacity(rack.order.len());
    for &id in &rack.order {
        let span = if doc.is_bay(id) {
            12
        } else {
            i32::from(wirebay::rack_geometry::slots(doc, id))
        };
        if slot + span > 12 {
            offset_y += tallest + GAP;
            slot = 0;
            tallest = 0;
        }
        let w = edge(slot + span) - edge(slot) - GAP;
        let row = Rect {
            x: x + PAD + edge(slot),
            y: y + offset_y,
            w,
            h: module_height(doc, id, w),
        };
        tallest = tallest.max(row.h);
        members.push((id, row));
        slot += span;
    }
    Some(Rack {
        id,
        rect: Rect {
            x,
            y,
            w: width + 2 * PAD,
            h: (offset_y + tallest + PAD).max(100),
        },
        name: frame.name.clone(),
        members,
    })
}

pub(super) fn free(project: &Project) -> Vec<(UnitId, Rect)> {
    free_in(&project.document, &project.layout)
}

pub(super) fn free_in(document: &Document, layout: &ProjectLayout) -> Vec<(UnitId, Rect)> {
    let members: std::collections::BTreeSet<_> = layout
        .frames
        .values()
        .flat_map(|frame| frame.members.iter().copied())
        .collect();
    document
        .units()
        .filter(|id| !members.contains(id))
        .filter_map(|id| {
            let p = layout
                .rear
                .get(&id)?
                .position
                .map(|value| value * PLACEMENT_SCALE);
            let w = RACK_WIDTH.max(bay_width(document, id));
            Some((
                id,
                Rect {
                    x: p[0].round() as i32,
                    y: p[1].round() as i32,
                    w,
                    h: module_height(document, id, w),
                },
            ))
        })
        .collect()
}

pub(super) fn world_point(cam: Camera, point: (i32, i32)) -> (i32, i32) {
    cam.world(point)
}

pub(super) fn contains(rect: Rect, point: (i32, i32)) -> bool {
    rect.contains(point)
}
