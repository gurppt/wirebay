//! Aseprite dark sheet: named parts and repeat-tiled nine-slice frames.
//! Only the fourteen approved generic parts are imported at build time.
use crate::paint::{Camera, Color, Frame, Rect};
use std::collections::BTreeMap;

const SHEET: &[u8] = include_bytes!("../gfx/aseprite/sheet.rgba");
const SHEET_W: usize = 304;

#[derive(Clone, Copy, serde::Deserialize)]
pub struct Part {
    x: i32,
    y: i32,
    #[serde(default)]
    w: i32,
    #[serde(default)]
    h: i32,
    #[serde(default)]
    w1: i32,
    #[serde(default)]
    w2: i32,
    #[serde(default)]
    w3: i32,
    #[serde(default)]
    h1: i32,
    #[serde(default)]
    h2: i32,
    #[serde(default)]
    h3: i32,
}

pub struct Atlas {
    parts: BTreeMap<String, Part>,
}

impl Atlas {
    pub fn new() -> Result<Self, serde_json::Error> {
        let parts = serde_json::from_str(include_str!("../gfx/aseprite/parts.json"))?;
        Ok(Self { parts })
    }

    fn part(&self, name: &str) -> Part {
        self.parts[name]
    }

    /// Nine-slice at logical size. Edge strips tile; center is independently
    /// filled, or repeats source pixels. The eight border parts never stretch.
    pub fn frame(&self, f: &mut Frame, cam: Camera, name: &str, dst: Rect, center: Option<Color>) {
        let part = self.part(name);
        assert!(part.w2 > 0 && part.h2 > 0);
        if !cam.visible(dst) || dst.w < part.w1 + part.w3 || dst.h < part.h1 + part.h3 {
            return;
        }
        let screen = cam.rect(dst).intersection(cam.viewport).intersection(Rect {
            x: 0,
            y: 0,
            w: f.width,
            h: f.height,
        });
        for sy in screen.y..screen.y + screen.h {
            let ly = (((sy - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32 - dst.y)
                .clamp(0, dst.h - 1);
            let vy = band(ly, dst.h, part.h1, part.h2, part.h3);
            for sx in screen.x..screen.x + screen.w {
                let lx = (((sx - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32 - dst.x)
                    .clamp(0, dst.w - 1);
                let vx = band(lx, dst.w, part.w1, part.w2, part.w3);
                if lx >= part.w1 && lx < dst.w - part.w3 && ly >= part.h1 && ly < dst.h - part.h3 {
                    if let Some(color) = center {
                        f.pixels[(sy * f.width + sx) as usize] = color;
                        continue;
                    }
                }
                pixel(f, sx, sy, part.x + vx, part.y + vy);
            }
        }
    }

    /// Native simple sprite, projected through the same screen/world camera.
    pub fn sprite(&self, f: &mut Frame, cam: Camera, name: &str, x: i32, y: i32) {
        let part = self.part(name);
        let dst = Rect {
            x,
            y,
            w: part.w,
            h: part.h,
        };
        if !cam.visible(dst) {
            return;
        }
        let screen = cam.rect(dst).intersection(cam.viewport).intersection(Rect {
            x: 0,
            y: 0,
            w: f.width,
            h: f.height,
        });
        for sy in screen.y..screen.y + screen.h {
            let ly = (((sy - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32 - y)
                .clamp(0, part.h - 1);
            for sx in screen.x..screen.x + screen.w {
                let lx = (((sx - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32 - x)
                    .clamp(0, part.w - 1);
                pixel(f, sx, sy, part.x + lx, part.y + ly);
            }
        }
    }
}

fn band(pos: i32, total: i32, first: i32, repeat: i32, last: i32) -> i32 {
    if pos < first {
        pos
    } else if pos >= total - last {
        first + repeat + pos - (total - last)
    } else {
        first + (pos - first) % repeat
    }
}

fn pixel(f: &mut Frame, sx: i32, sy: i32, x: i32, y: i32) {
    let src = (y as usize * SHEET_W + x as usize) * 4;
    let alpha = SHEET[src + 3] as u32;
    if alpha == 0 {
        return;
    }
    let rgb = (SHEET[src] as u32) << 16 | (SHEET[src + 1] as u32) << 8 | SHEET[src + 2] as u32;
    let dst = &mut f.pixels[(sy * f.width + sx) as usize];
    if alpha == 255 {
        *dst = rgb;
    } else {
        let inv = 255 - alpha;
        let mix = |shift: u32| {
            (((rgb >> shift & 255) * alpha + (*dst >> shift & 255) * inv + 127) / 255) << shift
        };
        *dst = mix(16) | mix(8) | mix(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_corners_survive_resizing_and_center_can_be_independent() {
        let atlas = Atlas::new().unwrap();
        let cam = Camera {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            viewport: Rect {
                x: 0,
                y: 0,
                w: 200,
                h: 100,
            },
        };
        let mut f = Frame::new(200, 100);
        atlas.frame(
            &mut f,
            cam,
            "button_normal",
            Rect {
                x: 1,
                y: 1,
                w: 30,
                h: 24,
            },
            Some(0x123456),
        );
        atlas.frame(
            &mut f,
            cam,
            "button_normal",
            Rect {
                x: 50,
                y: 1,
                w: 40,
                h: 40,
            },
            Some(0x123456),
        );
        assert_eq!(
            f.pixels[(2 * 200 + 2) as usize],
            f.pixels[(2 * 200 + 51) as usize]
        );
        assert_eq!(f.pixels[(12 * 200 + 16) as usize], 0x123456);
    }
}
