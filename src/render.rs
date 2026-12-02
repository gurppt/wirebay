mod bitmap;
mod cable_props;
mod editor;
mod files;
mod hardware;
mod inventory;
mod multipairs;
mod patch_labels;
mod patchbay;
mod paths;
mod presets;
mod shortcuts;
mod text;
use crate::{
    app::{App, Drag, Hit, Selection, View, LIST_START},
    document::ConnectorKind,
    instance::UnitId,
    layout::*,
};
use std::collections::{BTreeMap, HashSet};
use text::{BitmapFont, Face, TextStyle, MAIN_CELL, SMALL_CELL};
use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ERROR: u32 = 0xf96562;
const CONNECTOR_RING: u16 = CONNECTOR_RADIUS + 2;
const PAINT: [u32; 4] = [TEAL, VIOLET, BLUE, AMBER];
fn bay_color(a: &App, unit: UnitId) -> u32 {
    let number = a
        .doc
        .alias(unit)
        .strip_prefix("PB-")
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(1);
    [TEAL, VIOLET, BLUE, GREEN, AMBER, PINK][number.saturating_sub(1) % 6]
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
pub(crate) const MODULE_COLORS: [u32; wirebay::document::project::MODULE_COLOR_COUNT] = [
    TEAL, AMBER, BLUE, VIOLET, GREEN, RED, ORANGE, CYAN, PINK, SAND,
];
fn device_color(a: &App, device: UnitId) -> u32 {
    a.module_colors.get(&device).map_or_else(
        || a.doc.unit_patch_color(device).rgb(),
        |&n| MODULE_COLORS[n],
    )
}
fn signal_color(signal: &wirebay::simulation::Signal) -> u32 {
    if signal.conflict {
        ERROR
    } else if signal.confirmed.len() > 1 {
        WHITE
    } else if let Some(&source) = signal.confirmed.first() {
        source_color(source)
    } else {
        AMBER
    }
}
fn source_color(source: usize) -> u32 {
    [TEAL, BLUE, VIOLET, GREEN, ORANGE, CYAN, PINK][source % 7]
}
pub struct Surface<'a> {
    c: &'a RustConnection,
    win: u32,
    buf: u32,
    depth: u8,
    gcs: BTreeMap<u32, u32>,
    main_font: BitmapFont,
    small_font: BitmapFont,
    bold_font: Option<BitmapFont>,
    small_gcs: BTreeMap<u32, u32>,
    bold_gcs: BTreeMap<u32, u32>,
    size: (u16, u16),
    dashed: u32,
    masks: [u32; 3],
    connectors: bitmap::Bitmap,
    about_logo: Option<bitmap::Bitmap>,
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
        let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
        let connectors = bitmap::CONNECTORS.upload(c, win, screen.root_depth, masks)?;
        let missing_font =
            "Polices bitmap X11 absentes. Installer xfonts-base (Terminus en option).";
        let main_font = BitmapFont::open(c, Face::Main)?.ok_or(missing_font)?;
        let small_font = BitmapFont::open(c, Face::Small)?.ok_or(missing_font)?;
        let bold_font = BitmapFont::open(c, Face::Bold)?;
        let buf = c.generate_id()?;
        c.create_pixmap(screen.root_depth, buf, win, w, h)?
            .check()?;
        let mut gcs = BTreeMap::new();
        let mut small_gcs = BTreeMap::new();
        let mut bold_gcs = BTreeMap::new();
        for color in [
            BG, GRID, DARK, PANEL, RIM, WHITE, MUTED, AMBER, TEAL, TEAL_DARK, SELECTED, BLUE,
            VIOLET, GREEN, RED, ORANGE, CYAN, PINK, SAND, ERROR,
        ] {
            let pixel = bitmap::true_color(color, masks);
            for (font, map) in [
                (Some(&main_font), &mut gcs),
                (Some(&small_font), &mut small_gcs),
                (bold_font.as_ref(), &mut bold_gcs),
            ] {
                let Some(font) = font else {
                    continue;
                };
                let gc = c.generate_id()?;
                c.create_gc(
                    gc,
                    win,
                    &CreateGCAux::new()
                        .foreground(pixel)
                        .font(font.id)
                        .graphics_exposures(0),
                )?;
                map.insert(color, gc);
            }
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
            main_font,
            small_font,
            bold_font,
            small_gcs,
            bold_gcs,
            size: (w, h),
            masks,
            connectors,
            about_logo: None,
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
        self.raster_text(x, y, color, MAIN_CELL, s)
    }
    fn text_fit(&self, x: i32, y: i32, room: i32, color: u32, s: &str) -> Result<()> {
        let count = (room.max(0) / i32::from(MAIN_CELL)) as usize;
        if count == 0 {
            return Ok(());
        }
        if s.chars().count() <= count {
            return self.text(x, y, color, s);
        }
        let label: String = s
            .chars()
            .take(count.saturating_sub(1))
            .chain(['…'])
            .collect();
        self.text(x, y, color, &label)
    }
    fn small_text(&self, x: i32, y: i32, color: u32, s: &str) -> Result<()> {
        self.raster_text(x, y, color, SMALL_CELL, s)
    }
    fn text_baseline(&self, top: i32, bottom: i32, advance: u8) -> Option<i32> {
        let font = if advance == MAIN_CELL {
            &self.main_font
        } else {
            &self.small_font
        };
        font.baseline(top, bottom)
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
        let (font, gc) = match (
            style.advance,
            self.bold_font.as_ref().filter(|_| style.bold),
        ) {
            (MAIN_CELL, Some(font)) => (font, self.bold_gcs[&color]),
            (MAIN_CELL, None) => (&self.main_font, self.gcs[&color]),
            (SMALL_CELL, _) => (&self.small_font, self.small_gcs[&color]),
            _ => return Ok(()),
        };
        let advance = i32::from(style.advance);
        let margin = advance * 2;
        if y < -margin
            || y > i32::from(self.size.1) + margin
            || x >= i32::from(self.size.0)
            || x + s.chars().take(250).count() as i32 * advance < -margin
        {
            return Ok(());
        }
        let (items, len) = font.items(s);
        if len <= 2 {
            return Ok(());
        }
        self.c
            .poly_text16(self.buf, gc, x as i16, y as i16, &items[..len])?;
        if style.bold && style.advance == MAIN_CELL && self.bold_font.is_none() {
            self.c
                .poly_text16(self.buf, gc, x as i16 + 1, y as i16, &items[..len])?;
        }
        Ok(())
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
    pub fn draw(&mut self, a: &App) -> Result<()> {
        let (w, h) = (a.width, a.height);
        let size = (w as u16, h as u16);
        if size != self.size {
            let new = self.c.generate_id()?;
            self.c
                .create_pixmap(self.depth, new, self.win, size.0, size.1)?
                .check()?;
            self.c.free_pixmap(self.buf)?;
            self.buf = new;
            self.size = size;
        }
        if let Some(dialog) = &a.files.dialog {
            self.rect(0, 0, w, h, BG)?;
            self.file_dialog(a, dialog)?;
            return self.present();
        }
        if let Some(editor) = &a.shortcuts {
            self.shortcut_editor(a, editor)?;
            return self.present();
        }
        if a.paths.open {
            self.rect(0, 0, w, h, BG)?;
            self.path_panel(a)?;
            return self.present();
        }
        if a.label_editor.is_some() {
            self.rect(0, 0, w, h, BG)?;
            self.label_panel(a)?;
            return self.present();
        }
        if a.multipair_panel.is_some() {
            self.rect(0, 0, w, h, BG)?;
            self.multipair_panel(a)?;
            return self.present();
        }
        if a.inventory.is_some() {
            self.rect(0, 0, w, h, BG)?;
            self.inventory_panel(a)?;
            return self.present();
        }
        if a.presets.is_some() {
            self.rect(0, 0, w, h, BG)?;
            self.preset_panel(a)?;
            return self.present();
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
        let cabled = a.doc.cabled_ports();
        if let Some(bar) = a.divider() {
            for face in [View::Rear, View::Front] {
                self.clip(a.camera_for(face).viewport)?;
                self.draw_canvas(a, face, &cabled)?;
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
            self.draw_canvas(a, a.view, &cabled)?;
        }
        self.chrome(a)?;
        if let Some(dialog) = &a.connect_to {
            self.connect_dialog(a, dialog)?;
        }
        if let Some(dialog) = &a.bay_dialog {
            self.bay_dialog(a, dialog)?;
        }
        if let Some(about) = &a.about {
            self.draw_about(a, about)?;
        }
        self.present()
    }

    fn draw_about(&mut self, a: &App, about: &crate::app::About) -> Result<()> {
        use crate::app::About;
        if self.about_logo.is_none() {
            self.about_logo = Some(bitmap::LOGO.upload(self.c, self.win, self.depth, self.masks)?);
        }
        let logo = self.about_logo.as_ref().unwrap();
        let box_area = About::bounds(a.width, a.height);
        let close = About::close_button(box_area);
        let Viewport {
            x,
            y,
            width,
            height,
        } = box_area;
        self.rect(x, y, width, height, RIM)?;
        self.rect(x + 1, y + 1, width - 2, height - 2, DARK)?;
        self.rect(x + 1, y + 1, width - 2, 23, PANEL)?;
        self.text(x + 10, y + 16, TEAL, "À PROPOS DE WIREBAY")?;
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 14, close.y + 13, WHITE, "Fermer")?;
        let w = i32::from(logo.width);
        let h = i32::from(logo.height);
        logo.draw(
            self,
            Viewport {
                x: 0,
                y: 0,
                width: w,
                height: h,
            },
            Point {
                x: (x + (width - w) / 2) as i16,
                y: (y + 40) as i16,
            },
            box_area,
        )?;
        let start = y + 217;
        for (index, line) in about.text.lines().enumerate() {
            let baseline = start + index as i32 * 15;
            if baseline > box_area.bottom() - 13 {
                break;
            }
            self.text_fit(x + 18, baseline, width - 36, WHITE, line)?;
        }
        Ok(())
    }

    fn window_viewport(&self) -> Viewport {
        Viewport {
            x: 0,
            y: 0,
            width: self.size.0.into(),
            height: self.size.1.into(),
        }
    }

    fn clip(&self, viewport: Viewport) -> Result<()> {
        let rect = Rectangle {
            x: viewport.x as i16,
            y: viewport.y as i16,
            width: viewport.width as u16,
            height: viewport.height as u16,
        };
        for gc in self
            .gcs
            .values()
            .chain(self.small_gcs.values())
            .chain(self.bold_gcs.values())
            .copied()
            .chain([self.dashed])
        {
            self.c
                .set_clip_rectangles(ClipOrdering::UNSORTED, gc, 0, 0, &[rect])?;
        }
        Ok(())
    }

    fn clear_clip(&self) -> Result<()> {
        for gc in self
            .gcs
            .values()
            .chain(self.small_gcs.values())
            .chain(self.bold_gcs.values())
            .copied()
            .chain([self.dashed])
        {
            self.c.change_gc(gc, &ChangeGCAux::new().clip_mask(0u32))?;
        }
        Ok(())
    }

    fn draw_canvas(
        &self,
        a: &App,
        face: View,
        cabled: &crate::document::CabledPorts<'_>,
    ) -> Result<()> {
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
        let trace = a
            .trace()
            .filter(|id| a.doc.cables[id].is_front() == (face == View::Front));
        let selected = if input {
            a.selected_ids()
        } else {
            Default::default()
        };
        let z = camera.zoom;
        let scale = |units: f64| (units * z).round() as i32;
        let cell = i32::from(MAIN_CELL);
        let small_cell = i32::from(SMALL_CELL);
        let text_width = |text: &str| text.chars().count() as i32 * cell;
        let small_width = |text: &str| text.chars().count() as i32 * small_cell;
        let active_unit = match (input.then_some(&a.drag).and_then(Option::as_ref), &a.sel) {
            (Some(Drag::Block { unit, .. }), _) => Some(*unit),
            (_, Selection::Unit(unit)) if input => Some(*unit),
            _ => None,
        };
        let unit_is_active = |unit| active_unit == Some(unit) || (input && a.unit_selected(unit));
        let group_selected = input && matches!(a.sel, Selection::Units(_));
        if face == View::Rear && input {
            self.multipair_fanout(a, &selected)?;
        }
        if face == View::Rear && a.show_rear_links {
            for (&pair, ids) in &a.rear_links {
                let (start, end, center) = a.rear_line(pair);
                let active = unit_is_active(pair.0)
                    || unit_is_active(pair.1)
                    || ids.iter().any(|id| selected.contains(id));
                let signal = a.signal.as_ref().and_then(|_| {
                    ids.iter()
                        .filter_map(|id| a.rear_cable_signal(pair, &a.doc.cables[id]))
                        .max_by_key(|s| (s.conflict, s.confirmed.len(), s.possible.len()))
                });
                let color = if a.hover == Some(Hit::Relation(pair)) {
                    AMBER
                } else if let Some(signal) = signal {
                    signal_color(signal)
                } else if active {
                    TEAL
                } else if active_unit.is_some() || group_selected || !selected.is_empty() {
                    GRID
                } else {
                    RIM
                };
                if !(input && a.shown_multipair.is_some() && ids == &selected) {
                    self.line(&[point(start), point(end)], color)?;
                }
                let width = crate::app::badge_width(ids.len());
                let x = center.x.round() as i32 - width / 2;
                let y = center.y.round() as i32;
                self.rect(x, y - 6, width, 13, DARK)?;
                self.small_text(x + 3, y + 3, color, &format!("x{}", ids.len()))?;
            }
        }
        let mut units: Vec<_> = a
            .doc
            .units()
            .filter(|&u| face == View::Rear || a.doc.is_bay(u))
            .collect();
        units.sort_by_key(|&unit| unit_is_active(unit));
        let mut front_icons = Vec::new();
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
            let active = unit_is_active(u);
            let bay = a.doc.is_bay(u);
            let accent = if active {
                AMBER
            } else if bay {
                bay_color(a, u)
            } else {
                device_color(a, u)
            };
            if bay && b.horizontal {
                self.patchbay(a, face, u, accent, cabled)?;
            } else {
                self.hardware_block(a, u, accent)?;
            }
            if !b.ports_visible(camera) {
                continue;
            }
            for pin in &b.pins {
                let s = camera.screen(b.pos + pin.offset);
                let px = s.x.round() as i32;
                let py = s.y.round() as i32;
                if py < viewport.y - 12 || py > viewport.bottom() + 12 {
                    continue;
                }
                let connected = cabled.occupied(&pin.end);
                let center = point(s);
                let spacing = b.pin_pitch(pin) * z;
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
                    || a.paths.draft_contains(&pin.end)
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
                let signal = a.signal_at(&pin.end);
                let socket = a.doc.socket(&pin.end).unwrap();
                let kind = socket.connector_kind();
                let frame = if connector_icon_fits(a.show_connector_icons, spacing) {
                    bitmap::connector_frame(kind, hovered || candidate.is_some())
                } else {
                    None
                };
                let typed_port = frame.is_some();
                let marker_ring = if typed_port {
                    CONNECTOR_RING
                } else {
                    radius + 2
                };
                if let Some(frame) = frame {
                    if face == View::Front {
                        front_icons.push((center, frame));
                    } else {
                        self.draw_connector(center, frame, viewport)?;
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
                if (hovered && !typed_port) || picked || candidate.is_some() {
                    self.dot(center, marker_ring, color, false)?;
                }
                if candidate == Some(false) {
                    self.line(&[point(s + p(-4., -4.)), point(s + p(4., 4.))], ERROR)?;
                }
                if let Some(signal) = signal {
                    let r = marker_ring + 1;
                    self.dot(center, r, signal_color(signal), false)?;
                    if signal.conflict {
                        let r = f64::from(r);
                        self.line(&[point(s + p(-r, -r)), point(s + p(r, r))], ERROR)?;
                        self.line(&[point(s + p(r, -r)), point(s + p(-r, r))], ERROR)?;
                    }
                }
                if !(bay && b.horizontal)
                    && (b.horizontal && bh >= 41 || !b.horizontal && spacing >= 12.)
                {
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
                    let rim = i32::from(marker_ring);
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
                    if !bay && bh >= 68 && b.horizontal {
                        let code = kind.short();
                        let badge_w = small_width(code) + scale(8.);
                        if spacing >= f64::from(badge_w + scale(4.)) {
                            let badge_x = px - badge_w / 2;
                            let baseline = ty + scale(if pin.far_side { -12. } else { 10. });
                            let badge_y = baseline - scale(7.);
                            let badge_h = scale(9.);
                            let fits = if pin.far_side {
                                badge_y >= py - scale(32.)
                            } else {
                                badge_y + badge_h <= py + scale(32.)
                            };
                            if typed_port && !fits {
                                continue;
                            }
                            let badge_color = match kind {
                                ConnectorKind::Trs => BLUE,
                                ConnectorKind::Ts => AMBER,
                                ConnectorKind::XlrFemale | ConnectorKind::XlrMale => TEAL,
                                ConnectorKind::Rca => VIOLET,
                                ConnectorKind::Unknown => RIM,
                            };
                            self.rect(badge_x, badge_y, badge_w, badge_h, DARK)?;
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
                } else if a.signal.is_some() {
                    a.signal_at(&cable.a).map_or(RIM, signal_color)
                } else {
                    cable.color.map_or(TEAL, |n| PAINT[n])
                };
                let start = camera.screen(layout.anchor(&cable.a));
                let end = camera.screen(layout.anchor(&cable.b));
                self.line(&[point(start), point(end)], color)?;
                if let Some((from_a, signal)) = a.signal.as_ref().and_then(|sim| {
                    Some((
                        sim.front_flows_from_a(id)?,
                        sim.contact(&cable.a, wirebay::simulation::Contact::Jack)?,
                    ))
                }) {
                    let (from, to) = if from_a { (start, end) } else { (end, start) };
                    self.signal_marks(from, to, signal, a.signal_frame, viewport)?;
                }
            }
        }
        if let Some(id) = trace {
            let label = format!("C{id:03}");
            for end in a.doc.cables[&id].ends() {
                self.endpoint_ring(a, end, 8)?;
                self.endpoint_tag(a, end, &label, AMBER)?;
            }
        }
        if input {
            if let Some(target) = a
                .connect_to
                .as_ref()
                .and_then(|dialog| dialog.validate(a).ok())
            {
                self.endpoint_ring(a, &target, 7)?;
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
        for (center, frame) in front_icons {
            self.draw_connector(center, frame, viewport)?;
        }
        self.path_marker(a, face)
    }

    fn signal_marks(
        &self,
        from: P,
        to: P,
        signal: &wirebay::simulation::Signal,
        frame: u64,
        viewport: Viewport,
    ) -> Result<()> {
        let delta = to - from;
        let length = delta.x.hypot(delta.y);
        if length < 12. {
            return Ok(());
        }
        let count = signal.confirmed.len().min(3).min((length / 12.) as usize);
        for (i, &source) in signal.confirmed.iter().take(count).enumerate() {
            let run = length - 8.;
            let at = 4. + ((frame as f64 * 8.) + i as f64 * run / count as f64).rem_euclid(run);
            let pos = from + p(delta.x * at / length, delta.y * at / length);
            if viewport.contains(pos) {
                self.rect(
                    pos.x.round() as i32 - 2,
                    pos.y.round() as i32 - 2,
                    4,
                    4,
                    source_color(source),
                )?;
            }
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
    fn connect_dialog(&self, a: &App, dialog: &crate::app::ConnectTo) -> Result<()> {
        use crate::app::ConnectTo;
        let b = ConnectTo::bounds(a.width, a.height);
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        let label = &a.doc.socket(&dialog.from).unwrap().label;
        self.text_fit(
            b.x + 8,
            b.y + 16,
            b.width - 88,
            TEAL,
            &format!("CONNECTER  {} / {label}", a.doc.alias(dialog.from.unit)),
        )?;
        self.text(b.right() - 60, b.y + 16, MUTED, "Annuler")?;
        self.rect(
            b.x + 8,
            b.y + 31,
            b.width - 16,
            23,
            if dialog.replace_text { SELECTED } else { PANEL },
        )?;
        self.text_fit(b.x + 13, b.y + 47, b.width - 26, WHITE, &dialog.input)?;
        let (color, message, enabled) = if dialog.input.is_empty() {
            (
                MUTED,
                "Saisir une adresse, par exemple PB01T04".to_owned(),
                false,
            )
        } else {
            match dialog.validate(a) {
                Ok(end) => (
                    TEAL,
                    format!(
                        "{} / {} / {} / Libre",
                        a.doc.alias(end.unit),
                        if end.is_front() { "Front" } else { "Rear" },
                        a.doc.socket(&end).unwrap().label
                    ),
                    true,
                ),
                Err(error) => (AMBER, error.to_owned(), false),
            }
        };
        self.text_fit(b.x + 8, b.y + 76, b.width - 16, color, &message)?;
        let button = ConnectTo::button(b);
        self.rect(button.x, button.y, button.width, button.height, PANEL)?;
        self.text(
            button.x + 6,
            button.y + 15,
            if enabled { WHITE } else { RIM },
            "Valider / Entree",
        )
    }

    fn bay_dialog(&self, a: &App, dialog: &crate::app::BayDialog) -> Result<()> {
        use crate::app::BayDialog;
        let b = BayDialog::bounds(a.width, a.height);
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        let (title, label, action) = if dialog.rename.is_some() {
            ("RENOMMER LA PATCHBAY", "Nom", "Renommer")
        } else {
            ("AJOUTER UNE PATCHBAY TRS", "Paires", "Ajouter")
        };
        self.text(b.x + 8, b.y + 16, TEAL, title)?;
        self.text(b.right() - 57, b.y + 16, MUTED, "Annuler")?;
        self.text(b.x + 9, b.y + 49, MUTED, label)?;
        self.rect(
            b.x + 61,
            b.y + 33,
            b.width - 71,
            23,
            if dialog.replace { SELECTED } else { PANEL },
        )?;
        self.text_fit(b.x + 68, b.y + 49, b.width - 83, WHITE, &dialog.input)?;
        let button = BayDialog::button(b);
        self.rect(button.x, button.y, button.width, button.height, TEAL_DARK)?;
        self.text(button.x + 9, button.y + 15, TEAL, action)?;
        self.text_fit(b.x + 9, b.y + 72, b.width - 18, AMBER, &dialog.error)
    }
    fn endpoint_ring(
        &self,
        a: &App,
        end: &crate::document::End,
        fallback_radius: u16,
    ) -> Result<()> {
        let face = if end.is_front() {
            View::Front
        } else {
            View::Rear
        };
        let block = &a.layout_for(face).blocks[&end.unit];
        let camera = a.camera_for(face);
        let pin = block.pins.iter().find(|pin| pin.end == *end).unwrap();
        let has_icon = block.ports_visible(camera)
            && connector_icon_fits(a.show_connector_icons, block.pin_pitch(pin) * camera.zoom)
            && a.doc
                .socket(end)
                .is_some_and(|socket| socket.connector_kind() != ConnectorKind::Unknown);
        let radius = if has_icon {
            CONNECTOR_RING
        } else {
            fallback_radius
        };
        self.dot(
            point(camera.screen(block.pos + pin.offset)),
            radius,
            AMBER,
            false,
        )
    }

    fn endpoint_tag(
        &self,
        a: &App,
        end: &crate::document::End,
        label: &str,
        color: u32,
    ) -> Result<()> {
        let face = if end.is_front() {
            View::Front
        } else {
            View::Rear
        };
        let block = &a.layout_for(face).blocks[&end.unit];
        let pin = block.pins.iter().find(|pin| pin.end == *end).unwrap();
        let anchor = a.camera_for(face).screen(block.pos + pin.offset);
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
        let gap = (i32::from(CONNECTOR_RING) + 1).max(11);
        let (left, top) = if horizontal {
            (x - width / 2, if far { y + gap } else { y - gap - 11 })
        } else {
            (if far { x + gap } else { x - width - gap }, y - 5)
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
        self.rect(0, MENU_BAR, w, HEADER - MENU_BAR - 2, PANEL)?;
        for (x, width, label, active) in [
            (8, 76, "+ MODULE", false),
            (90, 64, "+ PB", false),
            (160, 72, "REAR", a.view == View::Rear),
            (238, 72, "FRONT", a.view == View::Front),
            (316, 72, "SPLIT", a.split.is_some()),
        ] {
            self.rect(x, 31, width, 20, if active { TEAL_DARK } else { DARK })?;
            self.text(x + 10, 46, if active { TEAL } else { WHITE }, label)?;
        }
        self.text(
            w - 92,
            46,
            MUTED,
            &format!("{:3.0}%", a.active_camera().zoom * 100.),
        )?;
        self.text(w - 44, 46, WHITE, "GLOBAL")?;
        self.rect(0, HEADER, SIDEBAR, h - HEADER, PANEL)?;
        self.rect(SIDEBAR - 2, HEADER, 2, h - HEADER, DARK)?;
        let panel_title = if a.view == View::Rear {
            format!("PARC   {}", a.doc.count())
        } else {
            "PATCHBAYS".into()
        };
        self.text(12, HEADER + 22, TEAL, &panel_title)?;
        for (i, u) in a
            .visible_units()
            .skip(a.sidebar_offset)
            .take(a.sidebar_rows())
            .enumerate()
        {
            let y = LIST_START + i as i32 * a.step();
            let active = a.unit_selected(u);
            if active {
                self.rect(5, y, SIDEBAR - 12, a.step(), DARK)?;
                self.rect(5, y, 3, a.step(), AMBER)?;
            }
            let baseline = y + a.step() / 2 + 4;
            let bay = a.doc.is_bay(u);
            let c = if active {
                AMBER
            } else if bay {
                bay_color(a, u)
            } else {
                MUTED
            };
            self.rect(14, baseline - 7, 7, 6, c)?;
            self.rect(15, baseline - 6, 5, if bay { 1 } else { 4 }, PANEL)?;
            let label = if bay
                && a.doc.name(u) == a.doc.alias(u)
                && a.doc
                    .device(u)
                    .is_some_and(|definition| definition.name == "Samson S-Patch Plus")
            {
                format!("{}  SAMSON", a.doc.alias(u))
            } else {
                a.doc.name(u).into()
            };
            self.text_fit(30, baseline, SIDEBAR - 38, c, &label)?;
        }
        let library = a.sidebar_library();
        self.rect(library.x, library.y, library.width, library.height, DARK)?;
        self.text(library.x + 14, library.y + 16, WHITE, "BIBLIOTHÈQUE…")?;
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
        let summary = if let Some(signal) = &a.signal {
            format!(
                "{summary} / SIM {}",
                a.signal_sources.len() - signal.rejected_sources.len()
            )
        } else {
            summary
        };
        self.text_fit(12, h - 9, 258, AMBER, &summary)?;
        let message =
            match (&a.hover, a.trace()) {
                (Some(Hit::Pin(end)), _) => {
                    let socket = a.doc.socket(end).unwrap();
                    let cable = a.doc.attached(end);
                    let label = a.doc.patch_label(end);
                    let id = cable.map(|id| format!("C{id:03} / ")).unwrap_or_default();
                    if let Some(label) = label {
                        format!(
                            "{id}{} / {}  >  {} / {} / {}",
                            a.doc.alias(end.unit),
                            socket.label,
                            label.label,
                            label.group,
                            if label.automatic { "AUTO" } else { "OVERRIDE" }
                        )
                    } else if let Some(id) = cable {
                        a.cable_label(id)
                    } else {
                        format!("{} / {} / Prise libre", a.doc.alias(end.unit), socket.label)
                    }
                }
                (Some(Hit::Mode(unit, pair)), _) => a.normal_mode_status(*unit, *pair),
                (Some(Hit::Relation(pair)), _) => format!(
                    "{} / {} / {} cordons",
                    a.doc.alias(pair.0),
                    a.doc.alias(pair.1),
                    a.rear_links[pair].len()
                ),
                (_, Some(id)) => a.cable_label(id),
                (Some(Hit::Unit(u)), _) => format!("{} / {}", a.doc.alias(*u), a.doc.name(*u)),
                _ => {
                    a.signal.as_ref().map_or_else(
                        || a.status.clone(),
                        |signal| {
                            format!(
                    "Simulation / {} insert(s) indetermines / {} entree(s) sans trajet{}",
                    signal.unresolved_inserts.len(),
                    signal.undefined_inputs.len(),
                    if signal.feedback { " / Boucle potentielle" } else { "" },
                )
                        },
                    )
                }
            };
        let message = if let Some(Hit::Pin(end)) = &a.hover {
            if let Some(contacts) = a.insert_signal_hint(end) {
                format!("{contacts} / {message}")
            } else {
                match a.signal_at(end) {
                    Some(s) if s.conflict => format!("CONFLIT / {message}"),
                    Some(s) if !s.confirmed.is_empty() => {
                        format!("{} signal(s) / {message}", s.confirmed.len())
                    }
                    Some(_) => format!("Signal indetermine / {message}"),
                    None => message,
                }
            }
        } else {
            message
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
                    .map(|e| {
                        format!(
                            "Relacher : {} / {}",
                            a.doc.alias(e.unit),
                            a.doc.socket(e).unwrap().label
                        )
                    })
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
        let located = a.paths.located.and_then(|index| a.paths.cases.get(index));
        let message = if a.paths.draft.is_some() {
            a.status.clone()
        } else if let Some(case) = located.filter(|_| a.hover.is_none() && a.drag.is_none()) {
            format!(
                "{} / {}",
                case.test.name,
                crate::app::outcome_label(&case.result)
            )
        } else {
            message
        };
        self.text_fit(280, h - 9, (w - 286).max(0), WHITE, &message)?;
        if let Some(menu) = a.menu {
            use crate::app::{MENU_PADDING, MENU_ROW};
            use crate::commands::{menu_entries, Command};
            let bounds = a.menu_bounds(menu);
            self.rect(bounds.x, bounds.y, bounds.width, bounds.height, RIM)?;
            self.rect(
                bounds.x + 1,
                bounds.y + 1,
                bounds.width - 2,
                bounds.height - 2,
                DARK,
            )?;
            for (i, &command) in menu_entries(menu).iter().enumerate() {
                let label = match (command, a.show_connector_icons, a.animate_signal) {
                    (Command::ToggleConnectorIcons, true, _) => "[x] Icônes de connectique",
                    (Command::ToggleConnectorIcons, false, _) => "[ ] Icônes de connectique",
                    (Command::AnimateSignal, _, true) => "[x] Animer les signaux Front",
                    (Command::AnimateSignal, _, false) => "[ ] Animer les signaux Front",
                    _ => command.label(),
                };
                let enabled = a.available(command);
                let shortcut = a.keymap.chord(command).map(|c| c.label());
                let y = bounds.y + MENU_PADDING + i as i32 * MENU_ROW;
                if i == a.menu_row {
                    self.rect(bounds.x + 3, y, bounds.width - 6, MENU_ROW, SELECTED)?;
                }
                let sx = shortcut.as_ref().map_or(bounds.right() - 8, |key| {
                    bounds.right() - 8 - key.chars().count() as i32 * 6
                });
                self.text_fit(
                    bounds.x + 8,
                    y + 13,
                    sx - bounds.x - 22,
                    if enabled { WHITE } else { RIM },
                    label,
                )?;
                if let Some(chord) = shortcut {
                    self.text(sx, y + 13, if enabled { MUTED } else { RIM }, &chord)?;
                }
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
                    if a.available(App::MODULE_ACTIONS[index]) {
                        MUTED
                    } else {
                        RIM
                    },
                    label,
                )?;
            }
        }
        Ok(())
    }
}
