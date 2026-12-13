use super::*;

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
    project
        .layout
        .frames
        .iter()
        .filter(|(_, frame)| frame.rack.is_some())
        .zip(layout::racks(project))
        .find(|((_, frame), rack)| !frame.locked && layout::contains(rack.rect, world))
        .map(|((&id, _), _)| id)
}

pub fn world_point(cam: Camera, point: (i32, i32)) -> (i32, i32) {
    layout::world_point(cam, point)
}

pub fn unit_rect(project: &Project, unit: UnitId) -> Option<Rect> {
    layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
        .find(|(id, _)| *id == unit)
        .map(|(_, rect)| rect)
}

pub fn insert_before(project: &Project, rack_id: u32, world: (i32, i32)) -> Option<UnitId> {
    let ids = project
        .layout
        .frames
        .iter()
        .filter(|(_, frame)| frame.rack.is_some());
    ids.zip(layout::racks(project))
        .find(|((&id, _), _)| id == rack_id)
        .and_then(|(_, rack)| {
            rack.members
                .into_iter()
                .find(|(_, rect)| world.1 < rect.y + rect.h / 2)
                .map(|(id, _)| id)
        })
}
