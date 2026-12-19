use crate::{
    draw::{Bitmap, Font, Rect, rgb},
    geometry::Module,
    model::{Device, Side},
    panel,
};

pub fn draw(module: &Module, side: Side) -> Bitmap {
    let bounds = Rect::new(0, 0, module.rect.w, module.rect.h);
    let mut face = panel::chassis(bounds, side, module.device.color(), module.title);
    if module.device == Device::Behringer {
        interface(&mut face, side);
    } else {
        panel::channel_pair(&mut face, side);
        if side == Side::Front {
            // Screen-printed channel controls, not simulation parameters.
            let controls = if module.device == Device::Drawmer {
                ["GATE", "COMP", "PEAK"]
            } else {
                ["THR", "RATIO", "GAIN"]
            };
            for channel in 0..2 {
                for (i, label) in controls.iter().enumerate() {
                    let x = 39 + channel * (bounds.w / 2 - 15) + i as i32 * 40;
                    face.text(
                        (x - Font::Point.width(label) / 2, 36),
                        label,
                        Font::Point,
                        rgb(0xfff2d9),
                    );
                    knob(&mut face, x, 60, (i as i32 + channel) % 3 - 1);
                }
            }
        }
    }
    let (font, y) = if module.device == Device::Behringer && side == Side::Rear {
        (Font::Point, 34)
    } else {
        (Font::Label, 32)
    };
    for (port, jack) in module.ports() {
        let label = port.label();
        let label_x = jack.x + (jack.w - font.width(&label)) / 2;
        face.text((label_x, y), &label, font, rgb(0xf0f6f5));
        panel::socket(&mut face, jack, side);
    }
    face
}

fn interface(face: &mut Bitmap, side: Side) {
    let mut inset = |x, w| {
        face.bevel(
            Rect::new(x, 30, w, 50),
            rgb(0x11192c),
            rgb(0x202c40),
            rgb(0x9a96b2),
        )
    };
    if side == Side::Rear {
        inset(19, 433);
        inset(463, 302);
        face.text((468, 10), "MIC / LINE", Font::Label, rgb(0xf2e5cf));
    } else {
        inset(20, 120);
        inset(569, 195);
        for i in 0..8 {
            let x = 170 + 40 * i;
            face.text(
                (x - 4, 32),
                &(i + 1).to_string(),
                Font::Label,
                rgb(0xfff2d9),
            );
            knob(face, x, 62, i % 3 - 1);
        }
        for (x, label) in [(500, "MIX"), (544, "MAIN")] {
            face.text(
                (x - Font::Label.width(label) / 2, 32),
                label,
                Font::Label,
                rgb(0xfff2d9),
            );
            knob(face, x, 62, 0);
        }
        for x in [600, 690] {
            knob(face, x, 62, -1);
        }
    }
}

fn knob(face: &mut Bitmap, x: i32, y: i32, tilt: i32) {
    for dy in -10..=10 {
        for dx in -10..=10 {
            let color = match dx * dx + dy * dy {
                0..=49 => 0x283345,
                50..=74 if dy < 0 => 0xc4cddd,
                50..=74 => 0x687d93,
                75..=100 => 0x101927,
                _ => continue,
            };
            *face.pixel(x + dx, y + dy) = rgb(color);
        }
    }
    for i in 2..8 {
        face.fill(
            Rect::new(x + tilt * (i / 2) - 1, y - i, 2, 1),
            rgb(0xffdb94),
        );
    }
}
