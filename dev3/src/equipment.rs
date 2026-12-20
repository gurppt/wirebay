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
            for (x, label) in [(22, "CHANNEL 1"), (bounds.w / 2 + 11, "CHANNEL 2")] {
                let width = bounds.w / 2 - 33;
                face.text(
                    (x + (width - Font::Label.width(label)) / 2, 33),
                    label,
                    Font::Label,
                    rgb(0xfff2d9),
                );
                meter(&mut face, x, 53, width, 10);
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
        inset(604, 160);
        inset(160, 424);
        face.text((177, 47), "MAIN OUT", Font::Label, rgb(0xfff2d9));
        for (y, label) in [(36, "L"), (57, "R")] {
            face.text((262, y), label, Font::Label, rgb(0xd1dde0));
            meter(face, 278, y, 288, 24);
        }
    }
}

// Printed scales, independent of any audio state.
fn meter(face: &mut Bitmap, x: i32, y: i32, w: i32, count: i32) {
    face.bevel(
        Rect::new(x, y, w, 17),
        rgb(0x11192c),
        rgb(0x142034),
        rgb(0x8294aa),
    );
    for i in 0..count {
        let ink = match i * 10 / count {
            0..=5 => 0x73ebc9,
            6..=8 => 0xffc763,
            _ => 0xfa8174,
        };
        let left = i * (w - 8) / count;
        let right = (i + 1) * (w - 8) / count;
        face.fill(
            Rect::new(x + 5 + left, y + 5, right - left - 2, 7),
            rgb(ink),
        );
    }
}
