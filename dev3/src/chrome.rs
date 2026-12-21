use crate::{
    catalog::Model,
    draw::{Bitmap, Font, Point, Rect, rgb},
    interaction::{Name, Rename},
    model::{Bay, Device, Jack, Port, Side},
    pane::Pane,
    split::Axis,
};

pub const HEADER: i32 = 26;
pub const FOOTER: i32 = 18;
const FRONT: Rect = Rect::new(122, 2, 60, 21);
const REAR: Rect = Rect::new(185, 2, 60, 21);
pub const SPLIT: Rect = Rect::new(248, 2, 60, 21);
pub const TIDY: Rect = Rect::new(316, 2, 52, 21);
pub const LINK: Rect = Rect::new(376, 2, 128, 21);

#[derive(Clone, Copy)]
pub enum Action {
    Face(usize, Side),
    Tidy(usize),
    Split(Axis),
    Link,
    Close,
}

pub fn hit(panes: &[Pane], active: usize, point: Point) -> Option<Action> {
    if FRONT.contains(point) {
        Some(Action::Face(active, Side::Front))
    } else if REAR.contains(point) {
        Some(Action::Face(active, Side::Rear))
    } else if SPLIT.contains(point) {
        Some(if panes.len() == 2 {
            Action::Close
        } else {
            Action::Split(Axis::Columns)
        })
    } else if TIDY.contains(point) && panes[active].side == Side::Rear {
        Some(Action::Tidy(active))
    } else if LINK.contains(point) {
        Some(Action::Link)
    } else {
        None
    }
}

pub fn button(frame: &mut Bitmap, rect: Rect, active: bool) -> u32 {
    let (top, bg, bottom, ink) = if active {
        (0x9ff4e3, 0x4bd8c3, 0x248e8e, 0x0c2331)
    } else {
        (0x556884, 0x2a3952, 0x0a1021, 0xd6e0ea)
    };
    frame.bevel(rect, rgb(top), rgb(bg), rgb(bottom));
    ink
}

#[derive(Default)]
pub struct SplitMenu {
    pub hovered: Option<Axis>,
}

impl SplitMenu {
    const ITEMS: [(Rect, Axis); 2] = [
        (
            Rect::new(SPLIT.x + 2, HEADER, SPLIT.w - 4, 28),
            Axis::Columns,
        ),
        (
            Rect::new(SPLIT.x + 2, HEADER + 29, SPLIT.w - 4, 28),
            Axis::Rows,
        ),
    ];

    pub fn hit(point: Point) -> Option<Axis> {
        Self::ITEMS
            .into_iter()
            .find(|(r, _)| r.contains(point))
            .map(|(_, axis)| axis)
    }

    pub fn draw(&self, frame: &mut Bitmap) {
        frame.bevel(
            Rect::new(SPLIT.x, HEADER - 2, SPLIT.w, 61),
            rgb(0x75889e),
            rgb(0x101b2c),
            rgb(0x060b16),
        );
        for (rect, axis) in Self::ITEMS {
            let ink = rgb(button(frame, rect, self.hovered == Some(axis)));
            let (x, y) = rect.center();
            match axis {
                Axis::Columns => {
                    for dx in [-10, 1] {
                        frame.fill(Rect::new(x + dx, y - 7, 9, 14), ink);
                    }
                }
                Axis::Rows => {
                    for dy in [-7, 1] {
                        frame.fill(Rect::new(x - 10, y + dy, 20, 6), ink);
                    }
                }
            }
        }
    }
}

fn pane_indicator(frame: &mut Bitmap, pane: &Pane, focused: bool) {
    let r = pane.view;
    frame.set_clip(r);
    if focused {
        let edge = rgb(0x5baea9);
        for y in [r.y, r.bottom() - 1] {
            frame.fill(Rect::new(r.x, y, r.w, 1), edge);
        }
        for x in [r.x, r.right() - 1] {
            frame.fill(Rect::new(x, r.y, 1, r.h), edge);
        }
    }
    let badge = Rect::new(r.x + 3, r.y + 3, 50, 18);
    frame.bevel(badge, rgb(0x51637c), rgb(0x202d42), rgb(0x060b16));
    let name = pane.side.name();
    frame.text(
        (badge.center().0 - Font::Label.width(name) / 2, badge.y + 1),
        name,
        Font::Label,
        rgb(0xc9deec),
    );
    frame.set_clip(frame.bounds());
}

fn link_button(frame: &mut Bitmap, linked: bool) {
    let ink = button(frame, LINK, false);
    let color = rgb(if linked { 0x4bd8c3 } else { 0xffc15d });
    let (x, y) = (LINK.x + 7, LINK.y + 6);
    for dx in [0, 13] {
        frame.fill(Rect::new(x + dx, y, 6, 9), color);
    }
    if linked {
        frame.fill(Rect::new(x + 6, y + 3, 7, 3), color);
    }
    let text = if linked { "UNLINK VIEW" } else { "LINK VIEW" };
    frame.text(
        (LINK.x + 76 - Font::Label.width(text) / 2, 4),
        text,
        Font::Label,
        rgb(ink),
    );
}

pub fn draw(frame: &mut Bitmap, panes: &[Pane], active: usize, linked: bool) {
    let width = frame.width as i32;
    let split = panes.len() == 2;
    let pane = &panes[active];
    let rear = pane.side == Side::Rear;
    let label = Font::Label;
    frame.fill(Rect::new(0, 0, width, HEADER), rgb(0x192338));
    frame.fill(Rect::new(0, HEADER - 2, width, 1), rgb(0x42546d));
    frame.fill(Rect::new(0, HEADER - 1, width, 1), rgb(0x060b16));
    for i in 0..3 {
        for y in 0..12 {
            frame.fill(Rect::new(18 + i * 6 - y / 2, 6 + y, 4, 1), rgb(0xffb345));
        }
    }
    frame.text((42, 4), "WIREBAY", label, rgb(0xfff3db));
    frame.fill(Rect::new(109, 3, 1, 19), rgb(0x40516b));
    for (rect, text, on) in [
        (FRONT, "FRONT", !rear),
        (REAR, "REAR", rear),
        (SPLIT, "SPLIT", split),
        (TIDY, "TIDY", rear && pane.rear.tidy),
    ] {
        let ink = if rect == TIDY && !rear {
            frame.bevel(rect, rgb(0x384459), rgb(0x202c40), rgb(0x10182a));
            0x728198
        } else {
            button(frame, rect, on)
        };
        frame.text(
            (rect.center().0 - label.width(text) / 2, 4),
            text,
            label,
            rgb(ink),
        );
    }
    if rear && pane.rear.mixed() {
        frame.fill(Rect::new(TIDY.right() - 6, TIDY.y + 2, 4, 4), rgb(0xffce68));
    }
    let zoom = format!("{}%", pane.camera.percent());
    frame.text(
        (width - 12 - label.width(&zoom), 4),
        &zoom,
        label,
        rgb(0xe1eaf4),
    );
    link_button(frame, linked);
    if split {
        for (i, pane) in panes.iter().enumerate() {
            pane_indicator(frame, pane, i == active);
        }
    }
}

fn port_detail(bay: &Bay, port: Jack) -> String {
    match port {
        Jack::Bay(device, _, row, n) => {
            let point = &bay.rows[row as usize][n - 1];
            format!(
                "{} / {} / {} {} / TRS",
                bay.name(device),
                port.id(),
                bay.states[&device].names[point.strip as usize],
                point.point
            )
        }
        Jack::Unit(device, id) => {
            let connector = match (device, id) {
                (d, _) if d.is_pedal() => "TS",
                (Device::Native(_, Model::Umc1820), Port::Line(_) | Port::In(_)) => "Combo",
                _ => "TRS",
            };
            format!("{} / {} / {connector}", bay.name(device), port.id())
        }
    }
}

pub fn status(
    frame: &mut Bitmap,
    pane: &Pane,
    bay: &Bay,
    hover: Option<Jack>,
    hint: Option<String>,
    edit: Option<(&Rename, usize)>,
) {
    let width = frame.width as i32;
    let y = frame.height as i32 - FOOTER;
    let label = Font::Label;
    frame.bevel(
        Rect::new(0, y, width, FOOTER),
        rgb(0x586c83),
        rgb(0x202d42),
        rgb(0x080e1c),
    );
    if let Some((edit, limit)) = edit {
        let prompt = match edit.target {
            Name::Section(..) => "ID:",
            Name::Rack(_) => "Rack:",
            Name::Device(_) => "Device:",
        };
        frame.text((8, y + 1), prompt, label, rgb(0xffce68));
        let field = Rect::new(16 + label.width(prompt), y, limit as i32 * 8 + 14, FOOTER);
        let bg = if edit.selected { 0x385e7c } else { 0x0b1528 };
        frame.bevel(field, rgb(0x0a1021), rgb(bg), rgb(0x8294aa));
        frame.text((field.x + 7, y + 1), &edit.text, label, rgb(0xfff4dc));
        if !edit.selected {
            frame.fill(
                Rect::new(field.x + 7 + label.width(&edit.text), y + 3, 1, 12),
                rgb(0xffce68),
            );
        }
        frame.text(
            (field.right() + 10, y + 1),
            "Enter: OK  Esc: Cancel",
            label,
            rgb(0xe4eaf0),
        );
    } else if let Some(text) = hint.or_else(|| hover.map(|j| port_detail(bay, j))) {
        let (font, dy) = if label.width(&text) > width - 16 {
            (Font::Point, 5)
        } else {
            (label, 1)
        };
        frame.text((8, y + dy), &text, font, rgb(0xffce68));
    } else {
        let text = if pane.side == Side::Rear && pane.rear.mixed() {
            "Right TIDY: reset"
        } else if pane.side == Side::Rear && pane.rear.tidy {
            "Right click: detail"
        } else {
            "Ctrl+click  Ctrl+M bundle  Y TRS  Right SPLIT: orientation"
        };
        frame.text((8, y + 1), text, label, rgb(0xb7c7da));
    }
}
