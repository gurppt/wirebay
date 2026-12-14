//! Native panel metrics, physical jack placement and card composition.
use super::*;

const PAD: i32 = 12;
const TITLE: i32 = 42; // up to two native Unscii-16 lines plus insets
const PORT_WIDTH: i32 = 68;
const PORT_ROW: i32 = 53; // two native Cozette lines, jack and clearance

fn on_side(socket: &Socket, side: Side) -> bool {
    socket.id.starts_with("front-") == (side == Side::Front)
}

fn columns(definition: &wirebay::document::Definition, width: i32) -> usize {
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
    doc: &Document,
    unit: UnitId,
    row: Rect,
    side: Side,
    mut visit: impl FnMut(&Socket, Rect, (i32, i32)),
) {
    let Some(definition) = doc.device(unit) else {
        return;
    };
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
    if count == 0 {
        cells(doc, unit, row, side, |socket, _, at| visit(socket, at));
        return;
    }
    let geometry = patchbay::Geometry::in_panel(row, count);
    let Some(definition) = doc.device(unit) else {
        return;
    };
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
        patchbay::draw(
            f,
            cam,
            pal,
            atlas,
            patchbay::Geometry::in_panel(row, bay.pairs.len()),
            &bay,
            selected,
        );
        return;
    }
    atlas.frame(
        f,
        cam,
        "frame.window",
        row,
        Some(module_tint(project, pal, id)),
    );
    let name = project.document.name(id);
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
    if cam.zoom >= 0.65 {
        let cabled = panels.cabled;
        cells(
            &project.document,
            id,
            row,
            panels.side,
            |socket, cell, (x, y)| {
                if !cam.visible(cell) {
                    return;
                }
                p::caption(
                    f,
                    cam,
                    Rect { h: 26, ..cell },
                    &socket.label,
                    Face::Body,
                    pal.text,
                );
                atlas.sprite_at_pivot(f, cam, "port.trs", x, y);
                let end = End::new(id, &socket.id);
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
            },
        );
    }
}
