use crate::{
    cable::Coord,
    camera::Camera,
    draw::{Point, Rect},
    geometry::Studio,
    model::Side,
};

pub(super) struct Borders {
    pub devices: Vec<Rect>,
    racks: Vec<Rect>,
}

#[derive(Clone, Copy)]
pub(super) struct Edge {
    rect: Rect,
    pub normal: Point,
    range: (i32, i32),
    order: i32,
}

impl Borders {
    pub fn new(studio: &Studio, side: Side) -> Self {
        let l = studio.layout(side);
        Self {
            devices: std::iter::once(l.bay)
                .chain(l.modules.iter().map(|m| m.rect))
                .collect(),
            racks: (0..studio.placement.racks.len())
                .map(|i| l.rack(&studio.placement, i).bounds)
                .collect(),
        }
    }

    // Work in logical coordinates, independent of zoom rounding. A device
    // can exit through its own rail, never through an adjacent rack.
    fn free(&self, r: Rect, n: Point, other: Rect) -> Option<(i32, i32)> {
        let axes = |b: Rect| {
            if n.0 == 0 {
                (b.x, b.right(), b.y, b.bottom())
            } else {
                (b.y, b.bottom(), b.x, b.right())
            }
        };
        let (lo, hi, start, end) = axes(r);
        let mut spans = vec![(lo + 6, hi - 6)];
        for &b in self
            .devices
            .iter()
            .filter(|&&b| b != r)
            .chain(self.racks.iter().filter(|b| !b.contains(r.center())))
        {
            let (a, z, l, h) = axes(b);
            // Two aligned neighbours can meet directly in the slot gap.
            // It is not a usable exit towards a third device.
            if b == other && a == lo && z == hi && (l > end || h < start) {
                continue;
            }
            let blocked = if n.0 + n.1 > 0 {
                l < end + 16 && h > end
            } else {
                h > start - 16 && l < start
            };
            if !blocked || z <= lo || a >= hi {
                continue;
            }
            spans = spans
                .into_iter()
                .flat_map(|(u, v)| [(u, v.min(a - 8)), (u.max(z + 8), v)])
                .filter(|(u, v)| v - u >= 12)
                .collect();
        }
        spans.into_iter().max_by_key(|(u, v)| v - u)
    }

    pub fn facing(&self, r: Rect, other: Rect, used: &[Edge]) -> Edge {
        let (x, y) = r.center();
        let (u, v) = other.center();
        let dx = if u < x - 12 {
            -1
        } else if u > x + 12 {
            1
        } else if x < other.x {
            1
        } else {
            -1
        };
        let dy = if v < y { -1 } else { 1 };
        // A broad vertical tie zone keeps a diagonal from changing sides
        // on every single-pixel movement. Opposite edges are last resorts.
        let horizontal = 2 * (u - x).abs() - r.w - other.w > 2 * (v - y).abs() - r.h - other.h + 32;
        let mut normals = [(0, dy), (dx, 0), (-dx, 0), (0, -dy)];
        if horizontal {
            normals.swap(0, 1);
        }
        if u >= r.x && u <= r.right() && (v < r.y || v > r.bottom()) {
            normals = [(0, dy), (dx, 0), (-dx, 0), (0, -dy)];
        }
        if normals[0].0 == 0
            && used.iter().any(|e| e.rect == r && e.normal == normals[1])
            && !used.iter().any(|e| e.rect == r && e.normal == normals[2])
        {
            normals.swap(1, 2);
        }
        for normal in normals {
            if let Some(range) = self.free(r, normal, other) {
                return Edge {
                    rect: r,
                    normal,
                    range,
                    order: if normal.0 == 0 { u } else { v },
                };
            }
        }
        Edge {
            rect: r,
            normal: (dx, 0),
            range: (r.y, r.bottom()),
            order: v,
        }
    }
}

impl Edge {
    pub fn seam(p: Point, normal: Point) -> Self {
        Self {
            rect: Rect::new(p.0, p.1, 0, 0),
            normal,
            range: (0, 0),
            order: 0,
        }
    }

    pub fn anchor(self, peers: &[Self], index: usize, camera: &Camera) -> Coord {
        let r = self.rect;
        if r.w == 0 {
            return (r.x as f64, r.y as f64);
        }
        let (mut rank, mut count) = (0, 0);
        for (i, p) in peers.iter().enumerate() {
            if p.rect == r && p.normal == self.normal {
                count += 1;
                rank += usize::from((p.order, i) < (self.order, index));
            }
        }
        let (lo, hi) = self.range;
        let step = ((hi - lo) as f64 / count as f64).min(128.);
        let at = (lo + hi) as f64 / 2. + (rank as f64 - (count - 1) as f64 / 2.) * step;
        camera.screen(match self.normal {
            (0, dy) => (at, if dy < 0 { r.y } else { r.bottom() } as f64),
            (dx, _) => (if dx < 0 { r.x } else { r.right() } as f64, at),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagonal_clearance_partial_and_sandwiched() {
        let r = Rect::new(0, 0, 200, 80);
        let mut b = Borders {
            devices: vec![r],
            racks: vec![],
        };
        for x in 199..=204 {
            assert_eq!(b.facing(r, Rect::new(x, -80, 80, 80), &[]).normal, (0, -1));
        }
        let below = Rect::new(50, 150, 80, 80);
        assert_eq!(b.facing(r, below, &[]).normal, (0, 1));
        b.devices.push(Rect::new(0, 81, 90, 80));
        let edge = b.facing(r, below, &[]);
        assert_eq!(edge.anchor(&[edge], 0, &Camera::new()).0, 146.);
        b.devices.push(Rect::new(90, 84, 110, 80));
        b.devices.push(Rect::new(0, -84, 200, 80));
        assert_eq!(b.facing(r, below, &[]).normal, (-1, 0));
        b.racks.push(Rect::new(-104, 0, 100, 100));
        assert_eq!(b.facing(r, below, &[]).normal, (1, 0));
    }
}
