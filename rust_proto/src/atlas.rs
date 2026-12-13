//! Editable Wirebay RGBA atlas: named parts and repeat-tiled nine-slice frames.
use crate::paint::{Camera, Color, Frame, Rect};
use std::{collections::BTreeMap, error::Error, path::Path};

const SHEET_W: usize = 512;
const SHEET_H: usize = 512;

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
    #[serde(default)]
    pivot_x: i32,
    #[serde(default)]
    pivot_y: i32,
}

pub struct Atlas {
    parts: BTreeMap<String, Part>,
    pixels: Vec<u8>,
}

impl Atlas {
    pub fn load(dir: &Path) -> Result<Self, Box<dyn Error>> {
        let parts: BTreeMap<String, Part> =
            serde_json::from_slice(&std::fs::read(dir.join("wirebay.json"))?)?;
        let pixels = std::fs::read(dir.join("wirebay.rgba"))?;
        if pixels.len() != SHEET_W * SHEET_H * 4 {
            return Err("atlas must be 512x512 RGBA".into());
        }
        for name in [
            "frame.window",
            "button.normal",
            "button.selected",
            "tab.normal",
            "tab.active",
            "field.normal",
            "scrollbar.track",
            "scrollbar.thumb",
            "check.selected",
            "icon.search",
            "port.trs",
            "plug.trs",
        ] {
            if !parts.contains_key(name) {
                return Err(format!("missing atlas part {name}").into());
            }
        }
        for (name, p) in &parts {
            let w = if p.w2 > 0 { p.w1 + p.w2 + p.w3 } else { p.w };
            let h = if p.h2 > 0 { p.h1 + p.h2 + p.h3 } else { p.h };
            if w <= 0
                || h <= 0
                || p.x < 0
                || p.y < 0
                || p.x + w > SHEET_W as i32
                || p.y + h > SHEET_H as i32
                || (p.w2 > 0) != (p.h2 > 0)
                || (p.w2 > 0 && (p.w1 <= 0 || p.w3 <= 0 || p.h1 <= 0 || p.h3 <= 0))
            {
                return Err(format!("invalid atlas part {name}").into());
            }
        }
        Ok(Self { parts, pixels })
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
                self.pixel(f, sx, sy, part.x + vx, part.y + vy);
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
                self.pixel(f, sx, sy, part.x + lx, part.y + ly);
            }
        }
    }

    /// Position a connector or indicator using the pivot exported by Aseprite.
    pub fn sprite_at_pivot(&self, f: &mut Frame, cam: Camera, name: &str, x: i32, y: i32) {
        let part = self.part(name);
        self.sprite(f, cam, name, x - part.pivot_x, y - part.pivot_y);
    }

    fn pixel(&self, f: &mut Frame, sx: i32, sy: i32, x: i32, y: i32) {
        let src = (y as usize * SHEET_W + x as usize) * 4;
        let alpha = self.pixels[src + 3] as u32;
        if alpha == 0 {
            return;
        }
        let rgb = (self.pixels[src] as u32) << 16
            | (self.pixels[src + 1] as u32) << 8
            | self.pixels[src + 2] as u32;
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_corners_survive_resizing_and_center_can_be_independent() {
        let atlas =
            Atlas::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("gfx/wirebay")).unwrap();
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
            "button.normal",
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
            "button.normal",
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

    #[test]
    fn pivot_repositions_connectors_without_widget_coordinates() {
        let atlas =
            Atlas::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("gfx/wirebay")).unwrap();
        let cam = Camera {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            viewport: Rect {
                x: 0,
                y: 0,
                w: 40,
                h: 40,
            },
        };
        let mut a = Frame::new(40, 40);
        let mut b = Frame::new(40, 40);
        atlas.sprite_at_pivot(&mut a, cam, "port.trs", 20, 20);
        atlas.sprite(&mut b, cam, "port.trs", 12, 12);
        assert_eq!(a.pixels, b.pixels);
    }
}
