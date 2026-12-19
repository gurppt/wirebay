//! Clipped software rasterizer; world primitives share one projection.
pub type Color = u32; // 0x00RRGGBB; native X11 TrueColor conversion in main.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn intersection(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self {
            x,
            y,
            w: (self.x + self.w).min(other.x + other.w).saturating_sub(x),
            h: (self.y + self.h).min(other.y + other.h).saturating_sub(y),
        }
    }
    pub fn visible(self) -> bool {
        self.w > 0 && self.h > 0
    }
}

pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
    clip: Rect,
}

impl Frame {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            width: w,
            height: h,
            pixels: vec![0; (w * h) as usize],
            clip: Rect { x: 0, y: 0, w, h },
        }
    }
    pub fn clip(&mut self, r: Rect) {
        self.clip = r.intersection(Rect {
            x: 0,
            y: 0,
            w: self.width,
            h: self.height,
        });
    }
    pub fn rect(&mut self, r: Rect, color: Color) {
        let r = r.intersection(self.clip);
        if !r.visible() {
            return;
        }
        for y in r.y..r.y + r.h {
            let start = (y * self.width + r.x) as usize;
            self.pixels[start..start + r.w as usize].fill(color);
        }
    }
    pub fn line(&mut self, a: (i32, i32), b: (i32, i32), width: i32, color: Color) {
        let (mut x, mut y) = a;
        let dx = (b.0 - x).abs();
        let dy = -(b.1 - y).abs();
        let sx = if x < b.0 { 1 } else { -1 };
        let sy = if y < b.1 { 1 } else { -1 };
        let mut err = dx + dy;
        let radius = width.max(1);
        loop {
            self.disc(x, y, radius, color);
            if x == b.0 && y == b.1 {
                break;
            }
            let e = 2 * err;
            if e >= dy {
                err += dy;
                x += sx;
            }
            if e <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    pub fn disc(&mut self, x: i32, y: i32, diameter: i32, color: Color) {
        let radius = diameter.max(1) / 2;
        for row in -radius..=radius {
            let half = ((radius * radius - row * row) as f64).sqrt() as i32;
            self.rect(
                Rect {
                    x: x - half,
                    y: y + row,
                    w: 2 * half + 1,
                    h: 1,
                },
                color,
            );
        }
    }
    pub fn frame(&mut self, r: Rect, fill: Color, edge: Color, shine: Color) {
        self.rect(r, edge);
        self.rect(
            Rect {
                x: r.x + 2,
                y: r.y + 2,
                w: r.w - 4,
                h: r.h - 4,
            },
            fill,
        );
        self.rect(
            Rect {
                x: r.x + 1,
                y: r.y + 1,
                w: r.w - 2,
                h: 1,
            },
            shine,
        );
        self.rect(
            Rect {
                x: r.x + 1,
                y: r.y + 1,
                w: 1,
                h: r.h - 2,
            },
            shine,
        );
    }
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub viewport: Rect,
}

impl Camera {
    pub fn world(self, point: (i32, i32)) -> (i32, i32) {
        (
            (f64::from(point.0 - self.viewport.x) / self.zoom + self.x).floor() as i32,
            (f64::from(point.1 - self.viewport.y) / self.zoom + self.y).floor() as i32,
        )
    }

    pub fn point(self, x: f64, y: f64) -> (i32, i32) {
        (
            self.viewport
                .x
                .saturating_add(((x - self.x) * self.zoom).round() as i32),
            self.viewport
                .y
                .saturating_add(((y - self.y) * self.zoom).round() as i32),
        )
    }
    pub fn rect(self, r: Rect) -> Rect {
        let (x, y) = self.point(r.x as f64, r.y as f64);
        let (right, bottom) = self.point((r.x + r.w) as f64, (r.y + r.h) as f64);
        Rect {
            x,
            y,
            w: right.saturating_sub(x),
            h: bottom.saturating_sub(y),
        }
    }
    pub fn visible(self, r: Rect) -> bool {
        self.rect(r).intersection(self.viewport).visible()
    }
    pub fn anchor_zoom(&mut self, screen: (i32, i32), factor: f64) {
        let before = (
            (screen.0 - self.viewport.x) as f64 / self.zoom + self.x,
            (screen.1 - self.viewport.y) as f64 / self.zoom + self.y,
        );
        self.zoom = (self.zoom * factor).clamp(0.35, 3.0);
        self.x = before.0 - (screen.0 - self.viewport.x) as f64 / self.zoom;
        self.y = before.1 - (screen.1 - self.viewport.y) as f64 / self.zoom;
    }
}

pub fn box_world(f: &mut Frame, cam: Camera, r: Rect, fill: Color, edge: Color, shine: Color) {
    if cam.visible(r) {
        f.frame(cam.rect(r), fill, edge, shine);
    }
}
pub fn rect_world(f: &mut Frame, cam: Camera, r: Rect, color: Color) {
    if cam.visible(r) {
        f.rect(cam.rect(r), color);
    }
}
#[derive(Clone, Copy)]
pub enum Face {
    Title,
    Body,
    Micro,
    Alt,
}
impl Face {
    pub fn font(self) -> &'static crate::font::Font {
        match self {
            Self::Title => &crate::font::UNSCII16,
            Self::Body => &crate::font::COZETTE,
            Self::Micro => &crate::font::UNSCII8,
            Self::Alt => &crate::font::UNSCII8_ALT,
        }
    }
}
pub fn text(
    f: &mut Frame,
    cam: Camera,
    pos: (i32, i32),
    s: &str,
    face: Face,
    max_width: i32,
    color: Color,
) {
    let min_zoom = match face {
        Face::Title => 0.4,
        Face::Body => 0.55,
        Face::Micro | Face::Alt => 0.65,
    };
    if cam.zoom < min_zoom {
        return;
    }
    crate::font::draw(f, cam, pos, s, face.font(), max_width, color);
}

pub fn caption(f: &mut Frame, cam: Camera, rect: Rect, s: &str, face: Face, color: Color) {
    let font = face.font();
    let width = rect.w - 8;
    let capacity = (rect.h / font.height).max(0) as usize;
    if width <= 0 || !cam.visible(rect) {
        return;
    }
    let lines = || font.lines(s, width).take(capacity);
    let top = rect.y + (rect.h - lines().count() as i32 * font.height) / 2;
    for (i, line) in lines().enumerate() {
        let x = rect.x + (rect.w - font.width(line)).max(0) / 2;
        text(
            f,
            cam,
            (x, top + i as i32 * font.height),
            line,
            face,
            width,
            color,
        );
    }
}
pub fn screen_text(f: &mut Frame, x: i32, y: i32, s: &str, face: Face, max: i32, color: Color) {
    text(
        f,
        Camera {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            viewport: Rect {
                x: 0,
                y: 0,
                w: f.width,
                h: f.height,
            },
        },
        (x, y),
        s,
        face,
        max,
        color,
    );
}

pub fn curve(
    f: &mut Frame,
    cam: Camera,
    points: [(i32, i32); 4],
    diameter: i32,
    color: Color,
    highlight: Color,
) {
    let points = points.map(|(x, y)| cam.point(x.into(), y.into()));
    let width = (diameter as f64 * cam.zoom).round().max(1.0) as i32;
    let (left, top, right, bottom) = points.iter().fold(
        (i32::MAX, i32::MAX, i32::MIN, i32::MIN),
        |(left, top, right, bottom), &(x, y)| {
            (left.min(x), top.min(y), right.max(x), bottom.max(y))
        },
    );
    if right.saturating_add(width) < f.clip.x
        || left.saturating_sub(width) >= f.clip.x + f.clip.w
        || bottom.saturating_add(width) < f.clip.y
        || top.saturating_sub(width) >= f.clip.y + f.clip.h
    {
        return;
    }
    // Same cubic control points can later serve point-to-curve hit testing.
    let p = |t: f64| {
        let u = 1.0 - t;
        let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let x: f64 = points
            .iter()
            .zip(weights)
            .map(|(p, w)| p.0 as f64 * w)
            .sum();
        let y: f64 = points
            .iter()
            .zip(weights)
            .map(|(p, w)| p.1 as f64 * w)
            .sum();
        (x.round() as i32, y.round() as i32)
    };
    let distance =
        |a: (i32, i32), b: (i32, i32)| a.0.abs_diff(b.0) as u64 + a.1.abs_diff(b.1) as u64;
    let steps =
        (points.windows(2).map(|p| distance(p[0], p[1])).sum::<u64>() / 4).clamp(16, 400) as usize;
    let mut samples = [(0, 0); 401];
    for (i, sample) in samples[..=steps].iter_mut().enumerate() {
        *sample = p(i as f64 / steps as f64);
    }
    // Draw each complete layer before the next, otherwise later outlines
    // cut through earlier colored segments on the same curve.
    for layer in 0..3 {
        if layer == 2 && width < 4 {
            break;
        }
        for pair in samples[..=steps].windows(2) {
            let (prev, next) = (pair[0], pair[1]);
            if next.0.abs_diff(prev.0) < f.width as u32
                && next.1.abs_diff(prev.1) < f.height as u32
                && prev.0.max(next.0).saturating_add(width) >= f.clip.x
                && prev.1.max(next.1).saturating_add(width) >= f.clip.y
                && prev.0.min(next.0).saturating_sub(width) < f.clip.x + f.clip.w
                && prev.1.min(next.1).saturating_sub(width) < f.clip.y + f.clip.h
            {
                match layer {
                    0 => f.line(prev, next, width + 2, 0x080f1c),
                    1 => f.line(prev, next, width, color),
                    _ => f.line(
                        (prev.0 - 1, prev.1 - 1),
                        (next.0 - 1, next.1 - 1),
                        1,
                        highlight,
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clip_never_writes_outside_viewport() {
        let mut frame = Frame::new(8, 8);
        frame.clip(Rect {
            x: 2,
            y: 2,
            w: 2,
            h: 2,
        });
        frame.rect(
            Rect {
                x: -30,
                y: -30,
                w: 100,
                h: 100,
            },
            5,
        );
        frame.rect(
            Rect {
                x: 200,
                y: 7,
                w: 10,
                h: 10,
            },
            7,
        );
        assert_eq!(frame.pixels.iter().filter(|&&p| p == 5).count(), 4);
        assert!(!frame.pixels.contains(&7));
    }
    #[test]
    fn camera_zoom_keeps_pointer_world_anchor() {
        let mut cam = Camera {
            x: 10.0,
            y: 12.0,
            zoom: 1.0,
            viewport: Rect {
                x: 180,
                y: 80,
                w: 500,
                h: 400,
            },
        };
        cam.anchor_zoom((300, 240), 1.25);
        assert_eq!(cam.point(130.0, 172.0), (300, 240));
    }
}
