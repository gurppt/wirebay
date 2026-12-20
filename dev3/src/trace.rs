//! A single traversal in painter's order for both painting and picking.
use crate::{
    cable::{self, Coord, JACKETS},
    draw::{Bitmap, Font, Point, Rect, rgb},
};

#[derive(Clone, Copy)]
pub struct Ink {
    pub id: u64,
    pub color: usize,
    pub selected: bool,
}

pub enum Trace<'a> {
    Paint(&'a mut Bitmap),
    Pick { point: Point, hit: Option<u64> },
}

impl Trace<'_> {
    pub fn path(&mut self, clip: Rect, path: &[Coord], width: f64, ink: Ink) {
        match self {
            Self::Paint(frame) => {
                frame.set_clip(clip);
                cable::stroke(frame, path, width, ink.color, ink.selected);
            }
            Self::Pick { point, hit } if clip.contains(*point) => {
                let (x, y) = (point.0 as f64 + 0.5, point.1 as f64 + 0.5);
                if path.windows(2).any(|p| {
                    let (dx, dy) = (p[1].0 - p[0].0, p[1].1 - p[0].1);
                    let (rx, ry) = (x - p[0].0, y - p[0].1);
                    let t = ((rx * dx + ry * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0., 1.);
                    (rx - dx * t).powi(2) + (ry - dy * t).powi(2) <= (4. * width + 2.).powi(2)
                }) {
                    *hit = Some(ink.id);
                }
            }
            _ => {}
        }
    }

    pub fn plug(&mut self, clip: Rect, p: Coord, scale: f64, ink: Ink, number: Option<usize>) {
        if let Self::Paint(frame) = self {
            frame.set_clip(clip);
            cable::plug(frame, p, scale, ink.color);
            if let Some(n) = number {
                let x = p.0.round() as i32;
                let y = (p.1 - 14. * scale).round() as i32;
                let text = n.to_string();
                let w = Font::Point.width(&text);
                frame.fill(Rect::new(x - w / 2 - 2, y - 5, w + 4, 11), rgb(0x0b1322));
                frame.text((x - w / 2, y - 4), &text, Font::Point, rgb(0xffed96));
            }
        }
    }

    pub fn joint(&mut self, clip: Rect, p: Coord, scale: f64, ink: Ink) {
        let r = 7.5 * scale;
        match self {
            Self::Paint(frame) => {
                frame.set_clip(clip);
                cable::disc(frame, p, r, 0x080f1c);
                cable::disc(frame, p, r * 0.78, 0x526074);
                cable::disc(frame, p, r * 0.54, JACKETS[ink.color % JACKETS.len()][0]);
            }
            Self::Pick { point, hit }
                if clip.contains(*point)
                    && (p.0 - point.0 as f64).hypot(p.1 - point.1 as f64) <= r =>
            {
                *hit = Some(ink.id)
            }
            _ => {}
        }
    }

    pub fn badge(&mut self, clip: Rect, p: Coord, n: usize, ink: Ink) {
        let w = if n < 10 { 24 } else { 32 };
        let (x, y) = (p.0.round() as i32 - w / 2, p.1.round() as i32 - 9);
        let rect = Rect::new(x, y, w, 18);
        match self {
            Self::Paint(frame) => {
                frame.set_clip(clip);
                let edge = if ink.selected {
                    0xffec94
                } else {
                    JACKETS[ink.color % JACKETS.len()][2]
                };
                frame.bevel(rect, rgb(edge), rgb(0x142034), rgb(0x070b12));
                let fg = rgb(0xfff6df);
                for i in -3..=3 {
                    for j in [i, -i] {
                        frame.fill(Rect::new(x + 6 + i, y + 9 + j, 2, 1), fg);
                    }
                }
                frame.text((x + 12, y + 1), &n.to_string(), Font::Label, fg);
            }
            Self::Pick { point, hit } if rect.contains(*point) && clip.contains(*point) => {
                *hit = Some(ink.id)
            }
            _ => {}
        }
    }
}
