//! Studio canvas. Rack members use their effective shelf positions, not raw rear positions.
mod layout;
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Face, Frame, Rect},
    patchbay::{self, Side},
    scene::Palette,
};
use wirebay::{
    document::{project::Project, Cable, Document, End, PatchColor, Socket},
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
        let (top_prefix, bottom_prefix) = if side == Side::Rear {
            ("rear-top-", "rear-bottom-")
        } else {
            ("front-top-", "front-bottom-")
        };
        for socket in &definition.sockets {
            let (top, number) = if let Some(n) = socket.id.strip_prefix(top_prefix) {
                (true, n.parse::<usize>().ok())
            } else if let Some(n) = socket.id.strip_prefix(bottom_prefix) {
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

fn module_color_index(project: &Project, unit: UnitId) -> usize {
    project
        .layout
        .rear
        .get(&unit)
        .and_then(|placement| placement.color)
        .unwrap_or_else(|| match project.document.unit_patch_color(unit) {
            PatchColor::Teal => 0,
            PatchColor::Amber => 1,
            PatchColor::Blue => 2,
            PatchColor::Violet => 3,
            PatchColor::Palette(index) => usize::from(index),
        })
        % 10
}

fn module_tint(project: &Project, pal: &Palette, unit: UnitId) -> u32 {
    let ink = project
        .layout
        .device_palette
        .as_ref()
        .unwrap_or(&pal.devices)[module_color_index(project, unit)];
    let blend = |shift| ((ink >> shift & 255_u32) + 2_u32 * (pal.panel >> shift & 255_u32)) / 3_u32;
    (blend(16) << 16) | (blend(8) << 8) | blend(0)
}

mod cable;
use cable::anchor;

mod interaction;
pub use interaction::{
    bay_hit, empty_canvas, fit, focus, hit, insert_before, port_hit, rack_at, rack_header,
    unit_rect, world_point,
};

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
    cable::draw_all(f, cam, pal, project, selected, side);
    let selected_id = selected.and_then(|end| project.document.attached(end));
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
                Some(if bay {
                    0x274b57
                } else {
                    module_tint(project, pal, id)
                }),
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
            atlas.frame(
                f,
                cam,
                "button.normal",
                row,
                Some(module_tint(project, pal, id)),
            );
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
