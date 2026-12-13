use crate::document::{Document, End, Role, BAYS};
use crate::instance::UnitId;
use std::collections::BTreeMap;

pub const CONNECTOR_ATLAS: &[u8] = include_bytes!("render/assets/connectors.rgba-indexed");
pub const CONNECTOR_SIZE: i32 = u16::from_le_bytes([CONNECTOR_ATLAS[2], CONNECTOR_ATLAS[3]]) as i32;
pub const CONNECTOR_RADIUS: u16 = CONNECTOR_SIZE as u16 / 2;
pub const JACK_RADIUS: f64 = 8.;
pub const MODULE_HEADER_SHIFT: f64 = 12.;
pub const SCENE_TITLE_PIXEL: f64 = 1.5;
pub const SCENE_CAPTION_VISIBLE: f64 = 0.5;
pub const SCENE_BITMAP_VISIBLE: f64 = 0.75;
pub const SCENE_CELL_WIDTH: f64 = 5.;
pub const SCENE_CELL_HEIGHT: f64 = 7.;
pub const SCENE_DETAIL_WIDTH: f64 = 6.;
pub const SCENE_DETAIL_HEIGHT: f64 = 12.;

pub fn logical_stroke(width: f64, zoom: f64, minimum: u32) -> u32 {
    ((width * zoom).round() as u32).max(minimum)
}

pub fn cable_body_width(thickness: u8, zoom: f64, selected: bool) -> u32 {
    logical_stroke(
        f64::from(thickness.clamp(1, 5)) + if selected { 1. } else { 0. },
        zoom,
        if selected { 3 } else { 1 },
    )
}

pub fn connector_icon_fits(enabled: bool, pitch: f64) -> bool {
    enabled && pitch >= f64::from(CONNECTOR_SIZE + 4)
}

pub const FRONT_MODES_TOP: f64 = 68. + MODULE_HEADER_SHIFT;
pub const FRONT_MODES_BOTTOM: f64 = 88. + MODULE_HEADER_SHIFT;
const PORT_PITCH: f64 = 48.;
const PORT_ROW: f64 = 42.;
pub const SIDEBAR: i32 = 160;
pub const MENU_BAR: i32 = 28;
pub const HEADER: i32 = 56;
pub const FOOT: i32 = 26;
const RACK_COLUMN: f64 = 1080.;
const RACK_STEP: f64 = 112.;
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
impl std::ops::Mul<f64> for P {
    type Output = P;
    fn mul(self, scale: f64) -> P {
        p(self.x * scale, self.y * scale)
    }
}
impl std::ops::Sub for P {
    type Output = P;
    fn sub(self, b: P) -> P {
        p(self.x - b.x, self.y - b.y)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Viewport {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Viewport {
    pub fn studio(width: i32, height: i32) -> Self {
        Self {
            x: SIDEBAR,
            y: HEADER,
            width: (width - SIDEBAR).max(1),
            height: (height - HEADER - FOOT).max(1),
        }
    }

    pub fn right(self) -> i32 {
        self.x.saturating_add(self.width)
    }
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.height)
    }
    pub fn contains(self, point: P) -> bool {
        point.x >= f64::from(self.x)
            && point.x < f64::from(self.right())
            && point.y >= f64::from(self.y)
            && point.y < f64::from(self.bottom())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    pub origin: P,
    pub zoom: f64,
    pub viewport: Viewport,
    pub auto_fit: bool,
}
impl Camera {
    pub fn new(viewport: Viewport) -> Self {
        Self {
            origin: P::default(),
            zoom: 1.,
            viewport,
            auto_fit: true,
        }
    }

    pub fn screen(&self, w: P) -> P {
        p(
            f64::from(self.viewport.x) + (w.x - self.origin.x) * self.zoom,
            f64::from(self.viewport.y) + (w.y - self.origin.y) * self.zoom,
        )
    }
    pub fn world(&self, s: P) -> P {
        p(
            (s.x - f64::from(self.viewport.x)) / self.zoom + self.origin.x,
            (s.y - f64::from(self.viewport.y)) / self.zoom + self.origin.y,
        )
    }

    pub fn pixel(&self, world: P) -> P {
        let screen = self.screen(world);
        p(screen.x.round(), screen.y.round())
    }

    pub fn pixel_rect(&self, origin: P, size: P) -> Viewport {
        let start = self.pixel(origin);
        let end = self.pixel(origin + size);
        Viewport {
            x: start.x as i32,
            y: start.y as i32,
            width: (end.x - start.x) as i32,
            height: (end.y - start.y) as i32,
        }
    }

    pub fn jack_radius(&self) -> u16 {
        (JACK_RADIUS * self.zoom).round().max(1.) as u16
    }

    pub fn scene_label_bounds(&self, center: P, cells: usize) -> Option<Viewport> {
        let pixel = SCENE_TITLE_PIXEL * self.zoom;
        if pixel < SCENE_CAPTION_VISIBLE {
            return None;
        }
        let width = ((cells as f64 * SCENE_CELL_WIDTH + 4.) * pixel).ceil() as i32;
        let height = ((SCENE_CELL_HEIGHT + 4.) * pixel).ceil() as i32;
        Some(Viewport {
            x: (center.x.round() as i32).saturating_sub(width / 2),
            y: (center.y.round() as i32).saturating_sub(height / 2),
            width,
            height,
        })
    }
    pub fn scale(&mut self, anchor: P, z: f64) {
        let before = self.world(anchor);
        self.zoom = z.clamp(0.06, 3.);
        self.origin = self.origin + (before - self.world(anchor));
    }
}
#[derive(Clone)]
pub struct Pin {
    pub end: End,
    pub offset: P,
    pub far_side: bool,
    pub slot: usize,
    pub pitch: f64,
    pub direction: P,
}
#[derive(Clone)]
pub struct Block {
    pub pos: P,
    pub size: P,
    pub pins: Vec<Pin>,
    pub horizontal: bool,
    pub patch_pairs: usize,
    pub single_row: bool,
}
impl Block {
    pub fn pin_pitch(&self, pin: &Pin) -> f64 {
        pin.pitch
    }

    pub fn ports_visible(&self, camera: &Camera) -> bool {
        self.size.y * camera.zoom >= 23.
            && self
                .pins
                .first()
                .is_some_and(|pin| self.pin_pitch(pin) * camera.zoom >= 5.)
    }

    pub fn modes_visible(&self, camera: &Camera) -> bool {
        !self.single_row
            && self.ports_visible(camera)
            && (FRONT_MODES_BOTTOM - FRONT_MODES_TOP) * camera.zoom >= 4.
    }

    pub(crate) fn new(doc: &Document, u: UnitId, pos: P, horizontal: bool, front: bool) -> Self {
        let patch_pairs = doc.patch_pairs(u);
        let definition = doc.device(u).unwrap();
        let pedal = doc.instance(u).unwrap().library_key.starts_with("pedal-");
        Self::panel(
            definition,
            patch_pairs,
            u,
            pos,
            horizontal,
            front,
            None,
            pedal,
        )
    }

    pub(crate) fn rack(doc: &Document, unit: UnitId, pos: P, width: f64, front: bool) -> Self {
        let pedal = doc
            .instance(unit)
            .unwrap()
            .library_key
            .starts_with("pedal-");
        Self::panel(
            doc.device(unit).unwrap(),
            doc.patch_pairs(unit),
            unit,
            pos,
            true,
            front,
            Some(width),
            pedal,
        )
    }

    pub(crate) fn from_definition(
        dev: &crate::document::Definition,
        patch_pairs: usize,
        u: UnitId,
        _title: &str,
        pos: P,
        horizontal: bool,
        front: bool,
    ) -> Self {
        Self::panel(dev, patch_pairs, u, pos, horizontal, front, None, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn panel(
        dev: &crate::document::Definition,
        patch_pairs: usize,
        u: UnitId,
        pos: P,
        horizontal: bool,
        front: bool,
        width: Option<f64>,
        pedal: bool,
    ) -> Self {
        let bay = patch_pairs > 0;
        let single_row = bay
            && !dev
                .sockets
                .iter()
                .any(|socket| socket.id.starts_with("front-bottom-"));
        let front_count = dev
            .sockets
            .iter()
            .filter(|s| s.id.starts_with("front-"))
            .count();
        let count = front_count.max(dev.sockets.len() - front_count);
        let width = width.unwrap_or_else(|| {
            if bay {
                24. * patch_pairs as f64 + 16.
            } else if pedal {
                156.
            } else {
                16. + PORT_PITCH * count.clamp(3, 10) as f64
            }
        });
        let columns = ((width - 16.) / PORT_PITCH).max(1.) as usize;
        let height = if single_row {
            76. + MODULE_HEADER_SHIFT
        } else if bay {
            138. + MODULE_HEADER_SHIFT
        } else {
            (32. + MODULE_HEADER_SHIFT + PORT_ROW * count.div_ceil(columns).max(1) as f64)
                .max(f64::from(dev.panel_units.unwrap_or(1)) * PORT_ROW)
        };
        let size = p(width, height);
        let mut rows = [0; 2];
        let mut pins = Vec::new();
        for (index, s) in dev
            .sockets
            .iter()
            .filter(|s| s.id.starts_with("front-") == front)
            .enumerate()
        {
            let side = bay && s.id.contains("-bottom-");
            let (slot, pitch, offset, direction) = if bay {
                let slot = rows[usize::from(side)];
                rows[usize::from(side)] += 1;
                let pitch = (width - 16.) / patch_pairs as f64;
                let column = if front { slot } else { patch_pairs - 1 - slot };
                (
                    slot,
                    pitch,
                    p(
                        8. + (column as f64 + 0.5) * pitch,
                        (if side { 112. } else { 48. }) + MODULE_HEADER_SHIFT,
                    ),
                    p(0., 1.),
                )
            } else if pedal && count <= 2 {
                let right = s.role == Role::Input;
                (
                    index,
                    width - 48.,
                    p(
                        if right { width - 24. } else { 24. },
                        48. + MODULE_HEADER_SHIFT,
                    ),
                    p(if right { 1. } else { -1. }, 0.),
                )
            } else {
                (
                    index,
                    PORT_PITCH,
                    p(
                        8. + (index % columns) as f64 * PORT_PITCH + PORT_PITCH / 2.,
                        44. + MODULE_HEADER_SHIFT + (index / columns) as f64 * PORT_ROW,
                    ),
                    p(0., 1.),
                )
            };
            pins.push(Pin {
                end: End::new(u, &s.id),
                offset: p(offset.x.round(), offset.y.round()),
                far_side: side,
                slot,
                pitch,
                direction,
            });
        }
        Self {
            pos,
            size,
            pins,
            horizontal,
            patch_pairs,
            single_row,
        }
    }

    pub fn pair_span(&self, pair: usize) -> (f64, f64) {
        let pitch = (self.size.x - 16.) / self.patch_pairs as f64;
        (
            (8. + (pair - 1) as f64 * pitch).round(),
            (8. + pair as f64 * pitch).round(),
        )
    }

    pub fn mode_cell(&self, camera: &Camera, column: usize) -> Viewport {
        let (left, right) = self.pair_span(column);
        camera.pixel_rect(
            self.pos + p(left + 1., FRONT_MODES_TOP),
            p(
                (right - left - 2.).max(0.),
                FRONT_MODES_BOTTOM - FRONT_MODES_TOP,
            ),
        )
    }

    pub fn mode_at(&self, camera: &Camera, screen: P) -> Option<usize> {
        let y = camera.world(screen).y - self.pos.y;
        if self.patch_pairs == 0
            || !self.modes_visible(camera)
            || !(FRONT_MODES_TOP - 1. / camera.zoom..FRONT_MODES_BOTTOM + 1. / camera.zoom)
                .contains(&y)
        {
            return None;
        }
        (1..=self.patch_pairs).find(|&pair| self.mode_cell(camera, pair).contains(screen))
    }
}
pub struct Layout {
    pub blocks: BTreeMap<UnitId, Block>,
}
impl Layout {
    pub fn studio(doc: &Document) -> Self {
        let mut blocks = BTreeMap::new();
        for (alias, y) in BAYS.into_iter().zip([240., 784., 1232.]) {
            if let Some(unit) = doc.find_alias(alias).filter(|&unit| {
                doc.device(unit)
                    .is_some_and(|definition| definition.name == "Samson S-Patch Plus")
            }) {
                blocks.insert(unit, Block::new(doc, unit, p(0., y), true, false));
            }
        }
        for (i, alias) in [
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
            if let Some(unit) = doc.find_alias(alias) {
                blocks.insert(
                    unit,
                    Block::new(doc, unit, p(RACK_COLUMN, RACK_STEP * i as f64), true, false),
                );
            }
        }
        let mut layout = Self { blocks };
        for unit in doc.units() {
            if !layout.blocks.contains_key(&unit) {
                layout.append(doc, unit, false);
            }
        }
        layout
    }
    pub fn front(&self, doc: &Document) -> Self {
        Self {
            blocks: self
                .blocks
                .iter()
                .map(|(&unit, panel)| (unit, Block::new(doc, unit, panel.pos, true, true)))
                .collect(),
        }
    }
    pub fn append(&mut self, doc: &Document, unit: UnitId, front: bool) {
        let bay = doc.is_bay(unit);
        let bottom = self
            .blocks
            .iter()
            .filter(|&(&id, _)| doc.is_bay(id) == bay)
            .map(|(_, block)| block)
            .map(|b| b.pos.y + b.size.y)
            .reduce(f64::max);
        let x = if bay { 0. } else { RACK_COLUMN };
        let y = bottom.map_or(0., |bottom| bottom + 32.);
        self.blocks
            .insert(unit, Block::new(doc, unit, p(x, y).snap(), true, front));
    }
    pub fn place_near(&mut self, unit: UnitId, camera: &Camera, preferred: P) -> bool {
        let block = &self.blocks[&unit];
        let size = block.size;
        let area = camera.viewport;
        let start = camera.world(p(f64::from(area.x + 16), f64::from(area.y + 16)));
        let end = camera.world(p(
            f64::from(area.right() - 16),
            f64::from(area.bottom() - 16),
        ));
        let space = end - start - size;
        let wanted = camera.world(preferred) - p(size.x.min(140.) * 0.5, 28.);
        let clamped = p(
            wanted.x.clamp(start.x, (end.x - size.x).max(start.x)),
            wanted.y.clamp(start.y, (end.y - size.y).max(start.y)),
        )
        .snap();
        if space.x < 0. || space.y < 0. {
            self.blocks.get_mut(&unit).unwrap().pos = clamped;
            return false;
        }
        let fits = |at: P| {
            self.blocks
                .iter()
                .filter(|(id, _)| **id != unit)
                .all(|(_, other)| {
                    let end = at + size + p(12., 12.);
                    let extent = other.pos + other.size + p(12., 12.);
                    end.x <= other.pos.x
                        || extent.x <= at.x
                        || end.y <= other.pos.y
                        || extent.y <= at.y
                })
        };
        let candidates = (0..=8).flat_map(|row| {
            (0..=8).map(move |col| {
                p(space.x * f64::from(col) / 8., space.y * f64::from(row) / 8.) + start
            })
        });
        let distance = |at: P| {
            let delta = at - wanted;
            delta.x * delta.x + delta.y * delta.y
        };
        let placement = std::iter::once(clamped)
            .chain(candidates.map(P::snap))
            .filter(|&at| fits(at))
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        self.blocks.get_mut(&unit).unwrap().pos = placement.unwrap_or(clamped);
        placement.is_some()
    }

    pub(crate) fn rebuild_bay(&mut self, doc: &Document, u: UnitId, horizontal: bool, front: bool) {
        let pos = self.blocks[&u].pos;
        self.blocks
            .insert(u, Block::new(doc, u, pos, horizontal, front));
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
    pub fn terminal(&self, e: &End) -> (P, P) {
        let block = &self.blocks[&e.unit];
        let pin = block.pins.iter().find(|pin| pin.end == *e).unwrap();
        (block.pos + pin.offset, pin.direction)
    }
    pub fn fit(&self, c: &mut Camera, racks: &BTreeMap<u32, (P, P)>) {
        if self.blocks.is_empty() && racks.is_empty() {
            *c = Camera::new(c.viewport);
            return;
        }
        let mut lo = p(f64::INFINITY, f64::INFINITY);
        let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (pos, size) in self
            .blocks
            .values()
            .map(|block| (block.pos, block.size))
            .chain(racks.values().copied())
        {
            lo = p(lo.x.min(pos.x), lo.y.min(pos.y));
            let end = pos + size;
            hi = p(hi.x.max(end.x), hi.y.max(end.y));
        }
        let w = f64::from((c.viewport.width - 24).max(1));
        let h = f64::from((c.viewport.height - 24).max(1));
        c.zoom = (w / (hi.x - lo.x)).min(h / (hi.y - lo.y)).clamp(0.06, 2.);
        c.origin = p(
            (lo.x + hi.x - w / c.zoom) / 2. - 12. / c.zoom,
            (lo.y + hi.y - h / c.zoom) / 2. - 12. / c.zoom,
        );
        c.auto_fit = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_faces_share_panel_size_and_ports_have_interior_anchors() {
        let mut doc = Document::empty();
        let mut model = crate::document::Definition::new("Effet");
        model.panel_units = Some(2);
        model.add_series("IN", 2, Role::Input, "TRS").unwrap();
        model.add_series("OUT", 2, Role::Output, "TRS").unwrap();
        let unit = doc.install("effect", "Effet".into(), model).unwrap();
        let rear = Layout::studio(&doc);
        let front = rear.front(&doc);
        let block = &rear.blocks[&unit];
        assert_eq!(block.size.y, 86.);
        assert_eq!(block.size, front.blocks[&unit].size);
        assert_eq!(block.pos, front.blocks[&unit].pos);
        assert!(front.blocks[&unit].pins.is_empty());
        assert!(block.pins.windows(2).all(|pins| {
            pins[1].offset.x - pins[0].offset.x == PORT_PITCH
                && pins[1].offset.y == pins[0].offset.y
        }));
        for pin in &block.pins {
            assert!(pin.offset.x > 0. && pin.offset.x < block.size.x);
            assert!(pin.offset.y > 0. && pin.offset.y < block.size.y);
            assert_eq!(rear.terminal(&pin.end).0, block.pos + pin.offset);
        }
    }
    #[test]
    fn zoom_keeps_anchor() {
        let mut c = Camera {
            origin: p(-43., 55.),
            zoom: 0.73,
            ..Camera::new(Viewport::studio(1024, 600))
        };
        let s = p(417., 289.);
        let w = c.world(s);
        c.scale(s, 1.3);
        let e = c.screen(w) - s;
        assert!(e.x.abs() + e.y.abs() < 1e-8);
    }

    #[test]
    fn relation_caption_uses_the_same_monotone_scene_threshold_as_its_bounds() {
        let mut camera = Camera::new(Viewport::studio(800, 600));
        let center = p(200., 180.);
        camera.zoom = 0.3;
        assert!(camera.scene_label_bounds(center, 3).is_none());
        camera.zoom = 0.4;
        let small = camera.scene_label_bounds(center, 3).unwrap();
        camera.zoom = 0.8;
        let large = camera.scene_label_bounds(center, 3).unwrap();
        assert!(small.width < large.width && small.height < large.height);
    }

    #[test]
    fn mode_hits_follow_projected_cells_and_exclude_gaps() {
        let mut doc = Document::empty();
        let unit = doc.install_patchbay(24).unwrap();
        let block = Block::rack(&doc, unit, p(4., 17.), 721., true);
        assert!(block.pins.iter().all(|pin| pin.offset.x.fract() == 0.));
        let mut camera = Camera::new(Viewport::studio(1024, 600));
        camera.origin = p(13.45, 1.75);
        camera.zoom = 1.37;
        let left = block.mode_cell(&camera, 1);
        let right = block.mode_cell(&camera, 2);
        let y = f64::from(left.y + left.height / 2);
        assert_eq!(
            block.mode_at(&camera, p(f64::from(left.right() - 1), y)),
            Some(1)
        );
        assert!(left.right() < right.x);
        assert_eq!(block.mode_at(&camera, p(f64::from(left.right()), y)), None);
        assert_eq!(block.mode_at(&camera, p(f64::from(right.x), y)), Some(2));
    }
}
