use crate::{
    draw::{Bitmap, Font, Rect, rgb},
    model::Side,
};

pub const SOCKET: i32 = 24;
const TRS: &[u8; 1024] = include_bytes!("../assets/port-trs.rgba");

fn tag_font(width: i32, name: &str) -> Font {
    if (width < 200 && name.len() > 5) || (width < 300 && name.len() > 8) {
        Font::Point
    } else {
        Font::Label
    }
}

pub fn tag_rect(bounds: Rect, name: &str) -> Rect {
    let width = (tag_font(bounds.w, name).width(name) + 10).max(32);
    Rect::new(bounds.right() - 21 - width, bounds.y + 7, width, 20)
}

pub fn chassis(bounds: Rect, side: Side, body: u32, title: &str, tag: Option<&str>) -> Bitmap {
    let (w, h) = (bounds.w, bounds.h);
    let mut face = Bitmap::new(w as usize, h as usize);
    let (rim, shade) = match side {
        Side::Front => (0xa5ccda, 0x25394f),
        Side::Rear => (0x98a9c5, 0x272d43),
    };
    face.fill(bounds, rgb(0x080e1c));
    face.bevel(
        Rect::new(1, 1, w - 2, h - 2),
        rgb(rim),
        rgb(body),
        rgb(shade),
    );
    face.bevel(
        Rect::new(2, 2, w - 4, h - 4),
        rgb(0x667f96),
        rgb(body),
        rgb(0x71879a),
    );
    for x in [6, w - 16] {
        for y in [6, h - 16] {
            screw(&mut face, x, y);
        }
    }

    let mut available = w - 42;
    if let Some(name) = tag {
        let rect = tag_rect(bounds, name);
        available = rect.x - 27;
        let font = tag_font(w, name);
        let y = if matches!(font, Font::Point) { 13 } else { 9 };
        face.bevel(rect, rgb(0x152037), rgb(0x233349), rgb(0x93afbf));
        face.text(
            (rect.center().0 - font.width(name) / 2, y),
            name,
            font,
            rgb(0xffda83),
        );
    }
    let font = if Font::Title.width(title) <= available {
        Font::Title
    } else if Font::CompactTitle.width(title) <= available {
        Font::CompactTitle
    } else {
        Font::Label
    };
    face.text((24, 10), title, font, rgb(0x112131));
    face.text((23, 8), title, font, rgb(0xfff4dc));
    face
}

pub fn channel_pair(face: &mut Bitmap, side: Side, meter: bool) {
    let Rect { w, h, .. } = face.bounds();
    match side {
        Side::Front if meter => {
            // Screen-printed twin scale, not a live meter.
            for (i, color) in [0x73ebc9, 0x73ebc9, 0x73ebc9, 0xffc763, 0xffc763, 0xfa8174]
                .into_iter()
                .enumerate()
            {
                for y in [13, 19] {
                    face.fill(Rect::new(w - 47 + i as i32 * 4, y, 3, 4), rgb(color));
                }
            }
        }
        Side::Front => {}
        Side::Rear => {
            if meter {
                for i in 0..6 {
                    face.fill(Rect::new(w - 47 + i * 4, 13, 2, 10), rgb(0x192132));
                }
            }
            face.bevel(
                Rect::new(20, 30, w - 40, h - 36),
                rgb(0x11192c),
                rgb(0x202c40),
                rgb(0x73859f),
            );
        }
    }
    face.fill(Rect::new(w / 2 - 1, 36, 1, 36), rgb(0x1b2b40));
    face.fill(Rect::new(w / 2, 36, 1, 36), rgb(0x61778e));
}

pub fn screw(face: &mut Bitmap, x: i32, y: i32) {
    face.fill(Rect::new(x, y + 2, 10, 6), rgb(0x142031));
    face.fill(Rect::new(x + 2, y, 6, 10), rgb(0x142031));
    face.bevel(
        Rect::new(x + 1, y + 1, 8, 8),
        rgb(0xe4eff1),
        rgb(0x94a9bc),
        rgb(0x52667c),
    );
    face.fill(Rect::new(x + 4, y + 2, 2, 6), rgb(0x18263a));
    face.fill(Rect::new(x + 2, y + 4, 6, 2), rgb(0x18263a));
}

pub fn socket(face: &mut Bitmap, jack: Rect, side: Side) {
    // Sample the atlas's 14×14 painted area inside a two-pixel outline.
    // Its three swatches identify the metal, well and projected centre.
    let source = |p: i32| (1 + ((p - 2) * 2 + 1) * 14 / (2 * (SOCKET - 4))).clamp(0, 15);
    for y in 0..SOCKET {
        for x in 0..SOCKET {
            let dx = x * 2 + 1 - SOCKET;
            let dy = y * 2 + 1 - SOCKET;
            let radius_sq = dx * dx + dy * dy;
            if radius_sq > SOCKET * SOCKET {
                continue;
            }
            let index = (source(y) * 16 + source(x)) as usize * 4;
            let color = match TRS[index] {
                177 if radius_sq <= 15 * 15 => 0x0b1626,
                177 if y < 9 => 0xfff8e6,
                177 if y < 16 => 0xd1dde0,
                177 => 0x8c9fad,
                84 if side == Side::Front && radius_sq <= 6 * 6 => 0x41e0d1,
                84 => 0x050a14,
                27 => 0x0b1626,
                _ => 0x070c17,
            };
            *face.pixel(jack.x + x, jack.y + y) = rgb(color);
        }
    }
}
