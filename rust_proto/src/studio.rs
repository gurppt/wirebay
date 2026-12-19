//! Studio canvas. Rack members use their effective shelf positions, not raw rear positions.
mod assembly;
mod layout;
mod range;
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
    simulation::Simulation,
};

mod module;
use layout::HEADER;
pub use layout::{place_new, PLACEMENT_SCALE};
pub use module::{draw_bay_signal, draw_draft};
use module::{draw_module, ports, Panels};
pub use range::draw_range;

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
    let ink = module_ink(project, pal, unit);
    let blend = |shift| ((ink >> shift & 255_u32) + 2_u32 * (pal.panel >> shift & 255_u32)) / 3_u32;
    (blend(16) << 16) | (blend(8) << 8) | blend(0)
}

pub fn module_ink(project: &Project, pal: &Palette, unit: UnitId) -> u32 {
    project
        .layout
        .device_palette
        .as_ref()
        .unwrap_or(&pal.devices)[module_color_index(project, unit)]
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
    signal: Option<&Simulation>,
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
        signal,
    };
    let moving_cable = drag.and_then(|(from, _)| cabled.attached(from));
    for rack in &racks {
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
    }
    cable::draw_all(f, cam, pal, project, selected, side, &rows, moving_cable);
    for rack in racks {
        let outer = rack.rect;
        if !cam.visible(outer) {
            continue;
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

#[cfg(test)]
mod tests;
