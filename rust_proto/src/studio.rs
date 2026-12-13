//! Studio canvas. Rack members use their effective shelf positions, not raw rear positions.
mod layout;
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Face, Frame, Rect},
    patchbay::{self, Side},
    scene::Palette,
};
use wirebay::{
    document::{project::Project, Cable, Document, End, Socket},
    instance::UnitId,
};

const HEADER: i32 = 36;

// One geometry for drawing and hit-testing; the socket ID is never inferred
// from its visible text. Dense patchbay and module sockets use two rows.
fn ports(
    doc: &Document,
    unit: UnitId,
    row: Rect,
    side: Side,
    mut visit: impl FnMut(&Socket, (i32, i32)),
) {
    let Some(definition) = doc.device(unit) else {
        return;
    };
    if doc.is_bay(unit) {
        let pairs = doc.patch_pairs(unit);
        let scale = ((row.w - 8) as f64 / (patchbay::CELL * pairs as i32 + 10) as f64)
            .min((row.h - 4) as f64 / (patchbay::HEIGHT + 44) as f64);
        for socket in &definition.sockets {
            let prefix = if side == Side::Rear { "rear" } else { "front" };
            let (top, number) = if let Some(n) = socket.id.strip_prefix(&format!("{prefix}-top-")) {
                (true, n.parse::<usize>().ok())
            } else if let Some(n) = socket.id.strip_prefix(&format!("{prefix}-bottom-")) {
                (false, n.parse::<usize>().ok())
            } else {
                continue;
            };
            let Some(number) = number.filter(|&n| n > 0 && n <= pairs) else {
                continue;
            };
            let slot = if side == Side::Rear {
                pairs - number
            } else {
                number - 1
            };
            let x = row.x
                + ((patchbay::CELL * slot as i32 + patchbay::CELL / 2 + 5) as f64 * scale).round()
                    as i32;
            let y = row.y + ((if top { 97 } else { 193 }) as f64 * scale).round() as i32;
            visit(socket, (x, y));
        }
    } else {
        let sockets: Vec<_> = definition
            .sockets
            .iter()
            .filter(|s| {
                if side == Side::Rear {
                    !s.id.starts_with("front-")
                } else {
                    s.id.starts_with("front-")
                }
            })
            .collect();
        let columns = sockets.len().min(((row.w - 32) / 22).max(1) as usize);
        for (index, socket) in sockets.iter().enumerate() {
            let x = row.x
                + 22
                + (index % columns.max(1)) as i32 * (row.w - 44)
                    / columns.saturating_sub(1).max(1) as i32;
            visit(
                socket,
                (
                    x,
                    row.y
                        + if sockets.len() <= columns {
                            38
                        } else if index < columns {
                            32
                        } else {
                            47
                        },
                ),
            );
        }
    }
}

mod cable;
use cable::anchor;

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

#[allow(clippy::too_many_arguments)] // Scene, projection and input state are independent.
pub fn draw(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    project: &Project,
    selected: Option<&End>,
    drag: Option<(&End, (i32, i32))>,
    side: Side,
) {
    f.clip(cam.viewport);
    f.rect(cam.viewport, pal.canvas);
    let cabled = (cam.zoom >= 0.75).then(|| project.document.cabled_ports());
    // Draw physical links behind panels; the selected cable remains distinct.
    let selected_id = selected.and_then(|end| project.document.attached(end));
    for (&id, cable_data) in &project.document.cables {
        if Some(id) != selected_id {
            cable::draw(f, cam, pal, project, (id, cable_data), false, side);
        }
    }
    if let Some(id) = selected_id {
        if let Some(cable_data) = project.document.cables.get(&id) {
            cable::draw(f, cam, pal, project, (id, cable_data), true, side);
        }
    }
    for rack in layout::racks(project) {
        let outer = rack.rect;
        if !cam.visible(outer) {
            continue;
        }
        atlas.frame(f, cam, "frame.window", outer, Some(pal.panel));
        p::rect_world(
            f,
            cam,
            Rect {
                x: outer.x + 3,
                y: outer.y + 3,
                w: outer.w - 6,
                h: HEADER - 7,
            },
            pal.chrome,
        );
        if cam.zoom >= 0.8 {
            p::text(
                f,
                cam,
                (outer.x + 10, outer.y + 7),
                &rack.name,
                Face::Title,
                outer.w - 20,
                pal.text,
            );
        } else {
            let header = cam.rect(Rect {
                x: outer.x,
                y: outer.y,
                w: outer.w,
                h: HEADER,
            });
            p::screen_text(
                f,
                header.x + 5,
                header.y + 2,
                &rack.name,
                Face::Body,
                header.w - 10,
                pal.text,
            );
        }
        for (id, row) in rack.members {
            if !cam.visible(row) {
                continue;
            }
            let bay = project.document.is_bay(id);
            if bay {
                if let Some(bay) = patchbay::Bay::from_project(project, id, side) {
                    patchbay::draw(
                        f,
                        layout::bay_camera(cam, row, bay.pairs.len()),
                        pal,
                        atlas,
                        &bay,
                        None,
                    );
                }
                continue;
            }
            atlas.frame(
                f,
                cam,
                "button.normal",
                row,
                Some(if bay { 0x274b57 } else { 0x2d3f48 }),
            );
            if bay {
                p::rect_world(
                    f,
                    cam,
                    Rect {
                        x: row.x + 6,
                        y: row.y + 6,
                        w: 12,
                        h: row.h - 12,
                    },
                    pal.accent,
                );
            }
            let name = format!(
                "{}  {}",
                project.document.alias(id),
                project.document.name(id)
            );
            if cam.zoom >= 0.8 {
                p::text(
                    f,
                    cam,
                    (row.x + 20, row.y + 10),
                    &name,
                    Face::Body,
                    row.w - 32,
                    pal.text,
                );
            } else {
                let screen = cam.rect(row);
                if screen.h >= 13 {
                    p::screen_text(
                        f,
                        screen.x + 8,
                        screen.y + 1,
                        &name,
                        Face::Body,
                        screen.w - 11,
                        pal.text,
                    );
                }
            }
            if let Some(cabled) = &cabled {
                ports(&project.document, id, row, side, |socket, (x, y)| {
                    if !cam.visible(Rect {
                        x: x - 8,
                        y: y - 8,
                        w: 16,
                        h: 16,
                    }) {
                        return;
                    }
                    atlas.sprite_at_pivot(f, cam, "port.trs", x, y);
                    let end = End::new(id, socket.id.clone());
                    if cabled.occupied(&end) {
                        p::rect_world(
                            f,
                            cam,
                            Rect {
                                x: x + 5,
                                y: y - 6,
                                w: 3,
                                h: 3,
                            },
                            pal.accent,
                        );
                    }
                    if selected_id.is_some() && cabled.attached(&end) == selected_id {
                        atlas.sprite_at_pivot(f, cam, "plug.trs", x, y);
                    }
                    if selected == Some(&end) {
                        p::rect_world(
                            f,
                            cam,
                            Rect {
                                x: x - 8,
                                y: y - 9,
                                w: 16,
                                h: 2,
                            },
                            pal.accent,
                        );
                    }
                });
            }
        }
    }
    for (id, row) in layout::free(project) {
        if !cam.visible(row) {
            continue;
        }
        if project.document.is_bay(id) {
            if let Some(bay) = patchbay::Bay::from_project(project, id, side) {
                patchbay::draw(
                    f,
                    layout::bay_camera(cam, row, bay.pairs.len()),
                    pal,
                    atlas,
                    &bay,
                    None,
                );
            }
        } else {
            atlas.frame(f, cam, "button.normal", row, Some(0x2d3f48));
            let name = format!(
                "{}  {}",
                project.document.alias(id),
                project.document.name(id)
            );
            p::text(
                f,
                cam,
                (row.x + 12, row.y + 7),
                &name,
                Face::Body,
                row.w - 24,
                pal.text,
            );
            if let Some(cabled) = &cabled {
                ports(&project.document, id, row, side, |socket, (x, y)| {
                    if cam.visible(Rect {
                        x: x - 8,
                        y: y - 8,
                        w: 16,
                        h: 16,
                    }) {
                        atlas.sprite_at_pivot(f, cam, "port.trs", x, y);
                        let end = End::new(id, socket.id.clone());
                        if cabled.occupied(&end) {
                            p::rect_world(
                                f,
                                cam,
                                Rect {
                                    x: x + 5,
                                    y: y - 6,
                                    w: 3,
                                    h: 3,
                                },
                                pal.accent,
                            );
                        }
                    }
                });
            }
        }
    }
    if let Some((from, pointer)) = drag {
        if let Some(start) = anchor(project, from, side) {
            let to = port_hit(project, cam, pointer, side);
            let valid = to
                .as_ref()
                .is_some_and(|to| project.document.validate_drop(from, to).is_ok());
            let x = ((pointer.0 - cam.viewport.x) as f64 / cam.zoom + cam.x) as i32;
            let y = ((pointer.1 - cam.viewport.y) as f64 / cam.zoom + cam.y) as i32;
            let center = (start.0 + x) / 2;
            p::curve(
                f,
                cam,
                [start, (center, start.1 + 32), (center, y + 32), (x, y)],
                2,
                if valid { pal.accent } else { pal.muted },
                pal.text,
            );
        }
    }
}

#[cfg(test)]
mod tests;
