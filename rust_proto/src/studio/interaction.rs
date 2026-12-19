use super::*;
use std::collections::BTreeSet;
use wirebay::selection_mode::SelectionMode;

pub fn in_view(cam: Camera, point: (i32, i32)) -> bool {
    layout::contains(cam.viewport, point)
}

pub fn unit_rects(project: &Project) -> Vec<(UnitId, Rect)> {
    layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
        .collect()
}

pub fn placement_conflicts(
    project: &Project,
    proposed: &wirebay::document::project::ProjectLayout,
    moving_rack: Option<u32>,
    lifted: &[(UnitId, Rect)],
    destination: Option<u32>,
) -> bool {
    let old_racks = layout::racks(project);
    let old_free = layout::free(project);
    let new_racks = layout::racks_in(project, proposed);
    let grew_into = |old: Rect, new: Rect, obstacle: Rect| {
        let overlap = |rect: Rect| {
            let r = rect.intersection(obstacle);
            i64::from(r.w.max(0)) * i64::from(r.h.max(0))
        };
        overlap(new) > overlap(old)
    };
    if let Some(id) = moving_rack.or(destination) {
        let old = old_racks.iter().find(|rack| rack.id == id).unwrap().rect;
        let new = new_racks.iter().find(|rack| rack.id == id).unwrap().rect;
        return old_racks
            .iter()
            .filter(|rack| rack.id != id)
            .any(|rack| grew_into(old, new, rack.rect))
            || old_free
                .iter()
                .filter(|(unit, _)| !lifted.iter().any(|(id, _)| id == unit))
                .any(|(_, rect)| grew_into(old, new, *rect));
    }
    if lifted.is_empty() {
        return false;
    }
    let new_free = layout::free_in(&project.document, proposed);
    lifted.iter().any(|(unit, _)| {
        let Some(&(_, new)) = new_free.iter().find(|(id, _)| id == unit) else {
            return true;
        };
        let old = old_free
            .iter()
            .find(|(id, _)| id == unit)
            .map(|(_, rect)| *rect)
            .unwrap_or(Rect { w: 0, h: 0, ..new });
        new_racks.iter().any(|rack| grew_into(old, new, rack.rect))
            || old_free
                .iter()
                .filter(|(id, _)| !lifted.iter().any(|(moving, _)| moving == id))
                .any(|(_, rect)| grew_into(old, new, *rect))
    })
}

pub fn select_units(
    project: &Project,
    cam: Camera,
    start: (i32, i32),
    end: (i32, i32),
    previous: &BTreeSet<UnitId>,
    mode: SelectionMode,
) -> BTreeSet<UnitId> {
    let selection = drag_rect(start, end).intersection(cam.viewport);
    let hits = layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
        .filter(|(_, row)| cam.rect(*row).intersection(selection).visible())
        .map(|(id, _)| id)
        .collect();
    mode.combine(previous.clone(), hits)
}

pub fn port_hit(project: &Project, cam: Camera, point: (i32, i32), side: Side) -> Option<End> {
    let (unit, row) = unit_at(project, cam, point)?;
    let world = cam.world(point);
    let mut found = None;
    ports(&project.document, unit, row, side, |socket, (x, y)| {
        if world.0.abs_diff(x) <= 7 && world.1.abs_diff(y) <= 7 {
            found = Some(End::new(unit, &socket.id));
        }
    });
    found
}

pub fn bay_hit(
    project: &Project,
    cam: Camera,
    point: (i32, i32),
    side: Side,
) -> Option<(UnitId, usize, &'static str)> {
    let (id, row) = unit_at(project, cam, point)?;
    let count = project.document.patch_pairs(id);
    if count == 0 {
        return None;
    }
    let (slot, kind) = patchbay::hit_cell(patchbay::Geometry::in_panel(row, count), cam, point)?;
    Some((id, patchbay::number(side, slot, count), kind))
}

pub fn empty_canvas(project: &Project, cam: Camera, point: (i32, i32)) -> bool {
    if point.0 < cam.viewport.x
        || point.0 >= cam.viewport.x + cam.viewport.w
        || point.1 < cam.viewport.y
        || point.1 >= cam.viewport.y + cam.viewport.h
    {
        return false;
    }
    let world = layout::world_point(cam, point);
    !layout::racks(project)
        .iter()
        .any(|rack| layout::contains(rack.rect, world))
        && !layout::free(project)
            .iter()
            .any(|(_, rect)| layout::contains(*rect, world))
}

fn scene_rects(project: &Project) -> impl Iterator<Item = Rect> {
    layout::racks(project)
        .into_iter()
        .map(|rack| rack.rect)
        .chain(layout::free(project).into_iter().map(|(_, rect)| rect))
}

pub fn initial_camera(project: &Project, viewport: Rect) -> Camera {
    let anchor = scene_rects(project).min_by_key(|r| (r.y, r.x));
    let (x, y) = anchor.map_or((0, 0), |r| (r.x - 15, r.y - 15));
    Camera {
        x: x.into(),
        y: y.into(),
        zoom: 1.0,
        viewport,
    }
}

pub fn fit(project: &Project, viewport: Rect) -> Camera {
    let (x, y, right, bottom) = scene_rects(project)
        .map(|r| (r.x, r.y, r.x + r.w, r.y + r.h))
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
        .unwrap_or((0, 0, 720, 500));
    let zoom = (f64::from(viewport.w) / (f64::from(right) - f64::from(x) + 30.))
        .min(f64::from(viewport.h) / (f64::from(bottom) - f64::from(y) + 30.))
        .min(1.0);
    Camera {
        x: f64::from(x) - 15.,
        y: f64::from(y) - 15.,
        zoom,
        viewport,
    }
}

pub fn focus(project: &Project, viewport: Rect, index: usize) -> Option<Camera> {
    let rect = layout::racks(project).get(index)?.rect;
    Some(Camera {
        x: (rect.x - 15) as f64,
        y: (rect.y - 15) as f64,
        zoom: 1.0,
        viewport,
    })
}

pub fn hit(project: &Project, cam: Camera, point: (i32, i32)) -> Option<UnitId> {
    unit_at(project, cam, point).map(|(id, _)| id)
}

fn unit_at(project: &Project, cam: Camera, point: (i32, i32)) -> Option<(UnitId, Rect)> {
    if !in_view(cam, point) {
        return None;
    }
    let world = cam.world(point);
    layout::free(project)
        .into_iter()
        .rev()
        .find(|(_, row)| row.contains(world))
        .or_else(|| {
            let rack = layout::racks(project)
                .into_iter()
                .rev()
                .find(|rack| rack.rect.contains(world))?;
            rack.members
                .into_iter()
                .find(|(_, row)| row.contains(world))
        })
}

pub fn rack_header(project: &Project, cam: Camera, point: (i32, i32)) -> Option<u32> {
    if !layout::contains(cam.viewport, point) {
        return None;
    }
    let world = layout::world_point(cam, point);
    project
        .layout
        .frames
        .iter()
        .filter(|(_, frame)| frame.rack.is_some())
        .zip(layout::racks(project))
        .find(|((_, frame), rack)| {
            !frame.locked
                && layout::contains(
                    Rect {
                        h: HEADER,
                        ..rack.rect
                    },
                    world,
                )
        })
        .map(|((&id, _), _)| id)
}

pub fn rack_at(project: &Project, cam: Camera, point: (i32, i32)) -> Option<u32> {
    if !layout::contains(cam.viewport, point) {
        return None;
    }
    let world = layout::world_point(cam, point);
    layout::racks(project)
        .into_iter()
        .rev()
        .find(|rack| layout::contains(rack.rect, world))
        .map(|rack| rack.id)
}

pub fn world_point(cam: Camera, point: (i32, i32)) -> (i32, i32) {
    layout::world_point(cam, point)
}

#[cfg(test)]
pub fn unit_rect(project: &Project, unit: UnitId) -> Option<Rect> {
    layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
        .find(|(id, _)| *id == unit)
        .map(|(_, rect)| rect)
}

pub fn insert_before(
    project: &Project,
    rack_id: u32,
    frame: &wirebay::document::project::StudioFrame,
    world: (i32, i32),
) -> Option<UnitId> {
    let rack = layout::rack(project, rack_id, frame)?;
    let panels = rack.members.iter().map(|(_, rect)| {
        (
            f64::from(rect.x),
            f64::from(rect.y),
            f64::from(rect.w),
            f64::from(rect.h),
        )
    });
    let index = wirebay::rack_geometry::insertion(panels, (world.0.into(), world.1.into()))?;
    Some(rack.members[index].0)
}
