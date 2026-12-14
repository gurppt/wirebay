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
    if cam.zoom < 0.75
        || point.0 < cam.viewport.x
        || point.0 >= cam.viewport.x + cam.viewport.w
        || point.1 < cam.viewport.y
        || point.1 >= cam.viewport.y + cam.viewport.h
    {
        return None;
    }
    let unit = hit(project, cam, point)?;
    for (id, row) in layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
    {
        if id != unit {
            continue;
        }
        let mut found = None;
        ports(&project.document, unit, row, side, |socket, (x, y)| {
            let (sx, sy) = cam.point(x as f64, y as f64);
            if (point.0 - sx).abs() <= 7 && (point.1 - sy).abs() <= 7 {
                found = Some(End::new(unit, socket.id.clone()));
            }
        });
        return found;
    }
    None
}

pub fn bay_hit(
    project: &Project,
    cam: Camera,
    point: (i32, i32),
    side: Side,
) -> Option<(UnitId, usize, &'static str)> {
    let id = hit(project, cam, point)?;
    if !project.document.is_bay(id) {
        return None;
    }
    let row = layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
        .find(|(unit, _)| *unit == id)?
        .1;
    let bay = patchbay::Bay::from_project(project, id, side)?;
    let (pair, kind) = bay.hit(layout::bay_camera(cam, row, bay.pairs.len()), point)?;
    Some((id, pair, kind))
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

pub fn fit(project: &Project, viewport: Rect) -> Camera {
    let mut bounds: Option<Rect> = None;
    for r in layout::racks(project)
        .iter()
        .map(|rack| rack.rect)
        .chain(layout::free(project).iter().map(|(_, rect)| *rect))
    {
        bounds = Some(if let Some(old) = bounds {
            let x = old.x.min(r.x);
            let y = old.y.min(r.y);
            let right = (old.x + old.w).max(r.x + r.w);
            let bottom = (old.y + old.h).max(r.y + r.h);
            Rect {
                x,
                y,
                w: right - x,
                h: bottom - y,
            }
        } else {
            r
        });
    }
    let b = bounds.unwrap_or(Rect {
        x: 0,
        y: 0,
        w: 720,
        h: 500,
    });
    let zoom = (viewport.w as f64 / (b.w + 30) as f64)
        .min(viewport.h as f64 / (b.h + 30) as f64)
        .min(1.0);
    Camera {
        x: (b.x - 15) as f64,
        y: (b.y - 15) as f64,
        zoom,
        viewport,
    }
}

pub fn focus(project: &Project, viewport: Rect, index: usize) -> Option<Camera> {
    let rect = layout::racks(project).get(index)?.rect;
    let zoom = (viewport.w as f64 / (rect.w + 30) as f64)
        .min(viewport.h as f64 / (rect.h + 30) as f64)
        .min(1.0);
    Some(Camera {
        x: (rect.x - 15) as f64,
        y: (rect.y - 15) as f64,
        zoom,
        viewport,
    })
}

pub fn hit(project: &Project, cam: Camera, point: (i32, i32)) -> Option<UnitId> {
    if point.0 < cam.viewport.x
        || point.0 >= cam.viewport.x + cam.viewport.w
        || point.1 < cam.viewport.y
        || point.1 >= cam.viewport.y + cam.viewport.h
    {
        return None;
    }
    let world = layout::world_point(cam, point);
    layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
        .find(|(_, rect)| layout::contains(*rect, world))
        .map(|(id, _)| id)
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
