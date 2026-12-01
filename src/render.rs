mod cable_props;
mod editor;
mod hardware;
mod patchbay;
mod text;
use crate::{
    app::{App, Drag, Hit, Selection, View, LIST_START},
    document::ConnectorKind,
    instance::UnitId,
    layout::*,
};
use std::collections::{BTreeMap, HashSet};
use text::{RasterText, TextStyle};
use x11rb::{
    connection::Connection,
    protocol::{render::ConnectionExt as _, xproto::*},
    rust_connection::RustConnection,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ERROR: u32 = 0xf96562;
const PAINT: [u32; 4] = [TEAL, VIOLET, BLUE, AMBER];
fn bay_color(u: UnitId) -> u32 {
    match u.model {
        "PB-01" => TEAL,
        "PB-02" => VIOLET,
        "PB-03" => BLUE,
        _ => MUTED,
    }
}
const BG: u32 = 0x202934;
const GRID: u32 = 0x374553;
const DARK: u32 = 0x151d27;
const PANEL: u32 = 0x3c4956;
const RIM: u32 = 0x6c7985;
const WHITE: u32 = 0xeff1df;
const MUTED: u32 = 0xb3c2c6;
const AMBER: u32 = 0xffbc66;
const TEAL: u32 = 0x8dd3c1;
const TEAL_DARK: u32 = 0x294943;
const SELECTED: u32 = 0x34495a;
const BLUE: u32 = 0x9ebde3;
const VIOLET: u32 = 0xc6abcd;
const GREEN: u32 = 0x9acb8c;
const RED: u32 = 0xe47b78;
const ORANGE: u32 = 0xe49b63;
const CYAN: u32 = 0x79c7d3;
const PINK: u32 = 0xd58bad;
const SAND: u32 = 0xd7c486;
const MODULE_COLORS: [u32; 10] = [
    TEAL, AMBER, BLUE, VIOLET, GREEN, RED, ORANGE, CYAN, PINK, SAND,
];
fn unit_color(a: &App, key: Pair) -> u32 {
    let device = if key.0.is_bay() { key.1 } else { key.0 };
    device_color(a, device)
}
fn device_color(a: &App, device: UnitId) -> u32 {
    a.module_colors.get(&device).map_or_else(
        || crate::document::Document::unit_patch_color(device).rgb(),
        |&n| MODULE_COLORS[n],
    )
}
pub struct Surface<'a> {
    c: &'a RustConnection,
    win: u32,
    buf: u32,
    depth: u8,
    gcs: BTreeMap<u32, u32>,
    text: RasterText,
    text_target: u32,
    inks: BTreeMap<u32, u32>,
    size: (u16, u16),
    halo: u32,
    dashed: u32,
}
fn i(v: f64) -> i16 {
    v.round() as i16
}
fn point(p: P) -> Point {
    Point {
        x: i(p.x),
        y: i(p.y),
    }
}
impl<'a> Surface<'a> {
    pub fn new(c: &'a RustConnection, win: u32, screen: &Screen, w: u16, h: u16) -> Result<Self> {
        let visual = screen
            .allowed_depths
            .iter()
            .flat_map(|d| &d.visuals)
            .find(|v| v.visual_id == screen.root_visual)
            .unwrap();
        if visual.class != VisualClass::TRUE_COLOR {
            return Err("Wirebay M1 requires a TrueColor X11 visual".into());
        }
        let text = RasterText::new(c, visual.visual_id)?;
        let buf = c.generate_id()?;
        c.create_pixmap(screen.root_depth, buf, win, w, h)?
            .check()?;
        let text_target = text.target(c, buf)?;
        let mut gcs = BTreeMap::new();
        let mut inks = BTreeMap::new();
        for color in [
            BG, GRID, DARK, PANEL, RIM, WHITE, MUTED, AMBER, TEAL, TEAL_DARK, SELECTED, BLUE,
            VIOLET, GREEN, RED, ORANGE, CYAN, PINK, SAND, ERROR,
        ] {
            let mut pixel = 0;
            for (shift, mask) in [
                (16, visual.red_mask),
                (8, visual.green_mask),
                (0, visual.blue_mask),
            ] {
                let bits = mask.trailing_zeros();
                pixel |= ((((color >> shift) & 255) * (mask >> bits) + 127) / 255) << bits;
            }
            let gc = c.generate_id()?;
            c.create_gc(
                gc,
                win,
                &CreateGCAux::new().foreground(pixel).graphics_exposures(0),
            )?
            .check()?;
            gcs.insert(color, gc);
            inks.insert(color, RasterText::ink(c, color)?);
        }
        let halo = c.generate_id()?;
        c.create_gc(halo, win, &CreateGCAux::new())?;
        c.copy_gc(gcs[&BG], halo, GC::FOREGROUND)?;
        c.change_gc(halo, &ChangeGCAux::new().line_width(3))?;
        let dashed = c.generate_id()?;
        c.create_gc(dashed, win, &CreateGCAux::new())?;
        c.copy_gc(gcs[&WHITE], dashed, GC::FOREGROUND)?;
        c.change_gc(
            dashed,
            &ChangeGCAux::new().line_style(LineStyle::ON_OFF_DASH),
        )?;
        Ok(Self {
            c,
            win,
            halo,
            dashed,
            buf,
            depth: screen.root_depth,
            gcs,
            text,
            text_target,
            inks,
            size: (w, h),
        })
    }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32, color: u32) -> Result<()> {
        let x2 = (x + w).min(self.size.0.into());
        let y2 = (y + h).min(self.size.1.into());
        let x = x.max(0);
        let y = y.max(0);
        if x2 > x && y2 > y {
            self.c.poly_fill_rectangle(
                self.buf,
                self.gcs[&color],
                &[Rectangle {
                    x: x as i16,
                    y: y as i16,
                    width: (x2 - x) as u16,
                    height: (y2 - y) as u16,
                }],
            )?;
        }
        Ok(())
    }
    fn text(&self, x: i32, y: i32, color: u32, s: &str) -> Result<()> {
        self.raster_text(x, y, color, 6, s)
    }
    fn small_text(&self, x: i32, y: i32, color: u32, s: &str) -> Result<()> {
        self.raster_text(x, y, color, 5, s)
    }
    fn raster_text(&self, x: i32, y: i32, color: u32, advance: u8, s: &str) -> Result<()> {
        self.styled_text(
            x,
            y,
            color,
            TextStyle {
                advance,
                bold: false,
            },
            s,
        )
    }
    fn styled_text(&self, x: i32, y: i32, color: u32, style: TextStyle, s: &str) -> Result<()> {
        let advance = i32::from(style.advance);
        let margin = advance * 2;
        if y < -margin
            || y > i32::from(self.size.1) + margin
            || x >= i32::from(self.size.0)
            || x + s.chars().take(250).count() as i32 * advance < -margin
        {
            return Ok(());
        }
        self.text.draw(
            self.c,
            self.text_target,
            self.inks[&color],
            (x as i16, y as i16),
            style,
            s,
        )
    }
    fn line(&self, points: &[Point], color: u32) -> Result<()> {
        self.c
            .poly_line(CoordMode::ORIGIN, self.buf, self.gcs[&color], points)?;
        Ok(())
    }
    fn dot(&self, pt: Point, r: u16, color: u32, solid: bool) -> Result<()> {
        let arc = Arc {
            x: pt.x.saturating_sub(r as i16),
            y: pt.y.saturating_sub(r as i16),
            width: 2 * r,
            height: 2 * r,
            angle1: 0,
            angle2: 360 * 64,
        };
        if solid {
            self.c.poly_fill_arc(self.buf, self.gcs[&color], &[arc])?;
        } else {
            self.c.poly_arc(self.buf, self.gcs[&color], &[arc])?;
        }
        Ok(())
    }
    fn connector_icon(&self, pt: Point, kind: ConnectorKind) -> Result<()> {
        let color = match kind {
            ConnectorKind::Trs => BLUE,
            ConnectorKind::Ts => AMBER,
            ConnectorKind::XlrFemale | ConnectorKind::XlrMale => TEAL,
            ConnectorKind::Rca => VIOLET,
            ConnectorKind::Unknown => RIM,
        };
        self.dot(pt, 7, DARK, true)?;
        self.dot(pt, 6, color, false)?;
        match kind {
            ConnectorKind::Ts => self.dot(pt, 2, color, true)?,
            ConnectorKind::Trs => self.dot(pt, 3, color, false)?,
            ConnectorKind::Rca => {
                self.dot(pt, 3, color, true)?;
                self.dot(pt, 1, DARK, true)?;
            }
            ConnectorKind::XlrMale | ConnectorKind::XlrFemale => {
                for (dx, dy) in [(-2, 1), (2, 1), (0, -2)] {
                    let pin = Point {
                        x: pt.x + dx,
                        y: pt.y + dy,
                    };
                    let solid = kind == ConnectorKind::XlrMale;
                    self.dot(pin, 1, if solid { color } else { DARK }, true)?;
                    if !solid {
                        self.dot(pin, 1, color, false)?;
                    }
                }
            }
            ConnectorKind::Unknown => {
                self.small_text(i32::from(pt.x) - 2, i32::from(pt.y) + 3, color, "?")?;
            }
        }
        Ok(())
    }
    pub fn draw(&mut self, a: &App) -> Result<()> {
        let (w, h) = (a.width, a.height);
        let size = (w as u16, h as u16);
        if size != self.size {
            let new = self.c.generate_id()?;
            self.c
                .create_pixmap(self.depth, new, self.win, size.0, size.1)?
                .check()?;
            let target = self.text.target(self.c, new)?;
            self.c.render_free_picture(self.text_target)?;
            self.c.free_pixmap(self.buf)?;
            self.text_target = target;
            self.buf = new;
            self.size = size;
        }
        if let Some(ed) = &a.cable_props {
            self.cable_properties(a, ed)?;
            return self.present();
        }
        if let Some(cat) = &a.catalog {
            self.catalog(a, cat)?;
            return self.present();
        }
        if let Some(ed) = &a.editor {
            self.model_editor(a, ed)?;
            return self.present();
        }
        self.rect(0, 0, w, h, BG)?;
        let origin = a.camera.screen(p(0., 0.));
        let mut step = 16. * a.camera.zoom;
        while step < 10. {
            step *= 2.;
        }
        let mut grid = Vec::new();
        let mut x = SIDEBAR as f64 + (origin.x - SIDEBAR as f64).rem_euclid(step);
        while x < w as f64 {
            let mut y = HEADER as f64 + (origin.y - HEADER as f64).rem_euclid(step);
            while y < f64::from(h - FOOT) {
                grid.push(point(p(x, y)));
                y += step;
            }
            x += step;
        }
        for chunk in grid.chunks(8192) {
            self.c
                .poly_point(CoordMode::ORIGIN, self.buf, self.gcs[&GRID], chunk)?;
        }
        let trace = a.trace();
        let selected = a.selected_ids();
        let z = a.camera.zoom;
        let scale = |units: f64| (units * z).round() as i32;
        let cell = scale(GLYPH).max(1);
        let small_cell = scale(5.).max(1);
        let text_width = |text: &str| text.chars().count() as i32 * cell;
        let small_width = |text: &str| text.chars().count() as i32 * small_cell;
        let active_unit = match (&a.drag, &a.sel) {
            (Some(Drag::Block { unit, .. }), _) => Some(*unit),
            (_, Selection::Unit(unit)) => Some(*unit),
            _ => None,
        };
        if a.view == View::Bundles {
            for b in &a.layout.bundles {
                if a.pair_deployed(b.key) {
                    continue;
                }
                let mut members = a.doc.cables.iter().filter(|(_, c)| pair(c) == b.key);
                let marked = members
                    .clone()
                    .filter(|(id, _)| selected.contains(id))
                    .count();
                let custom = members
                    .next()
                    .and_then(|(_, c)| c.color)
                    .filter(|c| members.all(|(_, m)| m.color == Some(*c)));
                let bright = a.hover == Some(Hit::Bundle(b.key));
                let contextual = matches!(a.sel, Selection::Unit(_));
                let muted = (matches!(a.hover, Some(Hit::Bundle(_))) && !bright) || contextual;
                let color = if bright {
                    WHITE
                } else if muted || (!selected.is_empty() && marked == 0) {
                    RIM
                } else {
                    custom
                        .map(|n| PAINT[n])
                        .unwrap_or_else(|| unit_color(a, b.key))
                };
                let pts: Vec<_> = b.path.iter().map(|&v| point(a.camera.screen(v))).collect();
                self.line(&pts, color)?;
                let pt = point(a.camera.screen(b.caption()));
                let label = if marked > 0 {
                    format!("[{marked}/{}]", b.count)
                } else {
                    format!("x{}", b.count)
                };
                let w = label.len() as i32 * 6 + 6;
                self.rect(pt.x as i32 - w / 2, pt.y as i32 - 7, w, 14, DARK)?;
                self.text(pt.x as i32 - w / 2 + 3, pt.y as i32 + 4, color, &label)?;
            }
            for (&id, cable) in &a.doc.cables {
                if !a.visible(id) {
                    continue;
                }
                self.cable(
                    a,
                    id,
                    cable
                        .color
                        .map(|n| PAINT[n])
                        .unwrap_or_else(|| unit_color(a, pair(cable))),
                )?;
            }
            if let Some(id) = trace {
                self.cable(a, id, AMBER)?;
            }
        } else {
            // Paint the active module's cables and the cable selection after the
            // background routes. Their dark halo then reads as a deliberate bridge.
            for raised in [false, true] {
                for (&id, cable) in &a.doc.cables {
                    let is_raised = selected.contains(&id)
                        || active_unit.is_some_and(|unit| cable.ends().any(|end| end.unit == unit));
                    if raised != is_raised || !a.visible(id) || trace == Some(id) {
                        continue;
                    }
                    self.cable(
                        a,
                        id,
                        if trace.is_some() || (!selected.is_empty() && !selected.contains(&id)) {
                            GRID
                        } else if let Some(n) = a.doc.cables[&id].color {
                            PAINT[n]
                        } else if selected.contains(&id) {
                            WHITE
                        } else if matches!(a.view, View::Pair(_)) {
                            [BLUE, TEAL, VIOLET, WHITE][(id as usize - 1) % 4]
                        } else {
                            unit_color(a, pair(&a.doc.cables[&id]))
                        },
                    )?;
                }
            }
            if a.view == View::Virtual {
                if let Selection::Unit(unit) = a.sel {
                    self.virtual_tags(a, unit, trace)?;
                }
            }
            if let Some(id) = trace {
                self.cable(a, id, AMBER)?;
            }
        }
        let occupied: HashSet<_> = a
            .doc
            .cables
            .values()
            .flat_map(|c| c.ends().map(|end| (&end.unit, &end.socket)))
            .collect();
        let mut units: Vec<_> = a.doc.units().collect();
        units.sort_by_key(|unit| Some(*unit) == active_unit);
        for u in units {
            let b = &a.layout.blocks[&u];
            let s = a.camera.screen(b.pos);
            let end = a.camera.screen(b.pos + b.size);
            if end.x < (SIDEBAR - 6) as f64
                || end.y < HEADER as f64
                || s.x > (w + 6) as f64
                || s.y > h as f64
            {
                continue;
            }
            let bh = (end.y - s.y).round() as i32;
            let context = matches!(a.view,View::Pair((first,second)) if u!=first && u!=second);
            let active = a.sel == Selection::Unit(u);
            let accent = if active {
                AMBER
            } else if context {
                RIM
            } else if u.is_bay() {
                bay_color(u)
            } else {
                device_color(a, u)
            };
            if u.is_bay() && b.horizontal {
                self.rear_patchbay(a, u, accent, context)?;
            } else {
                self.hardware_block(a, u, accent, context)?;
            }
            if a.view == View::Bundles && bh < 23 {
                continue;
            }
            for pin in &b.pins {
                let s = a.camera.screen(b.pos + pin.offset);
                let px = s.x.round() as i32;
                let py = s.y.round() as i32;
                if py < HEADER - 12 || py > h + 12 {
                    continue;
                }
                let connected = occupied.contains(&(&pin.end.unit, &pin.end.socket));
                let center = point(s);
                let spacing = if b.horizontal {
                    (b.size.x - 16.) * z / pin.count as f64
                } else {
                    16. * z
                };
                let radius = ((spacing - 2.) / 2.)
                    .min((bh as f64 / 8.).max(1.))
                    .clamp(1., 4.) as u16;
                let hovered = matches!(&a.hover,Some(Hit::Pin(e)) if *e==pin.end);
                let picked = (matches!(a.sel, Selection::Ports(_))
                    && a.range_targets.contains(&pin.end))
                    || matches!(&a.sel,Selection::Ports(ends) if ends.contains(&pin.end))
                    || a.insert_y
                        .as_ref()
                        .is_some_and(|ends| ends.contains(&pin.end))
                    || a.pending.as_ref() == Some(&pin.end);
                let candidate = match &a.drag {
                    Some(Drag::Plug {
                        target: Some(end),
                        error,
                        moved: true,
                        ..
                    }) if *end == pin.end => Some(error.is_none()),
                    _ => None,
                };
                let color = match candidate {
                    Some(false) => ERROR,
                    Some(true) => TEAL,
                    None if picked => AMBER,
                    None if hovered => WHITE,
                    None if context => RIM,
                    None if connected => TEAL,
                    None => MUTED,
                };
                let socket = a.doc.socket(&pin.end).unwrap();
                let typed_port = !u.is_bay() && z >= 0.65 && spacing >= 20.;
                if typed_port {
                    self.connector_icon(center, socket.connector_kind())?;
                    if connected || picked || candidate == Some(true) {
                        self.dot(center, 8, color, false)?;
                    }
                } else {
                    self.dot(center, radius + 1, DARK, true)?;
                    self.dot(
                        center,
                        radius,
                        color,
                        connected || picked || candidate == Some(true),
                    )?;
                }
                if hovered || picked || candidate.is_some() {
                    self.dot(
                        center,
                        if typed_port { 9 } else { radius + 2 },
                        color,
                        false,
                    )?;
                }
                if candidate == Some(false) {
                    self.line(&[point(s + p(-4., -4.)), point(s + p(4., 4.))], ERROR)?;
                }
                if !context && !(u.is_bay() && b.horizontal) && z >= 0.35 {
                    let compact;
                    let label = if b.horizontal
                        && f64::from(text_width(&socket.label) + scale(4.)) > spacing
                    {
                        compact = format!("{:02}", pin.slot + 1);
                        if f64::from(text_width(&compact) + scale(3.)) > spacing {
                            continue;
                        }
                        &compact
                    } else {
                        &socket.label
                    };
                    let rim = if typed_port { 9 } else { i32::from(radius) + 2 };
                    let (tx, ty) = if b.horizontal {
                        (
                            px - text_width(label) / 2,
                            py + if pin.far_side {
                                -scale(12.).max(rim + 3)
                            } else {
                                scale(19.).max(rim + cell + 3)
                            },
                        )
                    } else {
                        let inset = scale(12.).max(rim + 3);
                        (
                            if pin.far_side {
                                px - inset - text_width(label)
                            } else {
                                px + inset
                            },
                            py + scale(4.),
                        )
                    };
                    self.raster_text(
                        tx,
                        ty,
                        if connected { WHITE } else { MUTED },
                        cell as u8,
                        label,
                    )?;
                    if typed_port && z >= 0.9 && b.horizontal {
                        let kind = socket.connector_kind();
                        let code = kind.short();
                        let badge_w = small_width(code) + scale(8.);
                        if spacing >= f64::from(badge_w + scale(4.)) {
                            let badge_x = px - badge_w / 2;
                            let baseline = ty + scale(if pin.far_side { -12. } else { 10. });
                            let badge_color = match kind {
                                ConnectorKind::Trs => BLUE,
                                ConnectorKind::Ts => AMBER,
                                ConnectorKind::XlrFemale | ConnectorKind::XlrMale => TEAL,
                                ConnectorKind::Rca => VIOLET,
                                ConnectorKind::Unknown => RIM,
                            };
                            self.rect(badge_x, baseline - scale(7.), badge_w, scale(9.), DARK)?;
                            self.raster_text(
                                badge_x + scale(4.),
                                baseline,
                                badge_color,
                                small_cell as u8,
                                code,
                            )?;
                        }
                    }
                }
            }
        }
        for id in selected {
            let handle = a.camera.screen(a.layout.corridor_handle(&a.doc, id));
            self.rect(i(handle.x) as i32 - 6, i(handle.y) as i32 - 6, 13, 13, DARK)?;
            self.rect(i(handle.x) as i32 - 3, i(handle.y) as i32 - 3, 7, 7, AMBER)?;
            if let Some(points) = a.layout.waypoints.get(&id) {
                for (leg, index, waypoint) in points.handles() {
                    let point = a.camera.screen(waypoint);
                    let color = if a.selected_waypoint == Some((id, leg, index)) {
                        AMBER
                    } else {
                        WHITE
                    };
                    self.rect(i(point.x) as i32 - 4, i(point.y) as i32 - 4, 9, 9, DARK)?;
                    self.rect(i(point.x) as i32 - 2, i(point.y) as i32 - 2, 5, 5, color)?;
                }
            }
        }
        if let Some(id) = trace {
            let c = &a.doc.cables[&id];
            for end in c.ends() {
                let block = &a.layout.blocks[&end.unit];
                let pin = block.pins.iter().find(|p| p.end == *end).unwrap();
                let pt = point(a.camera.screen(block.pos + pin.offset));
                let x = i32::from(pt.x);
                let y = i32::from(pt.y);
                self.dot(pt, 5, AMBER, false)?;
                self.dot(pt, 3, AMBER, true)?;
                let socket = &a.doc.socket(end).unwrap().label;
                let label = format!("C{id:03} / {socket}");
                let w = label.chars().count() as i32 * 6 + 8;
                let (tx, ty) = if block.horizontal {
                    (x - w / 2, if pin.far_side { y + 12 } else { y - 26 })
                } else {
                    (if pin.far_side { x + 12 } else { x - w - 12 }, y - 7)
                };
                self.rect(tx, ty, w, 14, DARK)?;
                self.text(tx + 4, ty + 11, AMBER, &label)?;
            }
        }
        match &a.drag {
            Some(Drag::Box { rect, .. }) => {
                let (lo, hi) = (rect.a, rect.b);
                let points = [
                    point(lo),
                    point(p(hi.x, lo.y)),
                    point(hi),
                    point(p(lo.x, hi.y)),
                    point(lo),
                ];
                self.c
                    .poly_line(CoordMode::ORIGIN, self.buf, self.dashed, &points)?;
            }
            Some(Drag::Plug {
                from,
                cursor,
                target,
                moved: true,
                ..
            }) => {
                let attached = a.doc.attached(from);
                let fixed = attached
                    .map(|id| {
                        let c = &a.doc.cables[&id];
                        if c.a == *from {
                            &c.b
                        } else {
                            &c.a
                        }
                    })
                    .unwrap_or(from);
                if let Some(to) = target {
                    let id = attached.unwrap_or_else(|| a.doc.next_cable_id());
                    let dashed = |leg, start, finish| -> Result<()> {
                        let points: Vec<_> = a
                            .layout
                            .route_between(id, leg, start, finish)
                            .into_iter()
                            .map(|p| point(a.camera.screen(p)))
                            .collect();
                        self.c
                            .poly_line(CoordMode::ORIGIN, self.buf, self.dashed, &points)?;
                        Ok(())
                    };
                    match attached.map(|id| &a.doc.cables[&id]) {
                        Some(cable) if &cable.a == from => {
                            dashed(RouteLeg::Main, to, &cable.b)?;
                            if let Some(insert) = &cable.insert_y {
                                dashed(RouteLeg::Return, &insert.return_end, to)?;
                            }
                        }
                        Some(cable) if &cable.b == from => dashed(RouteLeg::Main, &cable.a, to)?,
                        Some(cable) => dashed(RouteLeg::Return, to, &cable.a)?,
                        None => dashed(RouteLeg::Main, from, to)?,
                    }
                } else {
                    let points = [
                        point(a.camera.screen(a.layout.anchor(fixed))),
                        point(*cursor),
                    ];
                    self.c
                        .poly_line(CoordMode::ORIGIN, self.buf, self.dashed, &points)?;
                }
            }
            _ => (),
        }
        self.chrome(a)?;
        self.present()
    }
    fn present(&self) -> Result<()> {
        let size = self.size;
        self.c.copy_area(
            self.buf,
            self.win,
            self.gcs[&DARK],
            0,
            0,
            0,
            0,
            size.0,
            size.1,
        )?;
        self.c.flush()?;
        Ok(())
    }
    fn cable(&self, a: &App, id: u32, color: u32) -> Result<()> {
        for (_, path) in a.layout.cable_paths(id) {
            let pts: Vec<_> = path
                .iter()
                .copied()
                .map(|p| point(a.camera.screen(p)))
                .collect();
            self.c
                .poly_line(CoordMode::ORIGIN, self.buf, self.halo, &pts)?;
            self.line(&pts, color)?;
        }
        Ok(())
    }
    fn cable_tags(&self, a: &App, id: u32, color: u32) -> Result<()> {
        let label = format!("C{id:03}");
        for end in a.doc.cables[&id].ends() {
            let point = a.camera.screen(a.layout.anchor(end));
            let x = point.x.round() as i32 - label.len() as i32 * 5 / 2;
            let y = point.y.round() as i32 - 18;
            self.rect(x - 3, y - 8, label.len() as i32 * 5 + 6, 11, DARK)?;
            self.small_text(x, y, color, &label)?;
        }
        Ok(())
    }
    fn virtual_tags(&self, a: &App, selected: UnitId, trace: Option<u32>) -> Result<()> {
        let attached: Vec<_> = a
            .doc
            .cables
            .iter()
            .filter(|(_, cable)| cable.ends().any(|end| end.unit == selected))
            .collect();
        if a.camera.zoom >= 0.55 || attached.len() <= 4 {
            for (&id, cable) in attached {
                if trace != Some(id) {
                    self.cable_tags(a, id, unit_color(a, pair(cable)))?;
                }
            }
            return Ok(());
        }

        let mut groups: BTreeMap<UnitId, Vec<(u32, P)>> = BTreeMap::new();
        for (&id, cable) in attached {
            for end in cable.ends() {
                groups
                    .entry(end.unit)
                    .or_default()
                    .push((id, a.camera.screen(a.layout.anchor(end))));
            }
        }
        for (unit, mut tags) in groups {
            tags.sort_unstable_by_key(|(id, _)| *id);
            let first = tags.first().unwrap().0;
            let last = tags.last().unwrap().0;
            let label = if tags.len() == 1 {
                format!("C{first:03}")
            } else {
                format!("C{first:03}-C{last:03} x{}", tags.len())
            };
            let x = tags.iter().map(|(_, p)| p.x).sum::<f64>() / tags.len() as f64;
            let y = tags.iter().map(|(_, p)| p.y).sum::<f64>() / tags.len() as f64;
            let x = x.round() as i32 - label.len() as i32 * 5 / 2;
            let y = y.round() as i32 - 18;
            self.rect(x - 3, y - 8, label.len() as i32 * 5 + 6, 11, DARK)?;
            self.small_text(x, y, device_color(a, unit), &label)?;
        }
        Ok(())
    }
    fn chrome(&self, a: &App) -> Result<()> {
        let (w, h) = (a.width, a.height);
        self.rect(0, 0, w, HEADER, DARK)?;
        self.rect(0, HEADER - 2, w, 2, RIM)?;
        for n in 0..3 {
            self.rect(
                12,
                7 + 5 * n,
                16 - 4 * n,
                3,
                [AMBER, BLUE, TEAL][n as usize],
            )?;
        }
        self.text(40, 20, WHITE, "WIREBAY")?;
        for (x, label, menu) in [
            (104, "Fichier", crate::app::Menu::File),
            (160, "Edition", crate::app::Menu::Edit),
            (216, "Module", crate::app::Menu::Module),
            (270, "Cablage", crate::app::Menu::Cable),
            (330, "Vue", crate::app::Menu::View),
            (372, "Simulation", crate::app::Menu::Simulation),
            (456, "Inventaire", crate::app::Menu::Inventory),
        ] {
            self.text(
                x,
                20,
                if a.menu == Some(menu) { AMBER } else { MUTED },
                label,
            )?;
        }
        self.rect(0, 28, w, 32, PANEL)?;
        for (x, width, label, active) in [
            (8, 76, "+ MODULE", false),
            (90, 64, "+ PB", false),
            (160, 72, "REAR", true),
            (238, 72, "FRONT", false),
            (316, 72, "SPLIT", false),
        ] {
            self.rect(x, 33, width, 22, if active { TEAL_DARK } else { DARK })?;
            self.text(
                x + 10,
                49,
                if active {
                    TEAL
                } else if x >= 238 {
                    RIM
                } else {
                    WHITE
                },
                label,
            )?;
        }
        self.text(w - 92, 49, MUTED, &format!("{:3.0}%", a.camera.zoom * 100.))?;
        self.text(w - 44, 49, WHITE, "GLOBAL")?;
        self.rect(0, HEADER, SIDEBAR, h - HEADER, PANEL)?;
        self.rect(SIDEBAR - 2, HEADER, 2, h - HEADER, DARK)?;
        self.text(12, HEADER + 26, TEAL, &format!("PARC   {}", a.doc.count()))?;
        for (i, u) in a
            .doc
            .units()
            .skip(a.sidebar_offset)
            .take(a.sidebar_rows())
            .enumerate()
        {
            let y = LIST_START + i as i32 * a.step();
            let active = a.sel == Selection::Unit(u);
            if active {
                self.rect(5, y, SIDEBAR - 12, a.step(), DARK)?;
                self.rect(5, y, 3, a.step(), AMBER)?;
            }
            let baseline = y + a.step() / 2 + 4;
            let c = if active {
                AMBER
            } else if u.is_bay() {
                bay_color(u)
            } else {
                MUTED
            };
            self.rect(14, baseline - 7, 7, 6, c)?;
            self.rect(15, baseline - 6, 5, if u.is_bay() { 1 } else { 4 }, PANEL)?;
            let label = if u.is_bay() {
                format!("{u}  SAMSON")
            } else {
                a.doc.name(u).into()
            };
            if label.len() as i32 * 6 < SIDEBAR - 36 {
                self.text(30, baseline, c, &label)?;
            } else {
                self.text(30, baseline, c, &u.to_string())?;
            }
        }
        let library_y = h - FOOT - 36;
        self.rect(8, library_y, SIDEBAR - 18, 26, DARK)?;
        self.text(28, library_y + 18, WHITE, "BIBLIOTHEQUE...")?;
        self.rect(0, h - FOOT, w, FOOT, DARK)?;
        self.rect(0, h - FOOT, w, 1, RIM)?;
        self.text(
            12,
            h - 9,
            AMBER,
            &format!(
                "REAR | {} MODULES | {} CABLES",
                a.doc.count(),
                a.doc.cables.len()
            ),
        )?;
        let message = if let Some((id, leg, _)) = a.selected_waypoint {
            let branch = match leg {
                RouteLeg::Return => " Return",
                RouteLeg::Main if a.doc.cables[&id].insert_y.is_some() => " Send",
                RouteLeg::Main => "",
            };
            format!("C{id:03}{branch} / {}", a.status)
        } else {
            match (&a.hover, a.trace()) {
                (Some(Hit::Pin(e)), _) => a.doc.patch_label(e).map_or_else(
                    || {
                        format!(
                            "{} / {}   /   {}",
                            e.unit,
                            a.doc.socket(e).unwrap().label,
                            if a.doc.occupied(e) {
                                "Prise cablee"
                            } else {
                                "Prise libre"
                            }
                        )
                    },
                    |label| {
                        format!(
                            "{} / {}   ->   {}   /   {}   /   {}",
                            e.unit,
                            a.doc.socket(e).unwrap().label,
                            label.label,
                            label.group,
                            if label.automatic { "AUTO" } else { "OVERRIDE" }
                        )
                    },
                ),
                (_, Some(id)) => a.cable_label(id),
                (Some(Hit::Bundle((u, v))), _) => {
                    format!("{u} <> {v}   /   Cliquer pour deplier le faisceau")
                }
                (Some(Hit::Unit(u)), _) => format!("{} / {}", u, a.doc.name(*u)),
                (Some(Hit::CorridorHandle(id)), _) => format!(
                    "Corridor {} cables / glisser la poignee pour deplacer l'ensemble",
                    a.layout.corridor_ids(&a.doc, *id).len()
                ),
                _ => a.status.clone(),
            }
        };
        let message = match &a.drag {
            Some(Drag::Plug {
                moved: true,
                error,
                target,
                ..
            }) => error.map(str::to_owned).unwrap_or_else(|| {
                target
                    .as_ref()
                    .map(|e| format!("Relacher : {} / {}", e.unit, a.doc.socket(e).unwrap().label))
                    .unwrap_or_else(|| "Viser une prise libre / Relacher ici : annuler".into())
            }),
            Some(Drag::Box { ports, .. }) => if *ports {
                "Selection de prises : une rangee d'appareil"
            } else {
                "Selection des cables traverses"
            }
            .into(),
            _ if matches!(a.sel, Selection::Group(_) | Selection::Ports(_)) => a.status.clone(),
            _ => message,
        };
        self.text(280, h - 9, WHITE, &message)?;
        if let Some(menu) = a.menu {
            let module = [
                ("Ajouter depuis la bibliotheque   Ins", true),
                ("Nouveau modele...", true),
                ("Ajouter une patchbay...", true),
                ("Editer le module selectionne", true),
                ("Dupliquer", true),
                ("Enregistrer dans la bibliotheque", true),
                ("Gerer la bibliotheque...", true),
            ];
            let file = [
                ("Ouvrir la bibliotheque...", true),
                ("Enregistrer le document", false),
                ("Exporter...", false),
            ];
            let edit = [
                ("Annuler                 Ctrl+Z", true),
                ("Retablir          Ctrl+Maj+Z", true),
                ("Supprimer la selection", true),
                ("Proprietes...", true),
            ];
            let cable = [
                ("Proprietes des cordons...", true),
                ("Creer un insert en Y", true),
                ("Basculer cables / faisceaux", true),
            ];
            let view = [
                ("Vue globale                  F", true),
                ("Mode semantique", true),
                ("Connexions virtuelles", true),
                ("Cablage exhaustif", true),
                ("Pivoter le module              R", true),
            ];
            let simulation = [
                ("Lancer la simulation", false),
                ("Afficher les erreurs", false),
                ("Destinations attendues...", false),
            ];
            let inventory = [
                ("Cordons selectionnes...", true),
                ("Inventaire global", false),
                ("Exporter CSV", false),
            ];
            let entries: &[(&str, bool)] = match menu {
                crate::app::Menu::Module => &module,
                crate::app::Menu::File => &file,
                crate::app::Menu::Edit => &edit,
                crate::app::Menu::Cable => &cable,
                crate::app::Menu::View => &view,
                crate::app::Menu::Simulation => &simulation,
                crate::app::Menu::Inventory => &inventory,
            };
            let x = a.menu_x(menu);
            let height = entries.len() as i32 * 20 + 8;
            self.rect(x, 28, 240, height, RIM)?;
            self.rect(x + 2, 30, 236, height - 4, DARK)?;
            for (i, (label, enabled)) in entries.iter().enumerate() {
                let y = 44 + i as i32 * 20;
                if i == 0 && *enabled {
                    self.rect(x + 4, y - 14, 232, 19, SELECTED)?;
                }
                let active_view = menu == crate::app::Menu::View
                    && matches!(
                        (i, a.view),
                        (1, View::Bundles) | (2, View::Virtual) | (3, View::All)
                    );
                if active_view {
                    self.rect(x + 7, y - 7, 5, 5, TEAL)?;
                }
                self.text(
                    x + if active_view { 18 } else { 10 },
                    y,
                    if i == 0 && *enabled {
                        WHITE
                    } else if *enabled {
                        MUTED
                    } else {
                        RIM
                    },
                    label,
                )?;
            }
        }
        if let Some(context) = a.context_menu {
            self.rect(context.x, context.y, 282, 188, RIM)?;
            self.rect(context.x + 2, context.y + 2, 278, 184, DARK)?;
            for (index, color) in MODULE_COLORS.iter().enumerate() {
                let x = context.x + 8 + index as i32 * 22;
                let selected = a.module_color_index(context.unit) == index;
                self.rect(
                    x,
                    context.y + 8,
                    18,
                    18,
                    if selected { WHITE } else { PANEL },
                )?;
                self.rect(x + 2, context.y + 10, 14, 14, *color)?;
            }
            for (index, label) in [
                "Editer ce module...",
                "Configurer le routage interne...",
                "Renommer l'instance",
                "Pivoter 90 degres",
                "Dupliquer",
                "Enregistrer comme nouveau modele",
                "Supprimer du studio",
            ]
            .iter()
            .enumerate()
            {
                let y = context.y + 52 + index as i32 * 20;
                if index == 6 {
                    self.rect(context.x + 6, y - 14, 270, 1, RIM)?;
                }
                self.text(
                    context.x + 10,
                    y,
                    if index == 6 { RIM } else { MUTED },
                    label,
                )?;
            }
        }
        Ok(())
    }
}
