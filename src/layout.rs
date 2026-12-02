use crate::document::{Document, End, Role, BAYS};
use crate::instance::UnitId;
use std::collections::BTreeMap;

pub const GLYPH: f64 = 6.;
pub const REAR_BAY_HEIGHT: f64 = 148.;
pub const SIDEBAR: i32 = 174;
pub const HEADER: i32 = 62;
pub const FOOT: i32 = 26;
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct P {
    pub x: f64,
    pub y: f64,
}
pub fn p(x: f64, y: f64) -> P {
    P { x, y }
}
impl P {
    pub fn snap(self) -> Self {
        p((self.x / 8.).round() * 8., (self.y / 8.).round() * 8.)
    }
}
impl std::ops::Add for P {
    type Output = P;
    fn add(self, b: P) -> P {
        p(self.x + b.x, self.y + b.y)
    }
}
impl std::ops::Sub for P {
    type Output = P;
    fn sub(self, b: P) -> P {
        p(self.x - b.x, self.y - b.y)
    }
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub origin: P,
    pub zoom: f64,
}
impl Camera {
    pub fn screen(&self, w: P) -> P {
        p(
            f64::from(SIDEBAR) + (w.x - self.origin.x) * self.zoom,
            f64::from(HEADER) + (w.y - self.origin.y) * self.zoom,
        )
    }
    pub fn world(&self, s: P) -> P {
        p(
            (s.x - f64::from(SIDEBAR)) / self.zoom + self.origin.x,
            (s.y - f64::from(HEADER)) / self.zoom + self.origin.y,
        )
    }
    pub fn scale(&mut self, anchor: P, z: f64) {
        let before = self.world(anchor);
        self.zoom = z.clamp(0.06, 3.);
        self.origin = self.origin + (before - self.world(anchor));
    }
}
pub struct Pin {
    pub end: End,
    pub offset: P,
    pub far_side: bool,
    pub slot: usize,
    pub count: usize,
}
pub struct Block {
    pub pos: P,
    pub size: P,
    pub pins: Vec<Pin>,
    pub horizontal: bool,
}
impl Block {
    fn new(doc: &Document, u: UnitId, pos: P, horizontal: bool, front: bool) -> Self {
        let bay = u.is_bay();
        let dev = doc.device(u);
        let visible = || {
            dev.sockets
                .iter()
                .filter(|s| s.id.starts_with("front-") == front)
        };
        // Far side means bottom in rack orientation, right when a bay is rotated.
        let far = |s: &crate::document::Socket| {
            if bay {
                s.id.starts_with(if front {
                    "front-bottom-"
                } else {
                    "rear-bottom-"
                })
            } else {
                s.role == Role::Input
            }
        };
        let mut totals = [0_usize; 2];
        for s in visible() {
            totals[far(s) as usize] += 1;
        }
        let mut pitch = [24_f64; 2];
        for s in visible() {
            let row = far(s) as usize;
            pitch[row] = pitch[row].max(s.label.len() as f64 * GLYPH + 12.);
        }
        let title = if bay {
            format!("{u} / S-PATCH PLUS")
        } else {
            doc.name(u).to_uppercase()
        };
        let width = (title.len() as f64 * GLYPH + 24.).max(
            (0..2)
                .map(|row| totals[row] as f64 * pitch[row] + 16.)
                .fold(0., f64::max),
        );
        let size = if horizontal {
            p(width, if bay { REAR_BAY_HEIGHT } else { 80. })
        } else {
            let heading = (title.len() as f64 * GLYPH + 24.).max(20. * GLYPH + 24.);
            p(
                heading.max(pitch.iter().sum::<f64>() + 16.),
                64. + 16. * totals.into_iter().max().unwrap_or(0) as f64,
            )
        };
        let mut rows = [0; 2];
        let mut pins = Vec::new();
        for s in visible() {
            let side = far(s);
            let row = side as usize;
            let slot = rows[row];
            rows[row] += 1;
            let count = totals[row];
            let step = (size.x - 16.) / count.max(1) as f64;
            let offset = if horizontal {
                p(
                    8. + (slot as f64 + 0.5) * step,
                    if side { size.y } else { 0. },
                )
            } else {
                p(if side { size.x } else { 0. }, 52. + 16. * slot as f64)
            };
            pins.push(Pin {
                end: End::new(u, &s.id),
                offset,
                far_side: side,
                slot,
                count,
            });
        }
        Self {
            pos,
            size,
            pins,
            horizontal,
        }
    }
}
pub struct Layout {
    pub blocks: BTreeMap<UnitId, Block>,
}
impl Layout {
    pub fn studio(doc: &Document) -> Self {
        let mut blocks = BTreeMap::new();
        for (u, y) in BAYS.into_iter().zip([384., 1312., 2016.]) {
            blocks.insert(u.into(), Block::new(doc, u.into(), p(0., y), true, false));
        }
        for (i, u) in [
            "PRE73",
            "5050",
            "231SP",
            "MICROVERB",
            "112MK2",
            "SVP01",
            "DL241",
            "DPR404",
            "3630",
            "DPR504",
            "UMC1820",
            "OCTOPRE",
            "CR1604",
        ]
        .into_iter()
        .enumerate()
        {
            blocks.insert(
                u.into(),
                Block::new(doc, u.into(), p(1512., 192. * i as f64), true, false),
            );
        }
        for u in doc.units().filter(|u| u.serial != 0) {
            Self::place_hardware(&mut blocks, doc, u);
        }
        Self { blocks }
    }
    pub fn front(doc: &Document) -> Self {
        let blocks = BAYS
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let unit = name.into();
                (
                    unit,
                    Block::new(doc, unit, p(0., 180. * i as f64), true, true),
                )
            })
            .collect();
        Self { blocks }
    }
    pub fn append_hardware(&mut self, doc: &Document, u: UnitId) {
        Self::place_hardware(&mut self.blocks, doc, u);
    }
    fn place_hardware(blocks: &mut BTreeMap<UnitId, Block>, doc: &Document, u: UnitId) {
        let bottom = blocks
            .values()
            .map(|b| b.pos.y + b.size.y)
            .fold(0., f64::max);
        blocks.insert(
            u,
            Block::new(doc, u, p(1512., bottom + 112.).snap(), true, false),
        );
    }
    pub fn rebuild_device(&mut self, doc: &Document, u: UnitId) {
        let old = &self.blocks[&u];
        self.blocks
            .insert(u, Block::new(doc, u, old.pos, old.horizontal, false));
    }
    pub fn rotate(&mut self, doc: &Document, u: UnitId) {
        let old = &self.blocks[&u];
        let mut rotated = Block::new(doc, u, old.pos, !old.horizontal, false);
        let delta = old.size - rotated.size;
        rotated.pos = (old.pos + p(delta.x / 2., delta.y / 2.)).snap();
        self.blocks.insert(u, rotated);
    }
    pub fn anchor(&self, e: &End) -> P {
        let b = &self.blocks[&e.unit];
        b.pos + b.pins.iter().find(|pin| pin.end == *e).unwrap().offset
    }
    pub fn fit(&self, c: &mut Camera, width: i32, height: i32) {
        let mut lo = p(f64::INFINITY, f64::INFINITY);
        let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for b in self.blocks.values() {
            lo = p(lo.x.min(b.pos.x), lo.y.min(b.pos.y));
            let end = b.pos + b.size;
            hi = p(hi.x.max(end.x), hi.y.max(end.y));
        }
        let w = f64::from((width - SIDEBAR - 24).max(1));
        let h = f64::from((height - HEADER - FOOT - 24).max(1));
        c.zoom = (w / (hi.x - lo.x)).min(h / (hi.y - lo.y)).clamp(0.06, 2.);
        c.origin = p(
            (lo.x + hi.x - w / c.zoom) / 2. - 12. / c.zoom,
            (lo.y + hi.y - h / c.zoom) / 2. - 12. / c.zoom,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_keeps_anchor() {
        let mut c = Camera {
            origin: p(-43., 55.),
            zoom: 0.73,
        };
        let s = p(417., 289.);
        let w = c.world(s);
        c.scale(s, 1.3);
        let e = c.screen(w) - s;
        assert!(e.x.abs() + e.y.abs() < 1e-8);
    }
}
