//! Native panel metrics, physical jack placement and card composition.
use super::*;
use wirebay::document::Definition;

const PAD: i32 = 12;
const TITLE: i32 = 42; // up to two native Unscii-16 lines plus insets
const PORT_WIDTH: i32 = 68;
const PORT_ROW: i32 = 53; // two native Cozette lines, jack and clearance

fn on_side(socket: &Socket, side: Side) -> bool {
    socket.id.starts_with("front-") == (side == Side::Front)
}

fn columns(definition: &Definition, width: i32) -> usize {
    let front = definition
        .sockets
        .iter()
        .filter(|s| on_side(s, Side::Front))
        .count();
    let rear = definition.sockets.len() - front;
    front
        .max(rear)
        .clamp(1, ((width - 2 * PAD) / PORT_WIDTH).clamp(1, 12) as usize)
}

pub(super) fn height(doc: &Document, unit: UnitId, width: i32) -> i32 {
    let Some(definition) = doc.device(unit) else {
        return TITLE;
    };
    definition_height(definition, width)
}

fn definition_height(definition: &Definition, width: i32) -> i32 {
    let front = definition
        .sockets
        .iter()
        .filter(|s| on_side(s, Side::Front))
        .count();
    let rear = definition.sockets.len() - front;
    let rows = front.max(rear).div_ceil(columns(definition, width)).max(1);
    (TITLE + rows as i32 * PORT_ROW + 6).max(i32::from(definition.panel_units.unwrap_or(1)) * 48)
}

fn cells(
    definition: &Definition,
    row: Rect,
    side: Side,
    mut visit: impl FnMut(&Socket, Rect, (i32, i32)),
) {
    let columns = columns(definition, row.w);
    let width = row.w - 2 * PAD;
    for (index, socket) in definition
        .sockets
        .iter()
        .filter(|s| on_side(s, side))
        .enumerate()
    {
        let col = (index % columns) as i32;
        let x = width * col / columns as i32;
        let cell = Rect {
            x: row.x + PAD + x,
            y: row.y + TITLE + (index / columns) as i32 * PORT_ROW,
            w: width * (col + 1) / columns as i32 - x,
            h: PORT_ROW,
        };
        visit(socket, cell, (cell.x + cell.w / 2, cell.y + 38));
    }
}

pub(super) fn ports(
    doc: &Document,
    unit: UnitId,
    row: Rect,
    side: Side,
    mut visit: impl FnMut(&Socket, (i32, i32)),
) {
    let count = doc.patch_pairs(unit);
    let Some(definition) = doc.device(unit) else {
        return;
    };
    if count == 0 {
        cells(definition, row, side, |socket, _, at| visit(socket, at));
        return;
    }
    bay_ports(
        definition,
        side,
        count,
        patchbay::Geometry::in_panel(row, count),
        visit,
    );
}

fn bay_ports(
    definition: &Definition,
    side: Side,
    count: usize,
    geometry: patchbay::Geometry,
    mut visit: impl FnMut(&Socket, (i32, i32)),
) {
    for socket in &definition.sockets {
        if let Some((number, top)) = patchbay::socket(&socket.id, side, count) {
            visit(
                socket,
                geometry.jack(patchbay::slot(side, number, count), top),
            );
        }
    }
}

pub(super) struct Panels<'a> {
    pub side: Side,
    pub selected: Option<&'a End>,
    pub selected_id: Option<u32>,
    pub cabled: &'a CabledPorts<'a>,
    pub signal: Option<&'a Simulation>,
}

#[allow(clippy::too_many_arguments)] // The same composition is used in racks, free and lifted.
pub(super) fn draw_module(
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
        let selected = panels
            .selected
            .filter(|end| end.unit == id)
            .and_then(|end| {
                patchbay::socket(&end.socket, panels.side, bay.pairs.len())
                    .map(|(number, top)| (number, if top { "TOP" } else { "BOTTOM" }))
            });
        let geometry = patchbay::Geometry::in_panel(row, bay.pairs.len());
        patchbay::draw(f, cam, pal, atlas, geometry, &bay, selected);
        if let Some(signal) = panels.signal {
            draw_bay_signal(f, cam, pal, &project.document, id, &bay, geometry, signal);
        }
        return;
    }
    panel(
        f,
        cam,
        pal,
        atlas,
        row,
        project.document.name(id),
        module_tint(project, pal, id),
    );
    let Some(definition) = project.document.device(id) else {
        return;
    };
    if cam.zoom >= 0.65 {
        let cabled = panels.cabled;
        cells(definition, row, panels.side, |socket, cell, (x, y)| {
            if !jack(f, cam, pal, atlas, socket, cell, (x, y)) {
                return;
            }
            let end = End::new(id, &socket.id);
            if let Some(signal) = panels.signal {
                signal_mark(f, cam, pal, signal, &end, (x, y));
            }
            if cabled.occupied(&end) {
                p::rect_world(
                    f,
                    cam,
                    Rect {
                        x: x + 7,
                        y: y - 5,
                        w: 4,
                        h: 4,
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
                        y: y + 9,
                        w: 16,
                        h: 2,
                    },
                    pal.accent,
                );
            }
        });
    }
}

#[allow(clippy::too_many_arguments)] // Overlay uses the same bay geometry as drawing and pointage.
pub fn draw_bay_signal(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    doc: &Document,
    unit: UnitId,
    bay: &patchbay::Bay,
    geometry: patchbay::Geometry,
    signal: &Simulation,
) {
    if cam.zoom >= 0.65 {
        if let Some(definition) = doc.device(unit) {
            bay_ports(
                definition,
                bay.side,
                bay.pairs.len(),
                geometry,
                |socket, at| {
                    signal_mark(f, cam, pal, signal, &End::new(unit, &socket.id), at);
                },
            );
        }
    }
}

fn signal_mark(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    signal: &Simulation,
    end: &End,
    at: (i32, i32),
) {
    let (x, y) = cam.point((at.0 - 16).into(), at.1.into());
    if !cam.viewport.contains((x, y)) {
        return;
    }
    let mut rank = 0;
    for contact in signal.contacts(end) {
        let state = if contact.conflict {
            3
        } else if !contact.confirmed.is_empty() {
            2
        } else if !contact.possible.is_empty() {
            1
        } else {
            0
        };
        rank = rank.max(state);
    }
    let (mark, color) = match rank {
        3 => ("!", pal.error),
        2 => ("●", pal.active),
        1 => ("?", pal.pending),
        _ => return,
    };
    p::screen_text(f, x, y - 6, mark, Face::Body, 8, color);
}

fn panel(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    row: Rect,
    name: &str,
    tint: u32,
) {
    atlas.frame(f, cam, "frame.window", row, Some(tint));
    let title = Rect {
        x: row.x + 5,
        y: row.y + 5,
        w: row.w - 10,
        h: TITLE - 9,
    };
    p::rect_world(f, cam, title, pal.chrome);
    if cam.visible(title) {
        for (i, line) in Face::Title
            .font()
            .lines(name, title.w - 14)
            .take(2)
            .enumerate()
        {
            p::text(
                f,
                cam,
                (title.x + 7, title.y + 1 + i as i32 * 16),
                line,
                Face::Title,
                title.w - 14,
                pal.text,
            );
        }
    }
}

fn jack(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    socket: &Socket,
    cell: Rect,
    at: (i32, i32),
) -> bool {
    if !cam.visible(cell) {
        return false;
    }
    p::caption(
        f,
        cam,
        Rect { h: 26, ..cell },
        &socket.label,
        Face::Body,
        pal.text,
    );
    atlas.sprite_at_pivot(f, cam, "port.trs", at.0, at.1);
    true
}

pub fn draw_draft(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    definition: &Definition,
    side: Side,
    selected_route: Option<usize>,
) {
    let w = 720;
    let rect = Rect {
        x: 8,
        y: 8,
        w,
        h: definition_height(definition, w),
    };
    f.clip(cam.viewport);
    f.rect(cam.viewport, pal.canvas);
    panel(f, cam, pal, atlas, rect, &definition.name, pal.panel);
    let mut anchors = BTreeMap::new();
    cells(definition, rect, side, |socket, _, at| {
        anchors.insert(socket.id.clone(), at);
    });
    for (i, route) in definition.relations.iter().enumerate() {
        let (Some(&a), Some(&b)) = (anchors.get(&route.from), anchors.get(&route.to)) else {
            continue;
        };
        let ink = if selected_route == Some(i) {
            pal.accent
        } else if route.enabled {
            pal.blue
        } else {
            pal.muted
        };
        let lane = a.1.min(b.1) - 7 - (i % 3) as i32 * 2;
        for (start, end) in [
            (a, (a.0, lane)),
            ((a.0, lane), (b.0, lane)),
            ((b.0, lane), b),
        ] {
            f.line(
                cam.point(start.0.into(), start.1.into()),
                cam.point(end.0.into(), end.1.into()),
                1,
                ink,
            );
        }
    }
    cells(definition, rect, side, |socket, cell, at| {
        jack(f, cam, pal, atlas, socket, cell, at);
    });
}
