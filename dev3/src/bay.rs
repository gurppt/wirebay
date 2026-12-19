use crate::{
    draw::{Bitmap, Font, Rect, rgb},
    geometry::Layout,
    model::{Bay, Device, Mode, PAIRS, Row},
    panel,
};

pub fn draw(bay: &Bay, layout: &Layout) -> Bitmap {
    let w = layout.bay.w;
    let bounds = Rect::new(0, 0, w, layout.bay.h);
    let mut face = panel::chassis(
        bounds,
        layout.side,
        Device::Samson.color(),
        "Samson S-Patch Plus",
    );
    for (offset, mode, text) in [
        (264, Mode::Normal, "Normal"),
        (177, Mode::Half, "Half"),
        (105, Mode::Thru, "Thru"),
    ] {
        let x = w - offset;
        switch(&mut face, x, 18, mode);
        face.text((x + 12, 10), text, Font::Label, rgb(0xf1ebda));
    }

    face.bevel(
        Rect::new(29, 32, w - 58, 181),
        rgb(0x0b1626),
        rgb(0x202e41),
        rgb(0x8294a7),
    );
    face.fill(Rect::new(31, 55, w - 62, 18), rgb(0x101d30));
    face.fill(Rect::new(31, 117, w - 62, 28), rgb(0x152335));
    for (y, letter) in [(89, "T"), (174, "B")] {
        face.bevel(
            Rect::new(7, y - 10, 18, 20),
            rgb(0xfff4da),
            rgb(0xe4d2ad),
            rgb(0x132033),
        );
        face.text((12, y - 8), letter, Font::Label, rgb(0x16263a));
    }
    for section in &layout.sections {
        let rect = section.rect;
        let name = &bay.names[section.device as usize];
        face.bevel(
            rect,
            rgb(0x8fa0ab),
            rgb(section.device.color()),
            rgb(0x0b1421),
        );
        face.text(
            (rect.center().0 - Font::Label.width(name) / 2, rect.y + 2),
            name,
            Font::Label,
            rgb(0xfff5df),
        );
        if rect.x > 33 {
            let y = if rect.y < 100 { 74 } else { 146 };
            face.fill(Rect::new(rect.x - 2, y, 1, 42), rgb(0x536477));
        }
    }
    for n in 1..=PAIRS {
        let x = layout.x(n);
        face.text((x - 8, 56), &format!("{n:02}"), Font::Label, rgb(0xe4eaf0));
        switch(&mut face, x, layout.switch(n).center().1, bay.modes[n - 1]);
        for (row, y) in [(Row::Top, 105), (Row::Bottom, 149)] {
            let point = &bay.rows[row as usize][n - 1].point;
            face.text(
                (x - Font::Point.width(point) / 2, y),
                point,
                Font::Point,
                rgb(0xe7edf1),
            );
            panel::socket(&mut face, layout.socket(row, n), layout.side);
        }
    }
    face
}

fn switch(face: &mut Bitmap, x: i32, y: i32, mode: Mode) {
    let (shift, color) = match mode {
        Mode::Normal => (-6, 0x70decb),
        Mode::Half => (0, 0xf0bb65),
        Mode::Thru => (6, 0xb0becf),
    };
    face.bevel(
        Rect::new(x - 5, y - 11, 10, 22),
        rgb(0x080f1c),
        rgb(0x0b1420),
        rgb(0x536881),
    );
    for dy in [-6, 0, 6] {
        face.fill(Rect::new(x + 6, y + dy, 3, 1), rgb(0x8291a3));
    }
    face.bevel(
        Rect::new(x - 6, y + shift - 3, 12, 7),
        rgb(0xeef1dc),
        rgb(color),
        rgb(0x080c15),
    );
    face.fill(Rect::new(x - 4, y + shift, 7, 1), rgb(0x435268));
}
