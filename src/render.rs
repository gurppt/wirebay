mod bay_editor;
mod bitmap;
mod cable_props;
mod dock;
mod editor;
mod files;
mod hardware;
mod inventory;
mod matrix;
mod multipairs;
mod patch_labels;
mod patchbay;
mod paths;
mod preferences;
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
const ERROR: u32 = crate::app::INTERACTION_COLORS[4];
const PICKED: u32 = crate::app::INTERACTION_COLORS[0];
const ACTIVE: u32 = crate::app::INTERACTION_COLORS[1];
const READY: u32 = crate::app::INTERACTION_COLORS[2];
const PENDING: u32 = crate::app::INTERACTION_COLORS[3];
const CONNECTOR_RING: u16 = CONNECTOR_RADIUS + 2;
fn bay_color(a: &App, unit: UnitId) -> u32 {
    let number = a
        .doc
        .alias(unit)
        .strip_prefix("PB")
        .and_then(|n| n.trim_start_matches('-').parse::<usize>().ok())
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
fn device_color(a: &App, device: UnitId) -> u32 {
    a.preferences.devices[a.module_color_index(device)]
}
fn cable_color(a: &App, cable: &crate::document::Cable) -> u32 {
    a.cable_owner(cable)
        .map_or(TEAL, |unit| device_color(a, unit))
}
fn label_color(a: &App, color: crate::document::PatchColor) -> u32 {
    if let crate::document::PatchColor::Palette(slot) = color {
        a.preferences
            .labels
            .get(usize::from(slot))
            .copied()
            .unwrap_or_else(|| color.rgb())
    } else {
        color.rgb()
    }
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
fn shade(rgb: u32, amount: u32, scale: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            let channel = |c| (c >> shift) & 255u32;
            let base = channel(BG);
            ((channel(rgb) * amount + base * (scale - amount)) / scale) << shift
        })
        .sum()
}
pub struct Surface<'a> {
    c: &'a RustConnection,
    win: u32,
    buf: u32,
    depth: u8,
    gcs: BTreeMap<u32, u32>,
    main_font: BitmapFont,
    small_font: BitmapFont,
    bold_font: BitmapFont,
    small_gcs: BTreeMap<u32, u32>,
    bold_gcs: BTreeMap<u32, u32>,
    size: (u16, u16),
    dashed: u32,
    stroke: u32,
    stroke_style: std::cell::Cell<(u32, u32)>,
    custom: u32,
    custom_style: std::cell::Cell<(u32, Option<u32>)>,
    masks: [u32; 3],
    connectors: bitmap::Bitmap,
    about_logo: Option<bitmap::Bitmap>,
    caret_ink: std::cell::Cell<bool>,
}
fn i(v: f64) -> i16 {
    v.round() as i16
}
fn word_wrap(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in text.split_whitespace() {
        let last = rows.last_mut().unwrap();
        if last.is_empty() {
            last.push_str(word);
        } else if last.chars().count() + word.chars().count() < width {
            last.push(' ');
            last.push_str(word);
        } else {
            rows.push(word.to_owned());
        }
    }
    rows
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
        let main_font = BitmapFont::open(c, Face::Main)?;
        let small_font = BitmapFont::open(c, Face::Small)?;
        let bold_font = BitmapFont::open(c, Face::Bold)?;
        let buf = c.generate_id()?;
        c.create_pixmap(screen.root_depth, buf, win, w, h)?
            .check()?;
        let mut gcs = BTreeMap::new();
        let mut small_gcs = BTreeMap::new();
        let mut bold_gcs = BTreeMap::new();
        for color in [
            BG, GRID, DARK, PANEL, RIM, WHITE, MUTED, AMBER, TEAL, TEAL_DARK, SELECTED, BLUE,
            VIOLET, GREEN, RED, ORANGE, CYAN, PINK, SAND, ERROR, PICKED, ACTIVE, READY, PENDING,
        ] {
            let pixel = bitmap::true_color(color, masks);
            for (font, map) in [
                (&main_font, &mut gcs),
                (&small_font, &mut small_gcs),
                (&bold_font, &mut bold_gcs),
            ] {
                let gc = c.generate_id()?;
                let style = CreateGCAux::new().foreground(pixel).graphics_exposures(0);
                let style = if let Some(id) = font.id {
                    style.font(id)
                } else {
                    style
                };
                c.create_gc(gc, win, &style)?;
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
        let custom = c.generate_id()?;
        c.create_gc(custom, win, &CreateGCAux::new().graphics_exposures(0))?;
        let stroke = c.generate_id()?;
        c.create_gc(
            stroke,
            win,
            &CreateGCAux::new()
                .cap_style(CapStyle::ROUND)
                .join_style(JoinStyle::ROUND),
        )?;
        Ok(Self {
            c,
            stroke,
            stroke_style: std::cell::Cell::new((u32::MAX, 0)),
            custom,
            custom_style: std::cell::Cell::new((u32::MAX, None)),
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
            caret_ink: std::cell::Cell::new(false),
        })
    }
    fn color_gc(&self, color: u32, registered: Option<u32>, font: Option<u32>) -> Result<u32> {
        if let Some(gc) = registered {
            return Ok(gc);
        }
        let (previous_color, previous_font) = self.custom_style.get();
        let mut style = ChangeGCAux::new();
        if previous_color != color {
            style = style.foreground(bitmap::true_color(color, self.masks));
        }
        let font = font.or(previous_font);
        if font != previous_font {
            style = style.font(font.unwrap());
        }
        if (previous_color, previous_font) != (color, font) {
            self.c.change_gc(self.custom, &style)?;
            self.custom_style.set((color, font));
        }
        Ok(self.custom)
    }

    fn rect(&self, x: i32, y: i32, w: i32, h: i32, color: u32) -> Result<()> {
        let x2 = (x + w).min(self.size.0.into());
        let y2 = (y + h).min(self.size.1.into());
        let x = x.max(0);
        let y = y.max(0);
        if x2 > x && y2 > y {
            self.c.poly_fill_rectangle(
                self.buf,
                self.color_gc(color, self.gcs.get(&color).copied(), None)?,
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
    pub(super) fn rim(&self, b: Viewport, color: u32) -> Result<()> {
        self.rect(b.x, b.y, b.width, 1, color)?;
        self.rect(b.x, b.bottom() - 1, b.width, 1, color)?;
        self.rect(b.x, b.y, 1, b.height, color)?;
        self.rect(b.right() - 1, b.y, 1, b.height, color)
    }

    fn text(&self, x: i32, y: i32, color: u32, s: &str) -> Result<()> {
        self.raster_text(x, y, color, MAIN_CELL, s)
    }
    fn text_fit(&self, x: i32, y: i32, room: i32, color: u32, s: &str) -> Result<()> {
        self.text_fit_at_size(x, y, room, color, s, MAIN_CELL)
    }
    fn text_fit_at_size(
        &self,
        x: i32,
        y: i32,
        room: i32,
        color: u32,
        s: &str,
        advance: u8,
    ) -> Result<()> {
        let count = (room.max(0) / i32::from(advance)) as usize;
        if count == 0 {
            return Ok(());
        }
        if s.chars().count() <= count {
            return self.raster_text(x, y, color, advance, s);
        }
        let label: String = s
            .chars()
            .take(count.saturating_sub(1))
            .chain(['…'])
            .collect();
        self.raster_text(x, y, color, advance, &label)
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
        let (font, gc) = match (style.advance, style.bold) {
            (MAIN_CELL, true) => (&self.bold_font, self.bold_gcs.get(&color).copied()),
            (MAIN_CELL, false) => (&self.main_font, self.gcs.get(&color).copied()),
            (SMALL_CELL, _) => (&self.small_font, self.small_gcs.get(&color).copied()),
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
        let gc = self.color_gc(color, gc, font.id)?;
        if font.id.is_some() {
            let (items, len) = font.items(s);
            if len > 2 {
                self.c
                    .poly_text16(self.buf, gc, x as i16, y as i16, &items[..len])?;
            }
        } else {
            let pixels = font.raster(x, y, style.advance, s);
            for chunk in pixels.chunks(2048) {
                self.c.poly_fill_rectangle(self.buf, gc, chunk)?;
            }
        }
        Ok(())
    }
    fn line(&self, points: &[Point], color: u32) -> Result<()> {
        self.c.poly_line(
            CoordMode::ORIGIN,
            self.buf,
            self.color_gc(color, self.gcs.get(&color).copied(), None)?,
            points,
        )?;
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
            self.c.poly_fill_arc(
                self.buf,
                self.color_gc(color, self.gcs.get(&color).copied(), None)?,
                &[arc],
            )?;
        } else {
            self.c.poly_arc(
                self.buf,
                self.color_gc(color, self.gcs.get(&color).copied(), None)?,
                &[arc],
            )?;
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
        if let Some(matrix) = &a.matrix {
            self.matrix(a, matrix, &cabled)?;
        } else if let Some(bar) = a.divider() {
            for face in [View::Rear, View::Front] {
                self.clip(a.camera_for(face).viewport)?;
                self.draw_canvas(a, face, &cabled)?;
            }
            self.clear_clip()?;
            let active = a.active_camera().viewport;
            self.rim(active, ACTIVE)?;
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
            self.clip(a.active_camera().viewport)?;
            self.draw_canvas(a, a.view, &cabled)?;
            self.clear_clip()?;
        }
        self.chrome(a)?;
        if a.drag.is_none()
            && a.menu.is_none()
            && a.context_menu.is_none()
            && a.cable_context.is_none()
        {
            if let Some(Hit::Mode(unit, pair)) = a.hover {
                self.contact_tooltip(a, unit, pair)?;
            }
            if let Some(Hit::Pin(end)) = &a.hover {
                if let Some(address) = a.doc.patch_address(end) {
                    let face = if end.is_front() {
                        View::Front
                    } else {
                        View::Rear
                    };
                    let camera = a.camera_for(face);
                    let at = camera.screen(a.layout_for(face).anchor(end));
                    let area = camera.viewport;
                    let width = address.chars().count() as i32 * i32::from(MAIN_CELL) + 10;
                    let x = (at.x.round() as i32 + 11)
                        .clamp(area.x, (area.right() - width).max(area.x));
                    let y = (at.y.round() as i32 - 24).max(area.y + 3);
                    self.rect(x, y, width, 16, DARK)?;
                    self.rim(
                        Viewport {
                            x,
                            y,
                            width,
                            height: 16,
                        },
                        RIM,
                    )?;
                    self.text(x + 5, y + 12, WHITE, &address)?;
                }
            }
        }

        if a.updates.open {
            self.updates(a)?;
            return self.present();
        }
        if let Some(picker) = &a.relation_picker {
            let b = picker.area;
            self.rect(b.x, b.y, b.width, b.height, DARK)?;
            self.rim(b, RIM)?;
            self.text_fit(
                b.x + 7,
                b.y + 16,
                b.width - 14,
                TEAL,
                "CHOISIR UNE RELATION",
            )?;
            for (i, &pair) in picker
                .pairs
                .iter()
                .enumerate()
                .skip(picker.first())
                .take(picker.rows())
            {
                let y = b.y + 24 + ((i - picker.first()) * crate::app::RelationPicker::ROW) as i32;
                if i == picker.selected {
                    self.rect(b.x + 2, y, b.width - 4, 18, SELECTED)?;
                }
                let label = format!(
                    "{} · {}  ×{}",
                    a.doc.alias(pair.0),
                    a.doc.alias(pair.1),
                    a.rear_links[&pair].len()
                );
                self.text_fit(b.x + 7, y + 13, b.width - 14, WHITE, &label)?;
            }
        }
        if let Some(dialog) = &a.files.dialog {
            self.file_dialog(a, dialog)?;
        }
        if let Some(editor) = &a.shortcuts {
            self.shortcut_editor(a, editor)?;
        }
        if a.paths.open {
            self.path_panel(a)?;
        }
        if a.label_editor.is_some() {
            self.label_panel(a)?;
        }
        if a.multipair_panel.is_some() {
            self.multipair_panel(a)?;
        }
        if a.inventory.is_some() {
            self.inventory_panel(a)?;
        }
        if a.presets.is_some() {
            self.preset_panel(a)?;
        }
        if let Some(ed) = &a.cable_props {
            self.cable_properties(a, ed)?;
        }
        if let Some(dialog) = &a.connect_to {
            self.connect_dialog(a, dialog)?;
        }
        if let Some(dialog) = &a.bay_dialog {
            self.bay_dialog(a, dialog)?;
        }
        if let Some(dialog) = &a.preferences_dialog {
            self.preferences(a, dialog)?;
        }
        if let Some(index) = a.source_picker {
            use crate::app::{MENU_PADDING, MENU_ROW, SIGNAL_CHOICES};
            let b = a.source_picker_bounds();
            self.rect(b.x, b.y, b.width, b.height, DARK)?;
            self.rim(b, RIM)?;
            for row in 0..SIGNAL_CHOICES {
                let y = b.y + MENU_PADDING + row as i32 * MENU_ROW;
                let (name, channels, source) = App::signal_choice_label(row);
                if row == index {
                    self.rect(b.x + 3, y, b.width - 6, MENU_ROW, SELECTED)?;
                }
                let direction = if source {
                    crate::locale::text("ui.output", "sortie")
                } else {
                    crate::locale::text("ui.input", "entrée")
                };
                self.text_fit(
                    b.x + 8,
                    y + MENU_ROW - 5,
                    b.width - 16,
                    if row == index { PICKED } else { WHITE },
                    &format!("{name}  /  {channels} {direction}"),
                )?;
            }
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
            .chain([self.dashed, self.custom, self.stroke])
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
            .chain([self.dashed, self.custom, self.stroke])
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
        if a.dock.grid {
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
        }
        if face == View::Rear {
            self.folded_links(a)?;
        }
        for (&id, frame) in &a.frames {
            if let Some(bounds) = a.frame_bounds(id, face) {
                let color = a.preferences.devices[frame.color];
                if frame.folded {
                    self.rect(bounds.x, bounds.y, bounds.width, bounds.height, DARK)?;
                }
                self.rim(bounds, color)?;
                let height = a.frame_header_height(id, face);
                self.rect(bounds.x, bounds.y, bounds.width, height, DARK)?;
                if height >= 8 {
                    let cell = if height >= 13 { MAIN_CELL } else { SMALL_CELL };
                    let ink = if a.frame_target == Some(id) {
                        WHITE
                    } else {
                        color
                    };
                    let title = format!(
                        "{} {}  {}{}",
                        if frame.folded { "+" } else { "-" },
                        frame.name,
                        frame.members.len(),
                        if frame.locked { "  [fixe]" } else { "" }
                    );
                    if let Some(baseline) = self.text_baseline(bounds.y, bounds.y + height, cell) {
                        self.text_fit_at_size(
                            bounds.x + 5,
                            baseline,
                            bounds.width - 10,
                            ink,
                            &title,
                            cell,
                        )?;
                    }
                }
            }
        }
        let trace = a.trace().filter(|id| {
            let cable = &a.doc.cables[id];
            cable.is_cross_face() || cable.is_front() == (face == View::Front)
        });
        let selected = a.selected_ids();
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
        let unit_is_active = |unit| {
            active_unit == Some(unit)
                || (input || a.rack_for(unit).is_some()) && a.unit_selected(unit)
        };
        let group_selected = input && matches!(a.sel, Selection::Units(_) | Selection::Frame(_));
        let mut marker_budget = 32usize;
        let mut pulse_budget = 12usize;
        if face == View::Rear {
            let geometry = a.rear_geometry();
            let cable_width = if z < 0.7 { 1 } else { 2 };
            let color = |id| {
                if a.flash.as_ref().is_some_and(|f| f.ids.contains(&id)) {
                    READY
                } else {
                    cable_color(a, &a.doc.cables[&id])
                }
            };
            for emphasis in [false, true] {
                for path in &geometry.paths {
                    if (selected.contains(&path.id) || trace == Some(path.id)) != emphasis {
                        continue;
                    }
                    let points = path.points.map(point);
                    if emphasis {
                        self.stroke_line(&points, PICKED, cable_width + 4)?;
                    }
                    self.draw_cord(&points, color(path.id), cable_width)?;
                }
            }
            for path in &geometry.paths {
                if let Some((flow, signal)) = a
                    .signal
                    .as_ref()
                    .filter(|_| marker_budget > 0)
                    .and_then(|sim| {
                        use wirebay::simulation::Contact;
                        let cable = &a.doc.cables[&path.id];
                        let contact = match (cable.insert_y.is_some(), path.ret) {
                            (true, false) => Contact::Send,
                            (true, true) => Contact::Return,
                            _ => Contact::Jack,
                        };
                        Some((
                            sim.rear_branch_from_a(path.id, path.ret)?,
                            sim.contact(&cable.a, contact)?,
                        ))
                    })
                {
                    marker_budget -= 1;
                    self.signal_marks(
                        &path.points,
                        flow,
                        signal.confirmed.iter().copied(),
                        a.signal_frame,
                        viewport,
                    )?;
                }
                let drawing = a
                    .route_draft(path.key())
                    .or_else(|| a.routes.get(&path.key()));
                let picked = selected.contains(&path.id);
                if picked || drawing.is_some_and(|d| d.label.is_some()) {
                    let (_, run) = crate::app::on_path(&path.points, 0., false);
                    let (at, _) =
                        crate::app::on_path(&path.points, run * a.label_fraction(path), false);
                    let label = format!("C{:03}", path.id);
                    let width = small_width(&label) + 6;
                    let x = at.x as i32 - width / 2;
                    self.rect(x, at.y as i32 - 6, width, 13, DARK)?;
                    self.small_text(x + 3, at.y as i32 + 3, color(path.id), &label)?;
                }
            }
            if input {
                if let Some((draft, common)) =
                    a.y_draft.as_ref().and_then(|d| Some((d, d.ends.first()?)))
                {
                    let hover = match &a.hover {
                        Some(Hit::Pin(end)) if a.validate_draft_end(end).is_ok() => Some(end),
                        _ => None,
                    };
                    let (at, out) = layout.terminal(common);
                    for end in draft.ends.iter().skip(1).chain(hover) {
                        let (to, into) = layout.terminal(end);
                        let points =
                            crate::app::cord_curve(camera.screen(at), out, camera.screen(to), into)
                                .map(point);
                        self.stroke_line(&points, PENDING, 2)?;
                    }
                }
            }
            self.multipair_fanout(a)?;
        }
        if face == View::Rear && a.show_rear_links {
            for (pair, center) in a.rear_badges() {
                let ids = &a.rear_links[&pair];
                let (start, end, _) = a.rear_line(pair);
                let opened = a.open_relations.contains(&pair);
                let active = unit_is_active(pair.0)
                    || unit_is_active(pair.1)
                    || ids.iter().any(|id| selected.contains(id));
                let signal = a.signal.as_ref().and_then(|_| {
                    ids.iter()
                        .filter_map(|id| a.rear_cable_signal(pair, &a.doc.cables[id]))
                        .max_by_key(|s| (s.conflict, s.confirmed.len(), s.possible.len()))
                });
                let (_, _, anchor) = a.rear_line(pair);
                let owner = ids.iter().find_map(|id| a.cable_owner(&a.doc.cables[id]));
                let material =
                    owner.map_or_else(|| bay_color(a, pair.0), |unit| device_color(a, unit));
                let focused = active_unit.is_some() || group_selected || !selected.is_empty();
                let color = if a
                    .flash
                    .as_ref()
                    .is_some_and(|flash| !ids.is_disjoint(&flash.ids))
                {
                    READY
                } else if let Some(signal) = signal {
                    signal_color(signal)
                } else if focused && !active && !opened {
                    GRID
                } else {
                    material
                };
                if !opened {
                    self.line(
                        &[point(start), point(end)],
                        if signal.is_some() { material } else { color },
                    )?;
                    if a.animate_signal && marker_budget > 0 {
                        if let Some((forward, sources)) = a.aggregate_flow(pair) {
                            marker_budget -= 1;
                            self.signal_marks(
                                &[start, end],
                                forward,
                                sources.into_iter(),
                                a.signal_frame,
                                viewport,
                            )?;
                        }
                    }
                }
                if center != anchor && !opened {
                    self.line(&[point(anchor), point(center)], color)?;
                }
                let width = a.rear_badge_width(pair);
                let x = center.x.round() as i32 - width / 2;
                let y = center.y.round() as i32;
                self.rect(x, y - 6, width, 13, DARK)?;
                if opened || a.hover == Some(Hit::Relation(pair)) {
                    self.rim(
                        Viewport {
                            x,
                            y: y - 6,
                            width,
                            height: 13,
                        },
                        if a.hover == Some(Hit::Relation(pair)) {
                            WHITE
                        } else {
                            ACTIVE
                        },
                    )?;
                }
                if opened {
                    self.rect(x + 4, y, 5, 1, color)?;
                } else {
                    self.small_text(x + 3, y + 3, color, &format!("x{}", ids.len()))?;
                }
            }
        }
        let mut units: Vec<_> = layout.blocks.keys().copied().collect();
        units.sort_by_key(|&unit| unit_is_active(unit));
        let mut front_icons = Vec::new();
        for u in units {
            if a.hidden_in(u, face) {
                continue;
            }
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
            let accent = if bay {
                a.module_colors
                    .get(&u)
                    .map_or_else(|| bay_color(a, u), |&n| a.preferences.devices[n])
            } else {
                device_color(a, u)
            };
            if bay {
                self.patchbay(a, face, u, accent, cabled)?;
            } else {
                self.hardware_block(a, face, u, accent)?;
            }
            if active {
                let ink = a.placement_flash.filter(|(unit, _)| *unit == u).map_or(
                    PICKED,
                    |(_, until)| {
                        let light = (until
                            .saturating_duration_since(std::time::Instant::now())
                            .as_millis()
                            .min(200)
                            * 90
                            / 200) as u32;
                        let channel = |shift: u32| (((PICKED >> shift) & 255u32) + light).min(255);
                        channel(16) << 16 | channel(8) << 8 | channel(0)
                    },
                );
                self.rim(
                    Viewport {
                        x: s.x.round() as i32 - 1,
                        y: s.y.round() as i32 - 1,
                        width: (end.x - s.x).round() as i32 + 3,
                        height: bh + 3,
                    },
                    ink,
                )?;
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
                let port_selected =
                    matches!(&a.sel,Selection::Ports(ends) if ends.contains(&pin.end));
                let range_target = a.range_targets.contains(&pin.end);
                let pending = a
                    .y_draft
                    .as_ref()
                    .is_some_and(|draft| draft.ends.contains(&pin.end))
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
                    Some(true) => READY,
                    None if range_target => READY,
                    None if port_selected => PICKED,
                    None if pending => PENDING,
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
                        connected
                            || port_selected
                            || pending
                            || range_target
                            || candidate == Some(true),
                    )?;
                }
                if (hovered && !typed_port) || pending || range_target || candidate.is_some() {
                    self.dot(center, marker_ring, color, false)?;
                }
                if port_selected {
                    let d = if spacing >= 14. {
                        marker_ring as i32 + 1
                    } else {
                        (spacing as i32 / 2).clamp(2, 6)
                    };
                    self.rim(
                        Viewport {
                            x: px - d,
                            y: py - d,
                            width: 2 * d + 1,
                            height: 2 * d + 1,
                        },
                        PICKED,
                    )?;
                }
                if a.flash
                    .as_ref()
                    .is_some_and(|flash| flash.ends.contains(&pin.end))
                {
                    self.dot(center, marker_ring + 2, READY, false)?;
                }
                if candidate == Some(false) {
                    self.line(&[point(s + p(-4., -4.)), point(s + p(4., 4.))], ERROR)?;
                }
                if let Some(signal) = signal {
                    let r = marker_ring + 1;
                    self.dot(center, r, signal_color(signal), false)?;
                    if !signal.conflict
                        && pulse_budget > 0
                        && viewport.contains(s)
                        && !signal.confirmed.is_empty()
                    {
                        let emitting = a.signal_sources.iter().enumerate().find(|(_, source)| {
                            source.end == pin.end
                                && a.signal
                                    .as_ref()
                                    .is_some_and(|sim| sim.is_active_source(source))
                        });
                        if let Some((index, _)) = emitting {
                            let phase = if a.animate_signal {
                                (a.signal_frame % 7) as u16
                            } else {
                                0
                            };
                            let bright = source_color(index);
                            self.dot(
                                center,
                                r + 2 + phase,
                                shade(bright, u32::from(7 - phase), 7),
                                false,
                            )?;
                            pulse_budget -= 1;
                        } else if (hovered || active) && socket.role == crate::document::Role::Input
                        {
                            self.rect(px + i32::from(r) + 1, py - 2, 3, 4, signal_color(signal))?;
                        }
                    }
                    if signal.conflict {
                        let r = f64::from(r);
                        self.line(&[point(s + p(-r, -r)), point(s + p(r, r))], ERROR)?;
                        self.line(&[point(s + p(r, -r)), point(s + p(-r, r))], ERROR)?;
                    }
                }
                if !bay && (b.horizontal && bh >= 41 || !b.horizontal && spacing >= 12.) {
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
        if face == View::Front {
            let paths: Vec<_> = a.front_paths().collect();
            for foreground in [false, true] {
                for path in &paths {
                    let emphasized = selected.contains(&path.id) || trace == Some(path.id);
                    if foreground != emphasized {
                        continue;
                    }
                    let color = if a.dock.front_focus
                        && !emphasized
                        && !(selected.is_empty() && trace.is_none())
                    {
                        RIM
                    } else {
                        cable_color(a, &a.doc.cables[&path.id])
                    };
                    let points = path.points.map(point);
                    let width = if camera.zoom >= 0.65 { 3 } else { 1 };
                    if emphasized {
                        self.stroke_line(&points, PICKED, width + 4)?;
                    }
                    self.draw_cord(&points, color, width)?;
                    if let Some((from_a, signal)) = a
                        .signal
                        .as_ref()
                        .filter(|_| marker_budget > 0)
                        .and_then(|sim| {
                            Some((
                                sim.front_flows_from_a(path.id)?,
                                a.signal_at(&a.doc.cables[&path.id].a)?,
                            ))
                        })
                    {
                        marker_budget -= 1;
                        self.signal_marks(
                            &path.points,
                            from_a,
                            signal.confirmed.iter().copied(),
                            a.signal_frame,
                            viewport,
                        )?;
                    }
                }
            }
        }
        for path in a.cross_paths(face) {
            let cable = &a.doc.cables[&path.id];
            let selected = selected.contains(&path.id) || trace == Some(path.id);
            let points = path.points.map(point);
            let width = if camera.zoom >= 0.65 { 3 } else { 1 };
            if selected {
                self.stroke_line(&points, PICKED, width + 4)?;
            }
            self.draw_cord(&points, cable_color(a, cable), width)?;
            if marker_budget > 0 {
                if let Some((flow, signal)) = a.signal.as_ref().and_then(|sim| {
                    Some((sim.front_flows_from_a(path.id)?, a.signal_at(&cable.a)?))
                }) {
                    marker_budget -= 1;
                    self.signal_marks(
                        &path.points,
                        flow == path.starts_at_a,
                        signal.confirmed.iter().copied(),
                        a.signal_frame,
                        viewport,
                    )?;
                }
            }
            let end = path.points[1];
            let label = format!(
                "C{:03} {}",
                path.id,
                if face == View::Rear { "AV" } else { "AR" }
            );
            let width = small_width(&label);
            let x = (end.x.round() as i32 - width / 2)
                .clamp(viewport.x, (viewport.right() - width - 4).max(viewport.x));
            let y = (end.y.round() as i32 - 6)
                .clamp(viewport.y, (viewport.bottom() - 11).max(viewport.y));
            self.rect(x, y, width + 4, 11, DARK)?;
            self.small_text(x + 2, y + 8, if selected { PICKED } else { MUTED }, &label)?;
        }
        if face == View::Rear && input && a.dock.ids {
            self.virtual_tags(a, &selected, trace)?;
        }
        if let Some(id) = trace {
            let label = format!("C{id:03}");
            let cable = &a.doc.cables[&id];
            for end in cable.ends() {
                self.endpoint_ring(a, end, 8)?;
                if !cable.is_cross_face() {
                    self.endpoint_tag(a, end, &label, AMBER)?;
                }
            }
        }
        if input {
            if let Some(targets) = a
                .connect_to
                .as_ref()
                .and_then(|dialog| dialog.destinations(a).ok())
            {
                for target in targets.iter().take(32) {
                    if a.doc.socket(target).is_some() {
                        self.endpoint_ring(a, target, 7)?;
                    }
                }
            }
        }
        match &a.drag {
            Some(Drag::Box { rect, .. }) if input => {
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
                error,
                moved: true,
                ..
            }) => {
                let fixed = a.doc.attached(from).map_or(from, |id| {
                    let cable = &a.doc.cables[&id];
                    if cable.a == *from {
                        &cable.b
                    } else {
                        &cable.a
                    }
                });
                let fixed_here = fixed.is_front() == (face == View::Front);
                let cursor_here = viewport.contains(*cursor);
                if fixed_here || cursor_here {
                    let (end, incoming) = target.as_ref().filter(|_| cursor_here).map_or(
                        (*cursor, p(0., 0.)),
                        |to| {
                            let (pos, dir) = layout.terminal(to);
                            (camera.screen(pos), dir)
                        },
                    );
                    let (start, direction) = if fixed_here {
                        let (pos, dir) = layout.terminal(fixed);
                        (camera.screen(pos), dir)
                    } else {
                        (end + p(-32., 24.), p(0., 0.))
                    };
                    let (end, incoming) = if cursor_here {
                        (end, incoming)
                    } else {
                        (start + direction * 34., p(0., 0.))
                    };
                    let points = crate::app::cord_curve(start, direction, end, incoming).map(point);
                    let color = if error.is_some() {
                        ERROR
                    } else if target.is_some() {
                        READY
                    } else {
                        PENDING
                    };
                    self.stroke_line(&points, 0x000000, 4)?;
                    self.stroke_line(&points, color, 2)?;
                }
            }
            _ => (),
        }
        for (center, frame) in front_icons {
            self.draw_connector(center, frame, viewport)?;
        }
        self.path_marker(a, face)
    }

    fn draw_cord(&self, points: &[Point], color: u32, width: u32) -> Result<()> {
        self.stroke_line(points, 0x000000, width + 2)?;
        self.stroke_line(points, color, width)?;
        let plug = |tip: Point, next: Point| {
            let dx = f64::from(next.x) - f64::from(tip.x);
            let dy = f64::from(next.y) - f64::from(tip.y);
            let scale = (6. / dx.hypot(dy)).min(1.);
            [
                tip,
                Point {
                    x: tip.x + i(dx * scale),
                    y: tip.y + i(dy * scale),
                },
            ]
        };
        let first = points[0];
        let last = points[points.len() - 1];
        self.stroke_line(&plug(first, points[1]), RIM, width + 1)?;
        self.stroke_line(&plug(last, points[points.len() - 2]), RIM, width + 1)
    }

    fn stroke_line(&self, points: &[Point], color: u32, width: u32) -> Result<()> {
        if self.stroke_style.get() != (color, width) {
            self.c.change_gc(
                self.stroke,
                &ChangeGCAux::new()
                    .foreground(bitmap::true_color(color, self.masks))
                    .line_width(width),
            )?;
            self.stroke_style.set((color, width));
        }
        self.c
            .poly_line(CoordMode::ORIGIN, self.buf, self.stroke, points)?;
        Ok(())
    }

    fn signal_marks(
        &self,
        path: &[P],
        from_a: bool,
        sources: impl ExactSizeIterator<Item = usize>,
        frame: u64,
        viewport: Viewport,
    ) -> Result<()> {
        let (_, length) = crate::app::on_path(path, 0., false);
        if length < 12. {
            return Ok(());
        }
        let count = sources.len().min(3).min((length / 12.) as usize);
        for (i, source) in sources.take(count).enumerate() {
            let run = length - 8.;
            let at = 4. + ((frame as f64 * 8.) + i as f64 * run / count as f64).rem_euclid(run);
            let (pos, _) = crate::app::on_path(path, at, !from_a);
            if viewport.contains(pos) {
                self.rect(
                    pos.x.round() as i32 - 3,
                    pos.y.round() as i32 - 3,
                    6,
                    6,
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
    fn updates(&self, a: &App) -> Result<()> {
        use crate::locale::text as tr;
        let area = crate::app::Updates::bounds(a.width, a.height);
        self.rect(area.x, area.y, area.width, area.height, DARK)?;
        self.rim(area, RIM)?;
        self.rect(area.x + 1, area.y + 1, area.width - 2, 22, PANEL)?;
        self.text(
            area.x + 9,
            area.y + 16,
            TEAL,
            &tr("ui.updates", "MISES À JOUR"),
        )?;
        self.text(
            area.right() - 63,
            area.y + 16,
            WHITE,
            &tr("ui.close", "Fermer"),
        )?;
        if let Some(description) = a.updates.description() {
            let width = ((area.width - 22) / 6).max(1) as usize;
            let mut rows = description.lines().flat_map(|line| word_wrap(line, width));
            for (i, line) in rows.by_ref().take(11).enumerate() {
                self.text_fit(
                    area.x + 9,
                    area.y + 42 + i as i32 * 14,
                    area.width - 18,
                    WHITE,
                    &line,
                )?;
            }
        }
        self.text_fit(
            area.x + 9,
            area.bottom() - 42,
            area.width - 18,
            TEAL,
            &a.updates.message,
        )?;
        let caption = if a.updates.can_install() {
            tr("ui.update_install", "Installer la mise à jour")
        } else {
            tr("ui.update_check", "Vérifier")
        };
        let at = area.right() - 204;
        self.rect(
            at,
            area.bottom() - 31,
            194,
            23,
            if a.updates.pending() {
                PANEL
            } else {
                TEAL_DARK
            },
        )?;
        self.text_fit(
            at + 6,
            area.bottom() - 15,
            182,
            if a.updates.pending() { MUTED } else { WHITE },
            &caption,
        )
    }

    fn text_input(
        &self,
        x: i32,
        baseline: i32,
        width: i32,
        rows: usize,
        input: &crate::text_input::TextInput,
    ) -> Result<()> {
        use crate::text_input::{CELL, LINE};
        let columns = (width / CELL).max(1) as usize;
        let selection = input.selection();
        for (index, range) in input.visible_rows(columns, rows).into_iter().enumerate() {
            let at = baseline + index as i32 * LINE;
            let start = selection.start.max(range.start);
            let end = selection.end.min(range.end);
            if start < end {
                let offset = input.value[range.start..start].chars().count() as i32 * CELL;
                let width = input.value[start..end].chars().count() as i32 * CELL;
                self.rect(x + offset, at - 9, width, 11, SELECTED)?;
            }
            self.text_fit(x, at, width, WHITE, &input.value[range])?;
        }
        Ok(())
    }

    fn shared_caret(&self, a: &App) -> Option<(i32, i32)> {
        use crate::text_input::{CELL, LINE};
        let (input, x, baseline, width, height) = if let Some(dialog) = &a.files.dialog {
            if !dialog.captures_text() || dialog.browser.is_some() {
                return None;
            }
            let area = crate::app::FileDialog::input_area(
                dialog.bounds(a.width, a.height),
                dialog.editing_name,
            );
            (
                if dialog.editing_name {
                    &dialog.filename
                } else {
                    &dialog.input
                },
                area.x + 6,
                area.y + 16,
                area.width - 12,
                1,
            )
        } else if let Some(dialog) = &a.connect_to {
            let b = crate::app::ConnectTo::bounds(a.width, a.height);
            (&dialog.input, b.x + 13, b.y + 47, b.width - 26, 1)
        } else if let Some(catalog) = a.catalog.as_ref().filter(|catalog| catalog.searching) {
            (
                &catalog.query,
                22,
                71,
                crate::catalog::catalog_split(a.width) - 170,
                1,
            )
        } else if let Some(state) = a.matrix.as_ref().filter(|matrix| matrix.filtering) {
            let at = state.search_area(&a.matrix_grid(), &a.doc);
            (&state.filter, at.x + 6, at.y + 16, at.width - 12, 1)
        } else if let Some(editor) = a.shortcuts.as_ref().filter(|editor| editor.searching()) {
            let at = crate::app::ShortcutLayout::new(a.width, a.height).search;
            (&editor.filter, at.x + 6, at.y + 16, at.width - 12, 1)
        } else if let Some((dialog, input)) = a
            .bay_dialog
            .as_ref()
            .and_then(|dialog| Some((dialog, dialog.text.as_ref()?)))
        {
            let at = dialog.text_area(&crate::app::BayPanel::new(a.width, a.height))?;
            (input, at.x, at.y + 9, at.width, 1)
        } else if let Some(name) = &a.paths.rename {
            let at = a.path_name_area();
            (name, at.x, at.y + 9, at.width, 1)
        } else if let Some(name) = a.presets.as_ref().and_then(|state| state.name.as_ref()) {
            let at = a.preset_name_area();
            (name, at.x, at.y + 9, at.width, 1)
        } else if a.parc_search {
            let at = a.parc_search_area();
            (&a.parc_filter, at.x, at.y + 9, at.width, 1)
        } else if let Some((_, input)) = &a.frame_name {
            let at = a.frame_field_area()?;
            (input, at.x, at.y + 9, at.width, 1)
        } else if let Some(ed) = a
            .multipair_panel
            .as_ref()
            .and_then(|state| state.editor.as_ref())
            .filter(|ed| ed.field.is_some())
        {
            let field = ed.field.unwrap();
            let panel = crate::app::TablePanel::new(a.width, a.height, crate::app::MULTIPAIR_WIDTH);
            let area = crate::app::MultPanel::text_area(&panel, field);
            (&ed.fields[field], area.x, area.y + 9, area.width, 1)
        } else if let Some(ed) = a.editor.as_ref().filter(|ed| ed.field.is_some()) {
            let at = ed.field_area(a.width, a.height);
            (&ed.input, at.x, at.y + 9, at.width, 1)
        } else if let Some(ed) = &a.label_editor {
            let area = crate::app::LabelPanel::new(a.width, a.height).fields[ed.field];
            (
                &ed.values[ed.field],
                area.x + 6,
                area.y + 15,
                area.width - 12,
                1,
            )
        } else if let Some((state, form)) = a
            .inventory
            .as_ref()
            .and_then(|state| Some((state, state.stock.as_ref()?)))
        {
            let area = form.editor_area(&crate::app::inventory_table(a.width, a.height), state);
            (
                match form.field {
                    0 => &form.length,
                    1 => &form.quantity,
                    _ => &form.lanes,
                },
                area.x,
                area.y + 9,
                area.width,
                1,
            )
        } else if let Some(ed) = &a.cable_props {
            use crate::cable_props::{CableProps, Property};
            let area = CableProps::area(CableProps::bounds(a.width, a.height), ed.field);
            (
                if ed.field == Property::Length {
                    &ed.length
                } else {
                    &ed.group
                },
                area.x + 6,
                area.y + 15,
                area.width - 12,
                1,
            )
        } else if let Some(d) = &a.preferences_dialog {
            let bounds = crate::app::PreferencesDialog::bounds(a.width, a.height);
            if d.field == 4 {
                (&d.hex, bounds.x + 124, bounds.y + 198, 60, 1)
            } else {
                let area = crate::app::PreferencesDialog::lengths(bounds)[d.field];
                (
                    &d.lengths[d.field],
                    area.x + 4,
                    area.y + 15,
                    area.width - 8,
                    1,
                )
            }
        } else {
            let (field, input) = a.studio_edit.as_ref()?;
            let area = a.studio_field(*field);
            (
                input,
                area.x + 4,
                area.y + 20,
                area.width - 8,
                ((area.height - 11) / LINE).max(1) as usize,
            )
        };
        if width < CELL {
            return None;
        }
        let columns = (width / CELL).max(1) as usize;
        let rows = input.visible_rows(columns, height);
        let cursor = input.cursor();
        let row = rows
            .iter()
            .rposition(|r| (r.start..=r.end).contains(&cursor))?;
        let col = input.value[rows[row].start..cursor].chars().count() as i32;
        Some((
            x + (col * CELL).min((width - CELL).max(0)),
            baseline + row as i32 * LINE - 9,
        ))
    }

    pub fn toggle_address_caret(&self, a: &App) -> Result<()> {
        self.address_caret(a, !self.caret_ink.get())
    }

    pub fn address_caret(&self, a: &App, on: bool) -> Result<()> {
        let Some((x, y)) = self.shared_caret(a) else {
            return Ok(());
        };
        let (width, height) = (5, 11);
        self.caret_ink.set(on);
        if on {
            self.c.poly_fill_rectangle(
                self.win,
                self.gcs[&ACTIVE],
                &[Rectangle {
                    x: x as i16,
                    y: y as i16,
                    width,
                    height,
                }],
            )?;
        } else {
            self.c.copy_area(
                self.buf,
                self.win,
                self.gcs[&DARK],
                x as i16,
                y as i16,
                x as i16,
                y as i16,
                width,
                height,
            )?;
        }
        self.c.flush()?;
        Ok(())
    }

    fn connect_dialog(&self, a: &App, dialog: &crate::app::ConnectTo) -> Result<()> {
        use crate::app::ConnectTo;
        let b = ConnectTo::bounds(a.width, a.height);
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        let source = &dialog.sources[0];
        let title = if dialog.sources.len() == 1 {
            format!(
                "CONNECTER  {}",
                a.doc
                    .patch_address(source)
                    .unwrap_or_else(|| a.doc.cable_address(source))
            )
        } else {
            format!("CONNECTER  {} PRISES", dialog.sources.len())
        };
        self.text_fit(b.x + 8, b.y + 16, b.width - 88, TEAL, &title)?;
        self.text(b.right() - 60, b.y + 16, MUTED, "Annuler")?;
        self.rect(b.x + 8, b.y + 31, b.width - 16, 23, PANEL)?;
        let room = b.width - 26;
        self.text_input(b.x + 13, b.y + 47, room, 1, &dialog.input)?;
        self.text_fit(
            b.x + 8,
            b.y + 70,
            b.width - 16,
            MUTED,
            "Exemple  PB03_T01-06,PB02_B23-24",
        )?;
        let (color, message, enabled) = if dialog.input.value.is_empty() {
            (MUTED, "Saisir une destination".into(), false)
        } else {
            match dialog.destinations(a) {
                Ok(ends) => {
                    let count = format!(
                        "{} départ(s) / {} arrivée(s)",
                        dialog.sources.len(),
                        ends.len()
                    );
                    match dialog.validate(a, &ends) {
                        Ok(()) => {
                            let address = |end: &crate::document::End| {
                                a.doc
                                    .patch_address(end)
                                    .unwrap_or_else(|| a.doc.cable_address(end))
                            };
                            let mut span = ends
                                .iter()
                                .take(4)
                                .map(address)
                                .collect::<Vec<_>>()
                                .join(", ");
                            if ends.len() > 4 {
                                span.push_str(&format!(" … {}", address(ends.last().unwrap())));
                            }
                            (TEAL, format!("{count} / {span}"), true)
                        }
                        Err(error) => (AMBER, format!("{count} / {error}"), false),
                    }
                }
                Err(error) => (AMBER, error.to_owned(), false),
            }
        };
        self.text_fit(b.x + 8, b.y + 96, b.width - 16, color, &message)?;
        let button = ConnectTo::button(b);
        self.rect(button.x, button.y, button.width, button.height, PANEL)?;
        self.text(
            button.x + 6,
            button.y + 15,
            if enabled { WHITE } else { RIM },
            "Valider / Entree",
        )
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
        if a.hidden_in(end.unit, face) {
            return Ok(());
        }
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
        if a.hidden_in(end.unit, face) {
            return Ok(());
        }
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
                if a.folded_owner(end.unit).is_some() {
                    continue;
                }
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
        for (x, menu) in [
            (104, crate::app::Menu::File),
            (160, crate::app::Menu::Edit),
            (216, crate::app::Menu::Module),
            (270, crate::app::Menu::Cable),
            (330, crate::app::Menu::View),
            (372, crate::app::Menu::Simulation),
            (456, crate::app::Menu::Inventory),
        ] {
            if a.menu == Some(menu) {
                self.styled_text(
                    x,
                    20,
                    TEAL,
                    TextStyle {
                        advance: MAIN_CELL,
                        bold: true,
                    },
                    &menu.label(),
                )?;
            } else {
                self.text(x, 20, MUTED, &menu.label())?;
            }
        }
        self.rect(0, MENU_BAR, w, HEADER - MENU_BAR - 2, PANEL)?;
        for (x, width, label, active) in [
            (
                8,
                76,
                crate::locale::text("ui.module_add", "+ MODULE"),
                false,
            ),
            (90, 64, "+ PB".into(), false),
            (
                160,
                72,
                "REAR".into(),
                a.view == View::Rear && a.matrix.is_none(),
            ),
            (238, 72, "FRONT".into(), a.view == View::Front),
            (
                316,
                72,
                "SPLIT".into(),
                a.split.is_some() && a.matrix.is_none(),
            ),
            (
                394,
                86,
                crate::locale::text("ui.matrix", "MATRICE"),
                a.matrix.is_some(),
            ),
        ] {
            self.rect(x, 31, width, 20, if active { TEAL_DARK } else { DARK })?;
            self.text(x + 10, 46, if active { TEAL } else { WHITE }, &label)?;
        }
        self.text(
            w - 92,
            46,
            MUTED,
            &format!("{:3.0}%", a.active_camera().zoom * 100.),
        )?;
        self.text(w - 44, 46, WHITE, "GLOBAL")?;
        self.rect(0, HEADER, a.left_width(), h - HEADER, PANEL)?;
        if a.dock.left {
            self.text(SIDEBAR - 16, HEADER + 22, MUTED, "<")?;
            self.rect(SIDEBAR - 2, HEADER, 2, h - HEADER, DARK)?;
            let panel_title = if a.view == View::Rear {
                format!("PARC   {}", a.doc.count())
            } else {
                "PATCHBAYS".into()
            };
            if a.parc_search || !a.parc_filter.value.is_empty() {
                let area = a.parc_search_area();
                self.text_input(area.x, area.y + 9, area.width, 1, &a.parc_filter)?;
            } else {
                self.text_fit(
                    12,
                    HEADER + 22,
                    SIDEBAR - 36,
                    TEAL,
                    &format!("{panel_title}  /"),
                )?;
            }
            for (i, row) in a
                .parc_rows()
                .into_iter()
                .skip(a.sidebar_offset)
                .take(a.sidebar_rows())
                .enumerate()
            {
                let y = LIST_START + i as i32 * a.step();
                let u = match row {
                    crate::app::ParcRow::Unit(u) => u,
                    crate::app::ParcRow::Frame(id) => {
                        let f = &a.frames[&id];
                        self.text_fit(
                            8,
                            y + a.step() / 2 + 4,
                            SIDEBAR - 16,
                            a.preferences.devices[f.color],
                            &format!("[{}] {}", f.members.len(), f.name),
                        )?;
                        continue;
                    }
                    crate::app::ParcRow::Unassigned => {
                        self.text(8, y + a.step() / 2 + 4, MUTED, "HORS CONTENEUR")?;
                        continue;
                    }
                };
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
                    a.module_colors
                        .get(&u)
                        .map_or_else(|| bay_color(a, u), |&n| a.preferences.devices[n])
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
        } else {
            self.text(5, HEADER + 22, TEAL, ">")?;
        }
        self.dock(a)?;
        self.rect(0, h - FOOT, w, FOOT, DARK)?;
        self.rect(0, h - FOOT, w, 1, RIM)?;
        let front = a.view == View::Front;
        let count = a
            .doc
            .cables
            .values()
            .filter(|c| c.is_cross_face() || c.is_front() == front)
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
                    let address = a
                        .doc
                        .patch_address(end)
                        .unwrap_or_else(|| a.doc.cable_address(end));
                    let id = cable.map(|id| format!("C{id:03} / ")).unwrap_or_default();
                    if let Some(label) = label {
                        format!(
                            "{id}{address}  >  {} / {} / {}",
                            label.label,
                            label.group,
                            if label.automatic { "AUTO" } else { "OVERRIDE" }
                        )
                    } else if let Some(id) = cable {
                        format!("{address} / {}", a.cable_label(id))
                    } else {
                        format!("{address} / {} / Prise libre", socket.connector)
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
                    "Simulation / {} Y à brochage ou trajet indéterminé / {} entrée(s) sans trajet{}",
                    signal.unresolved_inserts.len() + signal.unresolved_distributions.len(),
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
                from,
                cursor,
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
                    .unwrap_or_else(|| match a.unplug_at(from, *cursor) {
                        Some(id) => {
                            format!("Relâcher pour débrancher C{id:03} / Échap pour garder")
                        }
                        None => "Viser une prise libre / Relâcher ici : annuler".into(),
                    })
            }),
            Some(Drag::Box { .. }) => "Cadre / Modules entiers, prises, puis câbles".into(),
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
                let label = command.label();
                let checked = match command {
                    Command::ToggleConnectorIcons => Some(a.show_connector_icons),
                    Command::AnimateSignal => Some(a.animate_signal),
                    _ => None,
                };
                let label = if let Some(value) = checked {
                    format!("[{}] {label}", if value { "×" } else { " " }).into()
                } else {
                    label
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
                let room = sx - bounds.x - 22;
                let ink = if enabled { WHITE } else { RIM };
                if label.chars().count() as i32 * i32::from(MAIN_CELL) <= room {
                    self.text(bounds.x + 8, y + 13, ink, &label)?;
                } else {
                    let columns = (room / i32::from(SMALL_CELL)).max(1) as usize;
                    for (line, text) in word_wrap(&label, columns).into_iter().take(2).enumerate() {
                        self.raster_text(
                            bounds.x + 8,
                            y + 8 + line as i32 * 8,
                            ink,
                            SMALL_CELL,
                            &text,
                        )?;
                    }
                }
                if let Some(chord) = shortcut {
                    self.text(sx, y + 13, if enabled { MUTED } else { RIM }, &chord)?;
                }
            }
        }
        if let Some(origin) = a.cable_context {
            use crate::app::{CABLE_MENU_TOP, CABLE_MENU_WIDTH, MENU_ROW};
            let bounds = Viewport {
                x: origin.x as i32,
                y: origin.y as i32,
                width: CABLE_MENU_WIDTH,
                height: CABLE_MENU_TOP
                    + MENU_ROW * (a.cable_menu_actions().count() + a.cable_lengths().len()) as i32
                    + 4,
            };
            self.rect(bounds.x, bounds.y, bounds.width, bounds.height, DARK)?;
            self.rim(bounds, RIM)?;
            let lengths = a.cable_lengths();
            for (i, &mm) in lengths.iter().enumerate() {
                self.text_fit(
                    bounds.x + 8,
                    bounds.y + CABLE_MENU_TOP + 13 + i as i32 * MENU_ROW,
                    bounds.width - 16,
                    WHITE,
                    &format!("Longueur  {}", wirebay::document::inventory::metres(mm)),
                )?;
            }
            for (i, command) in a.cable_menu_actions().enumerate() {
                let label = command.label();
                self.text_fit(
                    bounds.x + 8,
                    bounds.y + CABLE_MENU_TOP + 13 + (i + lengths.len()) as i32 * MENU_ROW,
                    bounds.width - 16,
                    if a.available(command) { WHITE } else { RIM },
                    &label,
                )?;
            }
        }
        if let Some(context) = a.context_menu {
            let is_bay = a.doc.is_bay(context.unit);
            let height = if is_bay { 208 } else { 188 };
            self.rect(context.x, context.y, 282, height, RIM)?;
            self.rect(context.x + 2, context.y + 2, 278, height - 4, DARK)?;
            for (index, color) in a.preferences.devices.iter().enumerate() {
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
            for (index, &command) in App::MODULE_ACTIONS
                .iter()
                .take(if is_bay { 8 } else { 7 })
                .enumerate()
            {
                let y = context.y + 52 + index as i32 * 20;
                if index == 6 {
                    self.rect(context.x + 6, y - 14, 270, 1, RIM)?;
                }
                self.text_fit(
                    context.x + 10,
                    y,
                    262,
                    if a.available(App::MODULE_ACTIONS[index]) {
                        MUTED
                    } else {
                        RIM
                    },
                    &command.label(),
                )?;
            }
        }
        Ok(())
    }
}
