//! Physical world geometry shared by studio rendering and hit-testing.
//! Slot widths and rack flow follow Wirebay 1's `App::shelves` rules.
use crate::paint::{Camera, Rect};
use wirebay::{document::project::Project, instance::UnitId};

const RACK_WIDTH: i32 = 720;
const HEADER: i32 = 36;
const PAD: i32 = 12;
const GAP: i32 = 12;

pub(super) struct Rack {
    pub rect: Rect,
    pub name: String,
    pub members: Vec<(UnitId, Rect)>,
}

fn slots(project: &Project, unit: UnitId) -> i32 {
    let doc = &project.document;
    let key = doc
        .instance(unit)
        .map(|instance| instance.library_key.as_str())
        .unwrap_or("");
    match key {
        "PRE73" => 6,
        "MICROVERB" | "generic-sink-monitor" => 4,
        key if key.starts_with("pedal-") => 3,
        key if key.starts_with("di-")
            || key.starts_with("source-")
            || doc.instrument(unit).is_some() =>
        {
            4
        }
        _ => 12,
    }
}

fn module_height(project: &Project, unit: UnitId) -> i32 {
    if project.document.is_bay(unit) {
        170
    } else {
        72
    }
}

pub(super) fn racks(project: &Project) -> Vec<Rack> {
    project
        .layout
        .frames
        .values()
        .filter_map(|frame| {
            let rack = frame.rack.as_ref()?;
            let width = rack.order.iter().fold(RACK_WIDTH, |width, &id| {
                width.max(project.document.patch_pairs(id) as i32 * 24 + 16)
            });
            let edge = |slot: i32| (f64::from(slot * (width + GAP)) / 12.).round() as i32;
            let (mut slot, mut y, mut tallest) = (0, HEADER, 0);
            let mut members = Vec::with_capacity(rack.order.len());
            for &id in &rack.order {
                let span = slots(project, id);
                if slot + span > 12 {
                    y += tallest + GAP;
                    slot = 0;
                    tallest = 0;
                }
                let row = Rect {
                    x: rack.origin[0] + PAD + edge(slot),
                    y: rack.origin[1] + y,
                    w: edge(slot + span) - edge(slot) - GAP,
                    h: module_height(project, id),
                };
                tallest = tallest.max(row.h);
                members.push((id, row));
                slot += span;
            }
            Some(Rack {
                rect: Rect {
                    x: rack.origin[0],
                    y: rack.origin[1],
                    w: width + 2 * PAD,
                    h: (y + tallest + PAD).max(100),
                },
                name: frame.name.clone(),
                members,
            })
        })
        .collect()
}

pub(super) fn free(project: &Project) -> Vec<(UnitId, Rect)> {
    let members: std::collections::BTreeSet<_> = project
        .layout
        .frames
        .values()
        .flat_map(|frame| frame.members.iter().copied())
        .collect();
    project
        .document
        .units()
        .filter(|id| !members.contains(id))
        .filter_map(|id| {
            let p = project.layout.rear.get(&id)?.position;
            Some((
                id,
                Rect {
                    x: p[0].round() as i32,
                    y: p[1].round() as i32,
                    w: RACK_WIDTH,
                    h: module_height(project, id),
                },
            ))
        })
        .collect()
}

/// Reuse the full 24-pair renderer at a stable local scale inside a rack slot.
pub(super) fn bay_camera(cam: Camera, rect: Rect, count: usize) -> Camera {
    let scale = ((rect.w - 8) as f64 / (crate::patchbay::CELL * count as i32 + 10) as f64)
        .min((rect.h - 4) as f64 / (crate::patchbay::HEIGHT + 44) as f64);
    Camera {
        x: (crate::patchbay::X - 5) as f64 + (cam.x - rect.x as f64) / scale,
        y: (crate::patchbay::Y - 36) as f64 + (cam.y - rect.y as f64) / scale,
        zoom: cam.zoom * scale,
        viewport: cam.viewport,
    }
}

pub(super) fn world_point(cam: Camera, point: (i32, i32)) -> (i32, i32) {
    (
        ((point.0 - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32,
        ((point.1 - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32,
    )
}

pub(super) fn contains(rect: Rect, point: (i32, i32)) -> bool {
    point.0 >= rect.x && point.0 < rect.x + rect.w && point.1 >= rect.y && point.1 < rect.y + rect.h
}
