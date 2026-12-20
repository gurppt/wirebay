use crate::{
    draw::{Bitmap, Font, Point, Rect, rgb},
    interaction::{Name, Rename},
    model::{Bay, Device, Jack, Port, Side},
    pane::Pane,
    split::Axis,
};

pub const HEADER: i32 = 38;

#[derive(Clone, Copy)]
pub enum Action {
    Face(usize, Side),
    Tidy(usize),
    Split(Axis),
    Close,
}

fn tabs(i: usize, split: bool) -> [(Rect, Side); 2] {
    let (x, w) = if split {
        (58 + i as i32 * 210, 48)
    } else {
        (122, 66)
    };
    [
        (Rect::new(x, 6, w, 25), Side::Front),
        (Rect::new(x + w + 3, 6, w, 25), Side::Rear),
    ]
}

fn tidy(i: usize, split: bool) -> Rect {
    Rect::new(tabs(i, split)[1].0.right() + 43, 6, 46, 25)
}

fn controls(width: i32, split: bool) -> impl Iterator<Item = (Rect, Action)> {
    [
        Action::Split(Axis::Columns),
        Action::Split(Axis::Rows),
        Action::Close,
    ]
    .into_iter()
    .take(if split { 3 } else { 2 })
    .enumerate()
    .map(move |(n, action)| (Rect::new(width - 104 + n as i32 * 33, 6, 30, 25), action))
}

pub fn hit(width: i32, panes: &[Pane], point: Point) -> Option<Action> {
    let count = panes.len();
    let split = count == 2;
    controls(width, split)
        .chain((0..count).flat_map(|i| tabs(i, split).map(|(r, s)| (r, Action::Face(i, s)))))
        .chain(
            (0..count)
                .filter(|&i| panes[i].side == Side::Rear)
                .map(|i| (tidy(i, split), Action::Tidy(i))),
        )
        .find(|(r, _)| r.contains(point))
        .map(|(_, a)| a)
}

fn button(frame: &mut Bitmap, rect: Rect, active: bool) -> u32 {
    let (top, bg, bottom, ink) = if active {
        (0x9ff4e3, 0x4bd8c3, 0x248e8e, 0x0c2331)
    } else {
        (0x556884, 0x2a3952, 0x0a1021, 0xd6e0ea)
    };
    frame.bevel(rect, rgb(top), rgb(bg), rgb(bottom));
    ink
}

pub struct Status {
    pub hover: Option<Jack>,
    pub hint: Option<String>,
}

pub fn draw(
    frame: &mut Bitmap,
    panes: &[Pane],
    active: usize,
    axis: Option<Axis>,
    bay: &Bay,
    status: Status,
    edit: Option<(&Rename, usize)>,
) {
    let width = frame.width as i32;
    let split = axis.is_some();
    let label = Font::Label;
    frame.fill(Rect::new(0, 0, width, HEADER), rgb(0x192338));
    frame.fill(Rect::new(0, HEADER - 2, width, 1), rgb(0x42546d));
    frame.fill(Rect::new(0, HEADER - 1, width, 1), rgb(0x060b16));
    for i in 0..3 {
        for y in 0..12 {
            frame.fill(Rect::new(18 + i * 6 - y / 2, 12 + y, 4, 1), rgb(0xffb345));
        }
    }
    if !split {
        frame.text((42, 10), "WIREBAY", label, rgb(0xfff3db));
        frame.fill(Rect::new(109, 7, 1, 23), rgb(0x40516b));
    }
    for (i, pane) in panes.iter().enumerate() {
        let pair = tabs(i, split);
        if split {
            let ink = if active == i { 0xffce68 } else { 0xb7c7da };
            frame.text(
                (pair[0].0.x - 15, 10),
                if i == 0 { "A" } else { "B" },
                label,
                rgb(ink),
            );
        }
        for (rect, side) in pair {
            let ink = button(frame, rect, side == pane.side);
            let x = rect.x + (rect.w - label.width(side.name())) / 2;
            frame.text((x, 10), side.name(), label, rgb(ink));
        }
        let zoom = format!("{}%", pane.camera.percent());
        frame.text((pair[1].0.right() + 7, 10), &zoom, label, rgb(0xe1eaf4));
        if pane.side == Side::Rear {
            let rect = tidy(i, split);
            let ink = button(frame, rect, pane.rear.tidy);
            frame.text((rect.x + 7, 10), "TIDY", label, rgb(ink));
            if pane.rear.mixed() {
                frame.fill(Rect::new(rect.right() - 6, rect.y + 2, 4, 4), rgb(0xffce68));
            }
        }
    }
    for (rect, action) in controls(width, split) {
        let ink = rgb(button(
            frame,
            rect,
            matches!(action,Action::Split(a) if Some(a)==axis),
        ));
        let (x, y) = rect.center();
        match action {
            Action::Split(Axis::Columns) => {
                for dx in [-9, 1] {
                    frame.fill(Rect::new(x + dx, y - 6, 8, 12), ink);
                }
            }
            Action::Split(Axis::Rows) => {
                for dy in [-7, 1] {
                    frame.fill(Rect::new(x - 9, y + dy, 18, 6), ink);
                }
            }
            Action::Close => frame.text((x - 4, 10), "X", label, ink),
            _ => unreachable!(),
        }
    }
    let x = if split { 466 } else { 358 };
    frame.set_clip(Rect::new(x, 0, width - 110 - x, HEADER));
    if let Some((edit, limit)) = edit {
        let prompt = match edit.target {
            Name::Section(_) => "ID:",
            Name::Rack(_) => "Rack:",
        };
        frame.text((x, 10), prompt, label, rgb(0xffce68));
        let field = Rect::new(x + 46, 7, limit as i32 * 8 + 14, 23);
        let bg = if edit.selected { 0x385e7c } else { 0x0b1528 };
        frame.bevel(field, rgb(0x0a1021), rgb(bg), rgb(0x8294aa));
        frame.text((field.x + 7, 10), &edit.text, label, rgb(0xfff4dc));
        if !edit.selected {
            frame.fill(
                Rect::new(field.x + 7 + label.width(&edit.text), 12, 1, 13),
                rgb(0xffce68),
            );
        }
        if field.right() + 190 <= width - 110 {
            frame.text(
                (field.right() + 10, 10),
                "Enter: OK  Esc: Cancel",
                label,
                rgb(0xe4eaf0),
            );
        }
    } else if let Some(hint) = status.hint {
        if label.width(&hint) > width - 110 - x {
            frame.text((x, 14), &hint, Font::Point, rgb(0xffce68));
        } else {
            frame.text((x, 10), &hint, label, rgb(0xffce68));
        }
    } else if let Some(port) = status.hover {
        let detail = match port {
            Jack::Bay(_, row, n) => {
                let point = &bay.rows[row as usize][n - 1];
                format!(
                    "{} / {} {} / TRS",
                    port.id(),
                    bay.names[point.device as usize],
                    point.point
                )
            }
            Jack::Unit(device, id) => {
                let connector =
                    if device == Device::Behringer && matches!(id, Port::Line(_) | Port::In(_)) {
                        "Combo"
                    } else {
                        "TRS"
                    };
                format!(
                    "{} / {} / {connector}",
                    bay.names[device as usize],
                    port.id()
                )
            }
        };
        let font = if label.width(&detail) > width - 110 - x {
            Font::Point
        } else {
            label
        };
        frame.text(
            (x, if matches!(font, Font::Point) { 14 } else { 10 }),
            &detail,
            font,
            rgb(0xffce68),
        );
    } else {
        frame.text(
            (x, 10),
            if panes[active].side == Side::Rear && panes[active].rear.mixed() {
                "Right TIDY: reset"
            } else if panes[active].side == Side::Rear && panes[active].rear.tidy {
                "Right click: detail"
            } else if split {
                "Ctrl+M bundle  Y TRS"
            } else {
                "Ctrl+click  Ctrl+M bundle  Y TRS"
            },
            label,
            rgb(0xb7c7da),
        );
        if !split {
            frame.text((width - 155, 10), "SPLIT", label, rgb(0xb7c7da));
        }
    }
    frame.set_clip(frame.bounds());
}
