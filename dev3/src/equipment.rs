use crate::{
    draw::{Bitmap, Font, Rect, rgb},
    geometry::Module,
    model::{Device, Side},
    panel,
};

pub fn draw(module: &Module, side: Side) -> Bitmap {
    let bounds = Rect::new(0, 0, module.rect.w, module.rect.h);
    let mut face = panel::chassis(bounds, side, module.device.color(), module.title);
    panel::channel_pair(&mut face, side);
    match side {
        Side::Rear => {
            for (port, jack) in module.ports() {
                let label_x = jack.x + (jack.w - Font::Label.width(port.label())) / 2;
                face.text((label_x, 32), port.label(), Font::Label, rgb(0xf0f6f5));
                panel::socket(&mut face, jack, side);
            }
        }
        Side::Front => {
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
    face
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
