//! Clipped software rasterizer; world primitives share one projection.
mod curve;
pub use curve::curve;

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
    pub fn clipped(&self, rect: Rect) -> Rect {
        rect.intersection(self.clip)
    }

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
    pub fn frame(&mut self, r: Rect, fill: Color, edge: Color, shine: Color) {
        frame_parts(r, fill, edge, shine, |r, color| self.rect(r, color));
    }
}

pub fn blend(dst: Color, src: Color, alpha: u32) -> Color {
    let inv = 255 - alpha;
    let mix = |shift: u32| {
        (((src >> shift & 255) * alpha + (dst >> shift & 255) * inv + 127) / 255) << shift
    };
    mix(16) | mix(8) | mix(0)
}

fn frame_parts(r: Rect, fill: Color, edge: Color, shine: Color, mut rect: impl FnMut(Rect, Color)) {
    rect(r, edge);
    rect(
        Rect {
            x: r.x + 2,
            y: r.y + 2,
            w: r.w - 4,
            h: r.h - 4,
        },
        fill,
    );
    rect(
        Rect {
            x: r.x + 1,
            y: r.y + 1,
            w: r.w - 2,
            h: 1,
        },
        shine,
    );
    rect(
        Rect {
            x: r.x + 1,
            y: r.y + 1,
            w: 1,
            h: r.h - 2,
        },
        shine,
    );
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub viewport: Rect,
}

impl Camera {
    pub fn sample_x(self, x: i32) -> f64 {
        (f64::from(x - self.viewport.x) + 0.5) / self.zoom + self.x
    }

    pub fn sample_y(self, y: i32) -> f64 {
        (f64::from(y - self.viewport.y) + 0.5) / self.zoom + self.y
    }

    pub fn world(self, point: (i32, i32)) -> (i32, i32) {
        (
            self.sample_x(point.0).floor() as i32,
            self.sample_y(point.1).floor() as i32,
        )
    }

    pub fn point(self, x: f64, y: f64) -> (i32, i32) {
        (
            self.viewport
                .x
                .saturating_add(((x + 0.5 - self.x) * self.zoom).floor() as i32),
            self.viewport
                .y
                .saturating_add(((y + 0.5 - self.y) * self.zoom).floor() as i32),
        )
    }
    pub fn rect(self, r: Rect) -> Rect {
        // A logical half-open interval owns precisely the screen pixels
        // whose centers land inside it, including on negative coordinates.
        let edge = |coord: i32, origin: f64, offset: i32| {
            offset.saturating_add(((f64::from(coord) - origin) * self.zoom - 0.5).ceil() as i32)
        };
        let x = edge(r.x, self.x, self.viewport.x);
        let y = edge(r.y, self.y, self.viewport.y);
        let right = edge(r.x + r.w, self.x, self.viewport.x);
        let bottom = edge(r.y + r.h, self.y, self.viewport.y);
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
        let before = (self.sample_x(screen.0), self.sample_y(screen.1));
        self.zoom = (self.zoom * factor).clamp(0.35, 3.0);
        self.x = before.0 - (f64::from(screen.0 - self.viewport.x) + 0.5) / self.zoom;
        self.y = before.1 - (f64::from(screen.1 - self.viewport.y) + 0.5) / self.zoom;
    }
}

pub fn box_world(f: &mut Frame, cam: Camera, r: Rect, fill: Color, edge: Color, shine: Color) {
    if cam.visible(r) {
        frame_parts(r, fill, edge, shine, |r, color| {
            rect_world(f, cam, r, color)
        });
    }
}
pub fn rect_world(f: &mut Frame, cam: Camera, r: Rect, color: Color) {
    f.rect(cam.rect(r).intersection(cam.viewport), color);
}

pub fn plug_mark(f: &mut Frame, cam: Camera, x: i32, y: i32, color: Color) {
    rect_world(
        f,
        cam,
        Rect {
            x: x + 7,
            y: y - 5,
            w: 4,
            h: 4,
        },
        color,
    );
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

    #[test]
    fn projected_edges_match_pointer_samples() {
        let viewport = Rect {
            x: 17,
            y: 29,
            w: 60,
            h: 48,
        };
        let rect = Rect {
            x: -9,
            y: -3,
            w: 25,
            h: 8,
        };
        for zoom in [0.35, 0.68, 0.85, 1.0, 1.34, 2.0] {
            let cam = Camera {
                x: -5.75,
                y: -10.125,
                zoom,
                viewport,
            };
            for y in viewport.y..viewport.y + viewport.h {
                for x in viewport.x..viewport.x + viewport.w {
                    let point = (x, y);
                    assert_eq!(
                        cam.rect(rect).contains(point),
                        rect.contains(cam.world(point))
                    );
                }
            }
        }
    }

    #[test]
    fn integer_zoom_magnifies_native_glyphs_and_cable_layers() {
        let draw = |zoom, size| {
            let mut f = Frame::new(size, size);
            let cam = Camera {
                x: 0.,
                y: 0.,
                zoom,
                viewport: Rect {
                    x: 0,
                    y: 0,
                    w: size,
                    h: size,
                },
            };
            curve(
                &mut f,
                cam,
                [(5, 25), (22, 38), (37, 5), (46, 28)],
                4,
                0xaa00cc,
                0xfffeef,
            );
            text(&mut f, cam, (2, 1), "×12", Face::Body, 26, 0xffffff);
            f.pixels
        };
        let native = draw(1., 50);
        let doubled = draw(2., 100);
        for y in 0..100 {
            for x in 0..100 {
                assert_eq!(doubled[y * 100 + x], native[(y / 2) * 50 + x / 2]);
            }
        }
    }
}
