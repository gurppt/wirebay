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
        if let Some(bar) = a.divider() {
            for face in [View::Rear, View::Front] {
                self.clip(a.camera_for(face).viewport)?;
                self.draw_canvas(a, face)?;
            }
            self.clear_clip()?;
            self.rect(bar.x, bar.y, bar.width, bar.height, DARK)?;
            if bar.width < bar.height {
                self.rect(
                    bar.x + bar.width / 2,
                    bar.y + (bar.height - 24) / 2,
                    1,
                    24,
                    MUTED,
                )?;
            } else {
                self.rect(
                    bar.x + (bar.width - 24) / 2,
                    bar.y + bar.height / 2,
                    24,
                    1,
                    MUTED,
                )?;
            }
        } else {
            self.draw_canvas(a, a.view)?;
        }
        self.chrome(a)?;
        self.present()
    }

    fn clip(&self, viewport: Viewport) -> Result<()> {
        let rect = Rectangle {
            x: viewport.x as i16,
            y: viewport.y as i16,
            width: viewport.width as u16,
            height: viewport.height as u16,
        };
        for gc in self.gcs.values().copied().chain([self.dashed]) {
            self.c
                .set_clip_rectangles(ClipOrdering::UNSORTED, gc, 0, 0, &[rect])?;
        }
        self.c
            .render_set_picture_clip_rectangles(self.text_target, 0, 0, &[rect])?;
        Ok(())
    }

    fn clear_clip(&self) -> Result<()> {
        for gc in self.gcs.values().copied().chain([self.dashed]) {
            self.c.change_gc(gc, &ChangeGCAux::new().clip_mask(0u32))?;
        }
        self.c.render_change_picture(
            self.text_target,
            &x11rb::protocol::render::ChangePictureAux::new().clipmask(0u32),
        )?;
        Ok(())
    }

    fn draw_canvas(&self, a: &App, face: View) -> Result<()> {
        let camera = a.camera_for(face);
        let viewport = camera.viewport;
        let layout = a.layout_for(face);
        let input = a.view == face;
        let origin = camera.screen(p(0., 0.));
        let mut step = 16. * camera.zoom;
        while step < 10. {
            step *= 2.;
        }
        let mut grid = Vec::new();
        let mut x = viewport.x as f64 + (origin.x - viewport.x as f64).rem_euclid(step);
        while x < f64::from(viewport.right()) {
            let mut y = viewport.y as f64 + (origin.y - viewport.y as f64).rem_euclid(step);
            while y < f64::from(viewport.bottom()) {
                grid.push(point(p(x, y)));
                y += step;
            }
            x += step;
        }
        for chunk in grid.chunks(8192) {
            self.c
                .poly_point(CoordMode::ORIGIN, self.buf, self.gcs[&GRID], chunk)?;
        }
        let trace = if input { a.trace() } else { None };
        let selected = if input {
            a.selected_ids()
        } else {
            Default::default()
        };
        let z = camera.zoom;
        let scale = |units: f64| (units * z).round() as i32;
        let cell = scale(GLYPH).max(1);
        let small_cell = scale(5.).max(1);
        let text_width = |text: &str| text.chars().count() as i32 * cell;
        let small_width = |text: &str| text.chars().count() as i32 * small_cell;
        let active_unit = match (input.then_some(&a.drag).and_then(Option::as_ref), &a.sel) {
            (Some(Drag::Block { unit, .. }), _) => Some(*unit),
            (_, Selection::Unit(unit)) if input => Some(*unit),
            _ => None,
        };
        let occupied: HashSet<_> = a
            .doc
            .cables
            .values()
            .filter(|c| c.is_front() == (face == View::Front))
            .flat_map(|c| c.ends().map(|end| (&end.unit, &end.socket)))
            .collect();
        let mut units: Vec<_> = a
            .doc
            .units()
            .filter(|u| face == View::Rear || u.is_bay())
            .collect();
        units.sort_by_key(|unit| Some(*unit) == active_unit);
        for u in units {
            let b = &layout.blocks[&u];
            let s = camera.screen(b.pos);
            let end = camera.screen(b.pos + b.size);
            if end.x < (viewport.x - 6) as f64
                || end.y < (viewport.y - 6) as f64
                || s.x > (viewport.right() + 6) as f64
                || s.y > (viewport.bottom() + 6) as f64
            {
                continue;
            }
            let bh = (end.y - s.y).round() as i32;
            let active = active_unit == Some(u);
            let accent = if active {
                AMBER
            } else if u.is_bay() {
                bay_color(u)
            } else {
                device_color(a, u)
            };
            if u.is_bay() && b.horizontal {
                self.patchbay(a, face, u, accent)?;
            } else {
                self.hardware_block(a, u, accent)?;
            }
            if bh < 23 {
                continue;
            }
            for pin in &b.pins {
                let s = camera.screen(b.pos + pin.offset);
                let px = s.x.round() as i32;
                let py = s.y.round() as i32;
                if py < viewport.y - 12 || py > viewport.bottom() + 12 {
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
                    || a.pending.as_ref() == Some(&pin.end)
                    || matches!(&a.drag, Some(Drag::Plug { from, .. }) if from == &pin.end);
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
                if !(u.is_bay() && b.horizontal) && z >= 0.35 {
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
        if face == View::Rear {
            if input {
                self.virtual_tags(a, &selected, trace)?;
            }
        } else {
            for (&id, cable) in &a.doc.cables {
                if !cable.is_front() {
                    continue;
                }
                let color = if trace == Some(id) || selected.contains(&id) {
                    AMBER
                } else {
                    cable.color.map_or(TEAL, |n| PAINT[n])
                };
                let project = |end| point(camera.screen(layout.anchor(end)));
                self.line(&[project(&cable.a), project(&cable.b)], color)?;
            }
        }
        if let Some(id) = trace {
            let label = format!("C{id:03}");
            for end in a.doc.cables[&id].ends() {
                let center = point(camera.screen(layout.anchor(end)));
                self.dot(center, 5, AMBER, false)?;
                self.endpoint_tag(a, end, &label, AMBER)?;
            }
        }
        match input.then_some(&a.drag).and_then(Option::as_ref) {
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
            }) if face == View::Front => {
                let fixed = a.doc.attached(from).map_or(from, |id| {
                    let cable = &a.doc.cables[&id];
                    if cable.a == *from {
                        &cable.b
                    } else {
                        &cable.a
                    }
                });
                let end = target
                    .as_ref()
                    .map_or(*cursor, |to| camera.screen(layout.anchor(to)));
                self.c.poly_line(
                    CoordMode::ORIGIN,
                    self.buf,
                    self.dashed,
                    &[point(camera.screen(layout.anchor(fixed))), point(end)],
                )?;
            }
            _ => (),
        }
        Ok(())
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
    fn endpoint_tag(
        &self,
        a: &App,
        end: &crate::document::End,
        label: &str,
        color: u32,
    ) -> Result<()> {
        let block = &a.active_layout().blocks[&end.unit];
        let pin = block.pins.iter().find(|pin| pin.end == *end).unwrap();
        let anchor = a.active_camera().screen(block.pos + pin.offset);
        self.pin_tag(anchor, block.horizontal, pin.far_side, label, color)
    }
    fn pin_tag(
        &self,
        anchor: P,
        horizontal: bool,
        far: bool,
        label: &str,
        color: u32,
    ) -> Result<()> {
        let (x, y) = (anchor.x.round() as i32, anchor.y.round() as i32);
        let width = label.chars().count() as i32 * 5 + 6;
        let (left, top) = if horizontal {
            (x - width / 2, if far { y + 11 } else { y - 22 })
        } else {
            (if far { x + 11 } else { x - width - 11 }, y - 5)
        };
        self.rect(left, top, width, 11, DARK)?;
        self.small_text(left + 3, top + 8, color, label)
    }
    fn virtual_tags(
        &self,
        a: &App,
        selected: &std::collections::BTreeSet<u32>,
        trace: Option<u32>,
    ) -> Result<()> {
        use crate::document::End;
        let focus = match a.sel {
            Selection::Unit(unit) => Some(unit),
            _ => None,
        };
        if focus.is_none() && selected.is_empty() {
            return Ok(());
        }
        let layout = a.active_layout();
        let camera = a.active_camera();
        let mut rows: BTreeMap<_, Vec<(u32, &End, P)>> = BTreeMap::new();
        for (&id, cable) in &a.doc.cables {
            if cable.is_front()
                || trace == Some(id)
                || !(selected.contains(&id)
                    || focus.is_some_and(|unit| cable.ends().any(|e| e.unit == unit)))
            {
                continue;
            }
            for end in cable.ends() {
                let block = &layout.blocks[&end.unit];
                let pin = block.pins.iter().find(|pin| pin.end == *end).unwrap();
                let anchor = camera.screen(block.pos + pin.offset);
                rows.entry((end.unit, pin.far_side))
                    .or_default()
                    .push((id, end, anchor));
            }
        }
        for ((unit, far), mut tags) in rows {
            let horizontal = layout.blocks[&unit].horizontal;
            let axis = |p: P| if horizontal { p.x } else { p.y };
            tags.sort_by(|a, b| axis(a.2).total_cmp(&axis(b.2)));
            let gap = if horizontal { 33. } else { 13. };
            let color = device_color(a, unit);
            if tags.windows(2).any(|w| axis(w[1].2) - axis(w[0].2) < gap) {
                let count = tags
                    .iter()
                    .map(|(id, _, _)| id)
                    .collect::<HashSet<_>>()
                    .len();
                let first = tags.first().unwrap().2;
                let last = tags.last().unwrap().2;
                let anchor = p((first.x + last.x) / 2., (first.y + last.y) / 2.);
                self.pin_tag(anchor, horizontal, far, &format!("{count} cordons"), color)?;
            } else {
                for (id, end, _) in tags {
                    self.endpoint_tag(a, end, &format!("C{id:03}"), color)?;
                }
            }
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
            (160, 72, "REAR", a.view == View::Rear),
            (238, 72, "FRONT", a.view == View::Front),
            (316, 72, "SPLIT", a.split.is_some()),
        ] {
            self.rect(x, 33, width, 22, if active { TEAL_DARK } else { DARK })?;
            self.text(x + 10, 49, if active { TEAL } else { WHITE }, label)?;
        }
        self.text(
            w - 92,
            49,
            MUTED,
            &format!("{:3.0}%", a.active_camera().zoom * 100.),
        )?;
        self.text(w - 44, 49, WHITE, "GLOBAL")?;
        self.rect(0, HEADER, SIDEBAR, h - HEADER, PANEL)?;
        self.rect(SIDEBAR - 2, HEADER, 2, h - HEADER, DARK)?;
        let panel_title = if a.view == View::Rear {
            format!("PARC   {}", a.doc.count())
        } else {
            "PATCHBAYS".into()
        };
        self.text(12, HEADER + 26, TEAL, &panel_title)?;
        for (i, u) in a
            .visible_units()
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
        let front = a.view == View::Front;
        let count = a
            .doc
            .cables
            .values()
            .filter(|c| c.is_front() == front)
            .count();
        let summary = if front {
            format!("FRONT | {count} CORDONS")
        } else {
            format!("REAR | {} MODULES | {count} CABLES", a.doc.count())
        };
        self.text(12, h - 9, AMBER, &summary)?;
        let message = match (&a.hover, a.trace()) {
            (Some(Hit::Pin(end)), _) => {
                let socket = a.doc.socket(end).unwrap();
                let cable = a.doc.attached(end);
                let label = a.doc.patch_label(end);
                let id = cable.map(|id| format!("C{id:03} / ")).unwrap_or_default();
                if let Some(label) = label {
                    format!(
                        "{id}{} / {}  >  {} / {} / {}",
                        end.unit,
                        socket.label,
                        label.label,
                        label.group,
                        if label.automatic { "AUTO" } else { "OVERRIDE" }
                    )
                } else if let Some(id) = cable {
                    a.cable_label(id)
                } else {
                    format!("{} / {} / Prise libre", end.unit, socket.label)
                }
            }
            (Some(Hit::Mode(unit, pair)), _) => a.normal_mode_status(*unit, *pair),
            (_, Some(id)) => a.cable_label(id),
            (Some(Hit::Unit(u)), _) => format!("{} / {}", u, a.doc.name(*u)),
            _ => a.status.clone(),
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
                "Selection des cordons par leurs prises"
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
            ];
            let view = [
                ("Vue globale                  F", true),
                ("Arriere / connexions virtuelles", true),
                ("Facades de patchbay", true),
                ("Pivoter le module              R", a.view == View::Rear),
                ("Split cote a cote", true),
                ("Split haut / bas", true),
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
                    && matches!((i, a.view), (1, View::Rear) | (2, View::Front));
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
