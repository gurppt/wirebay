//! Read-only studio navigation using the project's actual rack origin/order.
//! Rack members deliberately do not use their standalone `rear` positions.
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Face, Frame, Rect},
    scene::Palette,
};
use wirebay::{
    document::{project::Project, Document, End, Socket},
    instance::UnitId,
};

const RACK_W: i32 = 620;
const HEADER: i32 = 46;
const ROW: i32 = 60;
const GAP: i32 = 5;

fn rack_rect(origin: [i32; 2], count: usize) -> Rect {
    Rect {
        x: origin[0],
        y: origin[1],
        w: RACK_W,
        h: HEADER + count as i32 * ROW + GAP,
    }
}

fn row_rect(rack: Rect, index: usize) -> Rect {
    Rect {
        x: rack.x + GAP,
        y: rack.y + HEADER + index as i32 * ROW,
        w: rack.w - 2 * GAP,
        h: ROW - GAP,
    }
}

// One geometry for drawing and hit-testing; the socket ID is never inferred
// from its visible text. Dense patchbay and module sockets use two rows.
fn ports(doc: &Document, unit: UnitId, row: Rect, mut visit: impl FnMut(&Socket, (i32, i32))) {
    let Some(definition) = doc.device(unit) else {
        return;
    };
    if doc.is_bay(unit) {
        let pairs = doc.patch_pairs(unit);
        for socket in &definition.sockets {
            let (top, number) = if let Some(n) = socket.id.strip_prefix("rear-top-") {
                (true, n.parse::<usize>().ok())
            } else if let Some(n) = socket.id.strip_prefix("rear-bottom-") {
                (false, n.parse::<usize>().ok())
            } else {
                continue;
            };
            let Some(number) = number.filter(|&n| n > 0 && n <= pairs) else {
                continue;
            };
            let slot = pairs - number; // Rear is mirrored, IDs stay physical.
            let x = row.x + 22 + slot as i32 * (row.w - 44) / pairs.saturating_sub(1).max(1) as i32;
            visit(socket, (x, row.y + if top { 32 } else { 47 }));
        }
    } else {
        let sockets: Vec<_> = definition
            .sockets
            .iter()
            .filter(|s| !s.id.starts_with("front-"))
            .collect();
        let columns = sockets.len().min(24);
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

fn anchor(project: &Project, end: &End) -> Option<(i32, i32)> {
    let doc = &project.document;
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let Some(index) = rack.order.iter().position(|&id| id == end.unit) else {
            continue;
        };
        let row = row_rect(rack_rect(rack.origin, rack.order.len()), index);
        let mut position = None;
        ports(doc, end.unit, row, |socket, point| {
            if socket.id == end.socket {
                position = Some(point);
            }
        });
        return position;
    }
    None
}

fn selected_cable(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    selected: Option<&End>,
) {
    let Some(end) = selected else { return };
    let doc = &project.document;
    let Some(id) = doc.attached(end) else { return };
    let Some(cable) = doc.cables.get(&id) else {
        return;
    };
    let Some(start) = anchor(project, &cable.a) else {
        return;
    };
    let color = pal.cables[cable.color.unwrap_or(0) % pal.cables.len()];
    for other in [Some(&cable.b), cable.third_end()].into_iter().flatten() {
        let Some(finish) = anchor(project, other) else {
            continue;
        };
        let extent = Rect {
            x: start.0.min(finish.0) - 60,
            y: start.1.min(finish.1) - 60,
            w: (start.0 - finish.0).abs() + 120,
            h: (start.1 - finish.1).abs() + 120,
        };
        if !cam.visible(extent) {
            continue;
        }
        let drop = start.1.max(finish.1) + 42;
        p::curve(
            f,
            cam,
            [start, (start.0, drop), (finish.0, drop), finish],
            3,
            color,
            pal.text,
        );
    }
}

pub fn port_hit(project: &Project, cam: Camera, point: (i32, i32)) -> Option<End> {
    if cam.zoom < 0.75
        || point.0 < cam.viewport.x
        || point.0 >= cam.viewport.x + cam.viewport.w
        || point.1 < cam.viewport.y
        || point.1 >= cam.viewport.y + cam.viewport.h
    {
        return None;
    }
    let unit = hit(project, cam, point)?;
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let Some(index) = rack.order.iter().position(|&id| id == unit) else {
            continue;
        };
        let row = row_rect(rack_rect(rack.origin, rack.order.len()), index);
        let mut found = None;
        ports(&project.document, unit, row, |socket, (x, y)| {
            let (sx, sy) = cam.point(x as f64, y as f64);
            if (point.0 - sx).abs() <= 7 && (point.1 - sy).abs() <= 7 {
                found = Some(End::new(unit, socket.id.clone()));
            }
        });
        return found;
    }
    None
}

pub fn empty_canvas(project: &Project, cam: Camera, point: (i32, i32)) -> bool {
    if point.0 < cam.viewport.x
        || point.0 >= cam.viewport.x + cam.viewport.w
        || point.1 < cam.viewport.y
        || point.1 >= cam.viewport.y + cam.viewport.h
    {
        return false;
    }
    let x = ((point.0 - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32;
    let y = ((point.1 - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32;
    !project
        .layout
        .frames
        .values()
        .filter_map(|frame| frame.rack.as_ref())
        .any(|rack| {
            let r = rack_rect(rack.origin, rack.order.len());
            x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
        })
}

pub fn fit(project: &Project, viewport: Rect) -> Camera {
    let mut bounds: Option<Rect> = None;
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let r = rack_rect(rack.origin, rack.order.len());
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
        w: RACK_W,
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
    let rack = project
        .layout
        .frames
        .values()
        .filter_map(|frame| frame.rack.as_ref())
        .nth(index)?;
    let rect = rack_rect(rack.origin, rack.order.len());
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
    let x = ((point.0 - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32;
    let y = ((point.1 - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32;
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let outer = rack_rect(rack.origin, rack.order.len());
        if x < outer.x || x >= outer.x + outer.w || y < outer.y || y >= outer.y + outer.h {
            continue;
        }
        let index = ((y - outer.y - HEADER) / ROW) as usize;
        if y >= outer.y + HEADER
            && rack.order.get(index).is_some_and(|_| {
                let row = row_rect(outer, index);
                x >= row.x && x < row.x + row.w && y >= row.y && y < row.y + row.h
            })
        {
            return rack.order.get(index).copied();
        }
    }
    None
}

pub fn draw(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    project: &Project,
    selected: Option<&End>,
    drag: Option<(&End, (i32, i32))>,
) {
    f.clip(cam.viewport);
    f.rect(cam.viewport, pal.canvas);
    let cabled = (cam.zoom >= 0.75).then(|| project.document.cabled_ports());
    // Keep diagnostic cables behind modules so they cannot cover names.
    selected_cable(f, cam, pal, project, selected);
    let selected_id = selected.and_then(|end| project.document.attached(end));
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let outer = rack_rect(rack.origin, rack.order.len());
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
                &frame.name,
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
                &frame.name,
                Face::Body,
                header.w - 10,
                pal.text,
            );
        }
        for (index, id) in rack.order.iter().copied().enumerate() {
            let row = row_rect(outer, index);
            if !cam.visible(row) {
                continue;
            }
            let bay = project.document.is_bay(id);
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
                ports(&project.document, id, row, |socket, (x, y)| {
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
    if let Some((from, pointer)) = drag {
        if let Some(start) = anchor(project, from) {
            let to = port_hit(project, cam, pointer);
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
mod tests {
    use super::*;
    #[test]
    fn rack_order_avoids_the_identical_raw_member_positions() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let rack = project
            .layout
            .frames
            .values()
            .find_map(|f| f.rack.as_ref())
            .unwrap();
        assert_eq!(
            project.layout.rear[&rack.order[0]].position,
            project.layout.rear[&rack.order[1]].position
        );
        let cam = fit(
            &project,
            Rect {
                x: 142,
                y: 50,
                w: 658,
                h: 530,
            },
        );
        let r = rack_rect(rack.origin, rack.order.len());
        let point = |i| {
            let row = row_rect(r, i);
            (
                cam.viewport.x
                    + ((row.x + row.w / 2) as f64 - cam.x)
                        .mul_add(cam.zoom, 0.)
                        .floor() as i32,
                cam.viewport.y
                    + ((row.y + row.h / 2) as f64 - cam.y)
                        .mul_add(cam.zoom, 0.)
                        .floor() as i32,
            )
        };
        assert_eq!(hit(&project, cam, point(0)), Some(rack.order[0]));
        assert_eq!(hit(&project, cam, point(1)), Some(rack.order[1]));
        let close = focus(&project, cam.viewport, 0).unwrap();
        assert!(close.zoom > cam.zoom);
        assert_eq!(
            hit(
                &project,
                close,
                (
                    close.viewport.x
                        + ((row_rect(r, 1).x + 20) as f64 - close.x).mul_add(close.zoom, 0.) as i32,
                    close.viewport.y
                        + ((row_rect(r, 1).y + 20) as f64 - close.y).mul_add(close.zoom, 0.) as i32,
                )
            ),
            Some(rack.order[1])
        );
    }

    #[test]
    fn socket_hit_uses_rear_physical_id_and_document_cables() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let rack = project
            .layout
            .frames
            .values()
            .find_map(|frame| frame.rack.as_ref())
            .unwrap();
        let unit = rack.order[0];
        let row = row_rect(rack_rect(rack.origin, rack.order.len()), 0);
        let cam = focus(
            &project,
            Rect {
                x: 142,
                y: 50,
                w: 658,
                h: 530,
            },
            0,
        )
        .unwrap();
        let mut endpoints = Vec::new();
        ports(&project.document, unit, row, |socket, point| {
            endpoints.push((socket.id.clone(), point));
        });
        assert_eq!(endpoints.len(), 48); // One face only, not the 96 front+rear sockets.
        let top = endpoints
            .iter()
            .find(|(id, _)| id == "rear-top-24")
            .unwrap();
        let point = cam.point(top.1 .0 as f64, top.1 .1 as f64);
        let found = port_hit(&project, cam, point).unwrap();
        assert_eq!(found, End::new(unit, "rear-top-24"));
        assert!(project.document.socket(&found).is_some());
        assert!(endpoints.iter().all(|(id, _)| !id.starts_with("front-")));
        let a = project
            .document
            .cables
            .values()
            .find(|c| anchor(&project, &c.a).is_some() && anchor(&project, &c.b).is_some())
            .unwrap();
        assert_ne!(anchor(&project, &a.a), anchor(&project, &a.b));
    }
}
