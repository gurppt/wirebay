//! A single traversal in painter's order for both painting and picking.
use crate::{
    bend::{Hit, Part},
    cable::{self, Coord, JACKETS},
    draw::{Bitmap, Font, Point, Rect, rgb},
    fanout::Grip,
    tools::Target,
};

#[derive(Clone, Copy)]
pub struct Ink {
    pub target: Target,
    pub color: usize,
    pub selected: bool,
}

pub enum Trace<'a> {
    Paint(&'a mut Bitmap),
    Pick {
        point: Point,
        hit: Option<Hit>,
    },
    Grips(Vec<Grip>),
    #[cfg(test)]
    Samples(Target, Part, Vec<Point>),
}

impl Trace<'_> {
    pub fn path(&mut self, clip: Rect, path: &[Coord], width: f64, ink: Ink) {
        self.segment(clip, path, width, ink, None);
    }

    pub fn segment(
        &mut self,
        clip: Rect,
        path: &[Coord],
        width: f64,
        ink: Ink,
        part: Option<Part>,
    ) {
        match self {
            #[cfg(test)]
            Self::Samples(target, segment, points)
                if *target == ink.target && Some(*segment) == part =>
            {
                points.extend(
                    path.iter()
                        .map(|&(x, y)| (x.floor() as i32, y.floor() as i32))
                        .filter(|&p| clip.contains(p)),
                );
            }
            Self::Paint(frame) => {
                frame.set_clip(clip);
                cable::stroke(frame, path, width, ink.color, ink.selected);
            }
            Self::Pick { point, hit } if clip.contains(*point) => {
                let (x, y) = (point.0 as f64 + 0.5, point.1 as f64 + 0.5);
                let mut best = (4. * width + 2.).powi(2);
                for (i, p) in path.windows(2).enumerate() {
                    let (dx, dy) = (p[1].0 - p[0].0, p[1].1 - p[0].1);
                    let (rx, ry) = (x - p[0].0, y - p[0].1);
                    let t = ((rx * dx + ry * dy) / (dx * dx + dy * dy).max(0.001)).clamp(0., 1.);
                    let distance = (rx - dx * t).powi(2) + (ry - dy * t).powi(2);
                    if distance <= best {
                        best = distance;
                        *hit = Some(Hit {
                            target: ink.target,
                            part,
                            sample: i as f64 + t,
                        });
                    }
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

    pub fn joint(&mut self, clip: Rect, g: Grip, hot: bool) {
        if let Self::Grips(grips) = self {
            grips.push(g);
        } else if let Self::Paint(frame) = self {
            frame.set_clip(clip);
            let r = g.radius();
            cable::disc(frame, g.center, r, 0x080f1c);
            cable::disc(
                frame,
                g.center,
                r * 0.82,
                if hot { 0xffec94 } else { 0xabbccc },
            );
            cable::disc(frame, g.center, r * 0.58, JACKETS[g.color][0]);
            cable::disc(
                frame,
                g.center,
                r * 0.26,
                if hot { 0xffffff } else { JACKETS[g.color][2] },
            );
        }
    }

    pub fn badge_rect(p: Coord, n: usize) -> Rect {
        let w = 16 + 8 * (n.ilog10() as i32 + 1);
        Rect::new(p.0.round() as i32 - w / 2, p.1.round() as i32 - 9, w, 18)
    }

    pub fn badge(
        &mut self,
        clip: Rect,
        p: Coord,
        n: usize,
        ink: Ink,
        colors: impl Iterator<Item = usize>,
    ) {
        let rect = Self::badge_rect(p, n);
        let Rect { x, y, w, .. } = rect;
        match self {
            Self::Paint(frame) => {
                frame.set_clip(clip);
                let edge = if ink.selected {
                    0xffec94
                } else {
                    cable::jacket(ink.color)[2]
                };
                frame.bevel(rect, rgb(edge), rgb(0x142034), rgb(0x070b12));
                if ink.color == cable::MIXED {
                    let mut counts = [0; JACKETS.len()];
                    for color in colors {
                        counts[color] += 1;
                    }
                    let extra = w - counts.iter().filter(|&&c| c > 0).count() as i32 * 2;
                    let (mut left, mut total) = (0, 0);
                    for (jacket, count) in JACKETS.iter().zip(counts) {
                        if count == 0 {
                            continue;
                        }
                        let before = total;
                        total += count;
                        let size = 2 + extra * total / n as i32 - extra * before / n as i32;
                        frame.fill(Rect::new(x + left, y + 15, size, 3), rgb(jacket[1]));
                        left += size;
                    }
                }
                let fg = rgb(0xfff6df);
                for i in -3..=3 {
                    for j in [i, -i] {
                        frame.fill(Rect::new(x + 6 + i, y + 9 + j, 2, 1), fg);
                    }
                }
                frame.text((x + 12, y + 1), &n.to_string(), Font::Label, fg);
            }
            Self::Pick { point, hit } if rect.contains(*point) && clip.contains(*point) => {
                *hit = Some(Hit {
                    target: ink.target,
                    part: None,
                    sample: 0.,
                })
            }
            _ => {}
        }
    }
}
