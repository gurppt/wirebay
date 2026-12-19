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

pub(crate) fn module_tint(project: &Project, pal: &Palette, unit: UnitId) -> u32 {
    p::blend(pal.panel, module_ink(project, pal, unit), 85)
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
    bay_hit, empty_canvas, fit, focus, hit, in_view, initial_camera, insert_before,
    placement_conflicts, port_hit, rack_at, rack_header, select_units, unit_rects, world_point,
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

fn outline(rect: Rect, mut edge: impl FnMut(Rect)) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    edge(Rect { h: 2, ..rect });
    edge(Rect {
        y: rect.y + rect.h - 2,
        h: 2,
        ..rect
    });
    edge(Rect { w: 2, ..rect });
    edge(Rect {
        x: rect.x + rect.w - 2,
        w: 2,
        ..rect
    });
}

fn world_outline(f: &mut Frame, cam: Camera, rect: Rect, color: u32) {
    outline(rect, |edge| p::rect_world(f, cam, edge, color));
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
        p::text(
            f,
            cam,
            (outer.x + 12, outer.y + 8),
            &rack.name,
            Face::Title,
            outer.w - 24,
            pal.text,
        );
        for x in [outer.x + 5, outer.x + outer.w - 8] {
            p::rect_world(
                f,
                cam,
                Rect {
                    x,
                    y: outer.y + HEADER,
                    w: 3,
                    h: outer.h - HEADER - 5,
                },
                p::blend(pal.panel, pal.border, 160),
            );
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
                world_outline(f, cam, row, feedback);
            }
        }
        if preview.destination == Some(rack.id) || preview.moving_rack == Some(rack.id) {
            world_outline(f, cam, outer, feedback);
        }
    }
    for (id, row) in free {
        if !moving.contains_key(&id) {
            draw_module(f, cam, pal, atlas, project, id, row, &panels);
        }
    }
    for &(id, row) in preview.lifted {
        draw_module(f, cam, pal, atlas, project, id, row, &panels);
        world_outline(f, cam, row, feedback);
    }
    for &id in selected_units {
        if let Some(&row) = rows.get(&id) {
            if !moving.contains_key(&id) {
                world_outline(f, cam, row, pal.accent);
            }
        }
    }
    if let Some((start, end)) = selection_box {
        outline(drag_rect(start, end), |edge| f.rect(edge, pal.accent));
    }
    if let Some((from, pointer)) = drag.filter(|_| draw_local_drag) {
        cable::draw_drag(f, cam, pal, project, side, &rows, from, pointer);
    }
}

#[cfg(test)]
mod tests;
