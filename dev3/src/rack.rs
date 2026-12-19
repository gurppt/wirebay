use crate::{
    camera::Camera,
    draw::{Bitmap, Font, Rect, rgb},
    geometry::{RackGeometry, TITLE},
    panel,
};

pub fn title(name: &str) -> Bitmap {
    let mut image = Bitmap::new((Font::Label.width(name) + 32) as usize, TITLE as usize - 2);
    image.pixels.fill(rgb(0x22394d));
    for y in [1, 10] {
        image.bevel(
            Rect::new(4, y, 16, 7),
            rgb(0xbde2e2),
            rgb(0x678497),
            rgb(0x0b172b),
        );
        image.fill(Rect::new(7, y + 2, 10, 2), rgb(0x162638));
    }
    image.text((28, 1), name, Font::Label, rgb(0xfff5dc));
    image
}

pub fn draw(frame: &mut Bitmap, camera: &Camera, rack: RackGeometry, title: &Bitmap, active: bool) {
    let rect = camera.project(rack.bounds);
    let bar = camera.project(rack.title);
    let rim = if active { 0xffc15d } else { 0x658ba1 };
    frame.bevel(rect, rgb(rim), rgb(0x233349), rgb(0x0a0f1b));
    let well = Rect::new(
        rack.bounds.x + 4,
        rack.title.bottom(),
        rack.bounds.w - 8,
        rack.bounds.h - TITLE - 3,
    );
    frame.bevel(
        camera.project(well),
        rgb(0x070d18),
        rgb(0x0b1423),
        rgb(0x476077),
    );
    frame.bevel(bar, rgb(rim), rgb(0x22394d), rgb(0x060c18));
    let (x, y) = (rack.title.x, rack.title.y);
    let label = camera.project(Rect::new(x + 5, y + 1, 1, 1));
    frame.blit(title, (label.x, label.y));
    for i in 0..4 {
        let grip = Rect::new(x + rack.title.w - 54 + i * 5, y + 5, 3, 10);
        frame.bevel(
            camera.project(grip),
            rgb(0x49667a),
            rgb(0x344c61),
            rgb(0x101c2c),
        );
    }
    let screw = camera.project(Rect::new(x + rack.title.w - 18, y + 5, 10, 10));
    panel::screw(frame, screw.center().0 - 5, screw.center().1 - 5);
}

pub fn outline(frame: &mut Bitmap, camera: &Camera, rect: Rect, color: u32) {
    let r = camera.project(rect);
    for y in [r.y - 2, r.bottom()] {
        frame.fill(Rect::new(r.x - 2, y, r.w + 4, 2), rgb(color));
    }
    for x in [r.x - 2, r.right()] {
        frame.fill(Rect::new(x, r.y, 2, r.h), rgb(color));
    }
}
