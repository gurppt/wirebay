//! Studio canvas. Rack members use their effective shelf positions, not raw rear positions.
mod layout;
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Face, Frame, Rect},
    patchbay::{self, Side},
    scene::Palette,
};
use std::collections::{BTreeMap, BTreeSet};
use wirebay::{
    document::{
        project::{Project, ProjectLayout},
        Cable, CabledPorts, Document, End, PatchColor, Socket,
    },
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

mod interaction;
#[cfg(test)]
pub use interaction::unit_rect;
pub use interaction::{
    bay_hit, empty_canvas, fit, focus, hit, in_view, insert_before, placement_conflicts, port_hit,
    rack_at, rack_header, select_units, unit_rects, world_point,
};

#[derive(Clone, Copy)]
pub struct PlacementView<'a> {
    pub layout: &'a ProjectLayout,
    pub lifted: &'a [(UnitId, Rect)],
    pub destination: Option<u32>,
    pub moving_rack: Option<u32>,
    pub conflict: bool,
}

#[derive(Clone, Copy)]
pub struct Projection {
    pub camera: Camera,
    pub side: Side,
}

pub use cable::draw_split_links;

#[cfg(test)]
pub fn socket_position(project: &Project, pane: Projection, end: &End) -> (i32, i32) {
    let rows = unit_rects(project).into_iter().collect();
    let (x, y) = cable::anchor(project, &rows, end, pane.side).unwrap();
    pane.camera.point(f64::from(x), f64::from(y))
}

fn drag_rect(start: (i32, i32), end: (i32, i32)) -> Rect {
    Rect {
        x: start.0.min(end.0),
        y: start.1.min(end.1),
        w: (start.0 - end.0).abs().max(1),
        h: (start.1 - end.1).abs().max(1),
    }
}

fn outline(f: &mut Frame, rect: Rect, color: u32) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    f.rect(Rect { h: 2, ..rect }, color);
    f.rect(
        Rect {
            y: rect.y + rect.h - 2,
            h: 2,
            ..rect
        },
        color,
    );
    f.rect(Rect { w: 2, ..rect }, color);
    f.rect(
        Rect {
            x: rect.x + rect.w - 2,
            w: 2,
            ..rect
        },
        color,
    );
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
    selected_units: &BTreeSet<UnitId>,
    selection_box: Option<((i32, i32), (i32, i32))>,
    preview: PlacementView<'_>,
    draw_local_drag: bool,
) {
    f.clip(cam.viewport);
    f.rect(cam.viewport, pal.canvas);
    let cabled = project.document.cabled_ports();
    let selected_id = selected.and_then(|end| cabled.attached(end));
    let racks = layout::racks_in(project, preview.layout);
    let free = layout::free_in(&project.document, preview.layout);
    let moving: BTreeMap<_, _> = preview.lifted.iter().copied().collect();
    let rows = racks
        .iter()
        .flat_map(|rack| rack.members.iter().copied())
        .chain(free.iter().copied())
        .chain(preview.lifted.iter().copied())
        .collect();
    let feedback = if preview.conflict {
        0xe87564
    } else {
        pal.accent
    };
    let panels = Panels {
        side,
        selected,
        selected_id,
        cabled: &cabled,
    };
    let moving_cable = drag.and_then(|(from, _)| cabled.attached(from));
    cable::draw_all(f, cam, pal, project, selected, side, &rows, moving_cable);

    for rack in racks {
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
            if header.h >= 9 {
                let face = if header.h >= 15 {
                    Face::Body
                } else {
                    Face::Micro
                };
                p::screen_text(
                    f,
                    header.x + 5,
                    header.y + 1,
                    &rack.name,
                    face,
                    header.w - 10,
                    pal.text,
                );
            }
        }
        for &(id, row) in &rack.members {
            if !moving.contains_key(&id) {
                draw_module(f, cam, pal, atlas, project, id, row, &panels);
            } else if preview.destination == Some(rack.id) {
                outline(f, cam.rect(row), feedback);
            }
        }
        if preview.destination == Some(rack.id) || preview.moving_rack == Some(rack.id) {
            outline(f, cam.rect(outer), feedback);
        }
    }
    for (id, row) in free {
        if !moving.contains_key(&id) {
            draw_module(f, cam, pal, atlas, project, id, row, &panels);
        }
    }
    for &(id, row) in preview.lifted {
        draw_module(f, cam, pal, atlas, project, id, row, &panels);
        outline(f, cam.rect(row), feedback);
    }
    for &id in selected_units {
        if let Some(&row) = rows.get(&id) {
            if !moving.contains_key(&id) {
                outline(f, cam.rect(row), pal.accent);
            }
        }
    }
    if let Some((start, end)) = selection_box {
        outline(f, drag_rect(start, end), pal.accent);
    }
    if let Some((from, pointer)) = drag.filter(|_| draw_local_drag) {
        cable::draw_drag(f, cam, pal, project, side, &rows, from, pointer);
    }
}

struct Panels<'a> {
    side: Side,
    selected: Option<&'a End>,
    selected_id: Option<u32>,
    cabled: &'a CabledPorts<'a>,
}

#[allow(clippy::too_many_arguments)] // The same module composition is used in racks, free and lifted.
fn draw_module(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    project: &Project,
    id: UnitId,
    row: Rect,
    panels: &Panels<'_>,
) {
    if !cam.visible(row) {
        return;
    }
    if let Some(bay) = patchbay::Bay::from_index(project, id, panels.side, panels.cabled) {
        patchbay::draw(
            f,
            layout::bay_camera(cam, row, bay.pairs.len()),
            pal,
            atlas,
            &bay,
            None,
        );
        return;
    }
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
    if cam.zoom >= 0.75 {
        let cabled = panels.cabled;
        ports(&project.document, id, row, panels.side, |socket, (x, y)| {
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
            if panels.selected_id.is_some() && cabled.attached(&end) == panels.selected_id {
                atlas.sprite_at_pivot(f, cam, "plug.trs", x, y);
            }
            if panels.selected == Some(&end) {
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

#[cfg(test)]
mod tests;
