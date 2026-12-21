use crate::{
    camera::Camera,
    draw::{Bitmap, Point, Rect, rgb},
    geometry::Layout,
    model::{Jack, Row},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cable {
    pub id: u64,
    pub a: Jack,
    pub b: Jack,
    pub color: usize,
}

impl Cable {
    pub fn touches(self, jack: Jack) -> bool {
        self.a == jack || self.b == jack
    }
}

// Jacket shadow, pigment and light. Independent of panel identities.
pub const JACKETS: [[u32; 3]; 4] = [
    [0x982e27, 0xf46548, 0xffb875],
    [0x13578b, 0x339ce5, 0x9fe5ff],
    [0x886320, 0xf5b632, 0xffed8b],
    [0x157666, 0x43cca0, 0xb7ffe0],
];

pub type Coord = (f64, f64);
pub const SAMPLES: usize = 65;
pub type Path = [Coord; SAMPLES];

// As in Wirebay's cord_world, compute the cubic and its slack before projection.
// Drop alongside the lower panel before turning back up into its socket.
fn curve(layout: &Layout, a: Point, b: Point) -> [Coord; SAMPLES] {
    let (a, b) = if (a.1, a.0) <= (b.1, b.0) {
        (a, b)
    } else {
        (b, a)
    };
    let (x, y) = (a.0 as f64, a.1 as f64);
    let (u, v) = (b.0 as f64, b.1 as f64);
    let (dx, dy) = (u - x, v - y);
    let span = dx.hypot(dy);
    let slack = (span * 0.32).clamp(22., 108.);
    // Keep a full loop near vertical, then change sides continuously.
    let bow = (dy * 0.50).min(136.) * (1. - (dx - dy * 0.25) / 72.).clamp(-1., 1.)
        / (1. + (dx.abs() - dy).max(0.) / 180.);
    let c = (x + bow, y + dy * 0.52 + slack);
    let d = (u + bow * 0.16, v + slack);
    // Fan out from the two sockets flanking a strip name. Blend back into
    // the hanging curve beyond the strip, without moving either plug.
    let mut clearance = 0.;
    if let Some(bay) = layout
        .modules
        .iter()
        .find(|m| m.device.is_bay() && m.rect.contains(a))
        && let local = (a.0 - bay.rect.x, a.1 - bay.rect.y)
        && local.1 == layout.socket(Row::Bottom, 1).center().1
        && let Some(section) = layout
            .sections
            .iter()
            .find(|s| s.rect.y > local.1 && (s.rect.center().0 - local.0).abs() == layout.pitch / 2)
    {
        let outward = (local.0 - section.rect.center().0).signum() as f64;
        let drop = f64::from(section.rect.center().1 - local.1);
        clearance = (outward * 13. - bow * drop / (c.1 - y)) * (dy / 96.).min(1.);
    }
    std::array::from_fn(|i| {
        let t = i as f64 / (SAMPLES - 1) as f64;
        let s = 1. - t;
        let cubic = |a, c, d, b| a * s * s * s + 3. * s * t * (c * s + d * t) + b * t * t * t;
        let py = cubic(y, c.1, d.1, v);
        let f = ((py - y) / 84.).min(1.);
        let shift = clearance * 6.75 * f * (1. - f).powi(2) * s;
        (cubic(x, c.0, d.0, u) + shift, py)
    })
}

pub fn internal(camera: &Camera, layout: &Layout, a: Point, b: Point) -> Path {
    let mut path = curve(layout, a, b).map(|p| camera.screen(p));
    if (a.1, a.0) > (b.1, b.0) {
        path.reverse();
    }
    path
}

// Each half terminates at the same divider coordinate. Neither its shape nor
// its thickness depends on the other camera, even if a plug leaves the view.
pub fn span(start: Coord, seam: Point, stacked: bool) -> Path {
    let (x, y) = start;
    let (u, v) = (f64::from(seam.0), f64::from(seam.1));
    let slack = ((u - x).hypot(v - y) * 0.24).clamp(16., 92.);
    std::array::from_fn(|i| {
        let t = i as f64 / (SAMPLES - 1) as f64;
        let s = 1. - t;
        let smooth = t * t * (3. - 2. * t);
        let dx = if stacked { smooth } else { t * t * (2. - t) };
        let dy = if stacked { t } else { smooth };
        (x + (u - x) * dx, y + (v - y) * dy + 4. * slack * t * s * s)
    })
}

pub fn crossing((x, y): Point, stacked: bool) -> [Coord; 2] {
    let (x, y) = (f64::from(x), f64::from(y));
    let (dx, dy) = if stacked { (0., 4.) } else { (4., 0.) };
    [(x - dx, y - dy), (x + dx, y + dy)]
}

pub const MIXED: usize = JACKETS.len();

pub fn jacket(color: usize) -> [u32; 3] {
    if color == MIXED {
        [0x424e66, 0x8296ae, 0xc3d3de]
    } else {
        JACKETS[color]
    }
}

pub fn stroke(frame: &mut Bitmap, path: &[Coord], scale: f64, color: usize, selected: bool) {
    let [shade, jacket, light] = jacket(color);
    let rim = if selected { 2. } else { 0. };
    let radius = 4. * scale + rim;
    // Only the first segment needs a start cap: all subsequent ones already
    // have the previous end cap. Paint in cable order, including at crossings.
    for (i, pair) in path.windows(2).enumerate() {
        let [(x, y), (u, v)] = [pair[0], pair[1]];
        let (dx, dy) = (u - x, v - y);
        let length2 = (dx * dx + dy * dy).max(0.001);
        let pad = radius + 1.;
        let bounds = Rect::new(
            (x.min(u) - pad).floor() as i32,
            (y.min(v) - pad).floor() as i32,
            (dx.abs() + pad * 2.).ceil() as i32 + 1,
            (dy.abs() + pad * 2.).ceil() as i32 + 1,
        )
        .intersect(frame.clip());
        for py in bounds.y..bounds.bottom() {
            for px in bounds.x..bounds.right() {
                let (rx, ry) = (px as f64 + 0.5 - x, py as f64 + 0.5 - y);
                let along = rx * dx + ry * dy;
                if i != 0 && along <= 0. {
                    continue;
                }
                let t = (along / length2).clamp(0., 1.);
                let (nx, ny) = (rx - t * dx, ry - t * dy);
                let dist = nx * nx + ny * ny;
                if dist > radius * radius {
                    continue;
                }
                let r2 = dist / (scale * scale);
                let highlight = (nx + ny * 0.8) / scale;
                let ink = if r2 > 16. {
                    0xfff0a2
                } else if r2 > 10. {
                    0x0b101a
                } else if r2 > 6.5 || highlight > 1.6 {
                    shade
                } else if (-2.2..-0.8).contains(&highlight) {
                    light
                } else {
                    jacket
                };
                *frame.pixel(px, py) = rgb(ink);
            }
        }
    }
}

pub fn plug(frame: &mut Bitmap, p: Coord, scale: f64, color: usize) {
    let [shade, jacket, light] = JACKETS[color % JACKETS.len()];
    for (r, ink) in [
        (8., 0x090f1a),
        (7., 0xc3cdd0),
        (6., shade),
        (5., jacket),
        (2.5, light),
    ] {
        disc(frame, p, r * scale, ink);
    }
}

pub fn highlight(frame: &mut Bitmap, camera: &Camera, layout: &Layout, jack: Jack, valid: bool) {
    let (x, y) = layout.anchor(jack);
    let center = camera.screen((x as f64, y as f64));
    let ink = if valid { 0xffcf5a } else { 0xff5952 };
    let r = camera.scale() * 13.;
    for dy in -(r.ceil() as i32)..=r.ceil() as i32 {
        for dx in -(r.ceil() as i32)..=r.ceil() as i32 {
            let px = center.0 as i32 + dx;
            let py = center.1 as i32 + dy;
            let dist = (px as f64 + 0.5 - center.0).hypot(py as f64 + 0.5 - center.1);
            if (10. * camera.scale()..r).contains(&dist) && frame.clip().contains((px, py)) {
                *frame.pixel(px, py) = rgb(ink);
            }
        }
    }
}

pub fn disc(frame: &mut Bitmap, (x, y): Coord, radius: f64, ink: u32) {
    for py in (y - radius - 0.5).ceil() as i32..(y + radius - 0.5).ceil() as i32 {
        let dy = py as f64 + 0.5 - y;
        let half = (radius * radius - dy * dy).sqrt();
        let left = (x - half - 0.5).ceil() as i32;
        let right = (x + half - 0.5).ceil() as i32;
        frame.fill(Rect::new(left, py, right - left, 1), rgb(ink));
    }
}
