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
mod scene_text;
mod shortcuts;
mod text;
use crate::theme::*;
use crate::{
    app::{App, Drag, Hit, ModuleMenu, Selection, View, LIST_START},
    instance::UnitId,
    layout::*,
};
use std::collections::BTreeMap;
use text::{BitmapFont, Face, TextStyle, MAIN_CELL, SMALL_CELL};
use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn bay_color(a: &App, unit: UnitId) -> u32 {
    let number = a
        .doc
        .alias(unit)
        .strip_prefix("PB")
        .and_then(|n| n.trim_start_matches('-').parse::<usize>().ok())
        .unwrap_or(1);
    [TEAL, VIOLET, BLUE, GREEN, AMBER, PINK][number.saturating_sub(1) % 6]
}
fn device_color(a: &App, device: UnitId) -> u32 {
    let index = a.module_color_index(device);
    if a.module_colors.contains_key(&device) {
        a.device_palette()[index]
    } else {
        a.theme.devices[index]
    }
}
fn cable_color(a: &App, cable: &crate::document::Cable) -> u32 {
    if let Some(slot) = cable.color {
        return a.device_palette()[[5, 8, 7, 2][slot]];
    }
    a.cable_owner(cable).map_or(a.cable_palette[5], |unit| {
        a.cable_palette[a.module_color_index(unit)]
    })
}

#[cfg(test)]
#[test]
fn explicitly_colored_cable_uses_document_palette_after_theme_change() {
    use crate::document::{Document, End};
    let mut document = Document::empty();
    let a = document.install_patchbay(4).unwrap();
    let b = document.install_patchbay(4).unwrap();
    let id = document
        .connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
        .unwrap();
    document.cables.get_mut(&id).unwrap().color = Some(1);
    let mut app = App::with_document(1024, 600, document);
    let mut palette = *app.device_palette();
    palette[8] = 0x123456;
    app.project_device_palette = Some(palette);
    assert_eq!(cable_color(&app, &app.doc.cables[&id]), 0x123456);
    app.theme.devices[8] = 0xff0066;
    assert_eq!(cable_color(&app, &app.doc.cables[&id]), 0x123456);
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
fn shade(base: u32, rgb: u32, amount: u32, scale: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|shift| {
            let channel = |c| (c >> shift) & 255u32;
            let base = channel(base);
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
    scene_runs: std::cell::RefCell<Vec<Rectangle>>,
    theme: Theme,
    dashed: u32,
    stroke: u32,
    stroke_style: std::cell::Cell<(u32, u32)>,
    cord_edge: u32,
    cord_edge_style: std::cell::Cell<(u32, u32)>,
    cord_plug: u32,
    cord_plug_style: std::cell::Cell<(u32, u32)>,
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
fn encodable(points: &[P]) -> bool {
    points.iter().all(|p| {
        // Leave room for stroke caps and fitted plug ends.
        p.x.abs().max(p.y.abs()) < 32_000.
    })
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
        let theme = Theme::default();
        for &color in ROLES {
            let pixel = bitmap::true_color(theme.rgb(color), masks);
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
        let cord_edge = c.generate_id()?;
        let cord_plug = c.generate_id()?;
        for gc in [cord_edge, cord_plug] {
            c.create_gc(
                gc,
                win,
                &CreateGCAux::new()
                    .cap_style(CapStyle::ROUND)
                    .join_style(JoinStyle::ROUND),
            )?;
        }
        Ok(Self {
            c,
            stroke,
            stroke_style: std::cell::Cell::new((u32::MAX, 0)),
            cord_edge,
            cord_edge_style: std::cell::Cell::new((u32::MAX, 0)),
            cord_plug,
            cord_plug_style: std::cell::Cell::new((u32::MAX, 0)),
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
            scene_runs: Default::default(),
            theme,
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
        let color = self.theme.rgb(color);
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
        let x2 = x.saturating_add(w).min(self.size.0.into());
        let y2 = y.saturating_add(h).min(self.size.1.into());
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
        if self.theme != a.theme {
            for &role in ROLES {
                let rgb = a.theme.rgb(role);
                if self.theme.rgb(role) == rgb {
                    continue;
                }
                let style = ChangeGCAux::new().foreground(bitmap::true_color(rgb, self.masks));
                for gc in [self.gcs[&role], self.small_gcs[&role], self.bold_gcs[&role]] {
                    self.c.change_gc(gc, &style)?;
                }
                if role == WHITE {
                    self.c.change_gc(self.dashed, &style)?;
                }
            }
            self.theme = a.theme;
        }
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
            for pane in 0..2 {
                a.pane_cursor.set(pane);
                self.clip(a.pane_camera(pane).viewport)?;
                self.draw_canvas(a, a.panes[pane], &cabled)?;
            }
            a.pane_cursor.set(a.active_pane.min(1));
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
                    a.doc.alias(pair.units().0),
                    a.doc.alias(pair.units().1),
                    a.relation_ids(pair)
                        .map_or(0, std::collections::BTreeSet::len)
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
            .chain([
                self.dashed,
                self.custom,
                self.stroke,
                self.cord_edge,
                self.cord_plug,
            ])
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
            .chain([
                self.dashed,
                self.custom,
                self.stroke,
                self.cord_edge,
                self.cord_plug,
            ])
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
        let input = a.view == face && (a.split.is_none() || a.pane_cursor.get() == a.active_pane);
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
        for (&id, frame) in &a.frames {
            if let Some(bounds) = a.frame_bounds(id, face).filter(|b| {
                b.x < viewport.right()
                    && b.right() > viewport.x
                    && b.y < viewport.bottom()
                    && b.bottom() > viewport.y
            }) {
                let color = a.device_palette()[frame.color];
                if frame.rack.is_some() {
                    self.rect(
                        bounds.x,
                        bounds.y,
                        bounds.width,
                        bounds.height,
                        shade(self.theme.rgb(BG), color, 1, 10),
                    )?;
                    let rail = (2. * camera.zoom).round().max(1.) as i32;
                    if bounds.width > rail * 2 {
                        self.rect(bounds.x, bounds.y, rail, bounds.height, DARK)?;
                        self.rect(bounds.right() - rail, bounds.y, rail, bounds.height, DARK)?;
                    }
                } else if frame.folded {
                    self.rect(bounds.x, bounds.y, bounds.width, bounds.height, DARK)?;
                }
                self.rim(bounds, color)?;
                let height = a.frame_header_height(id, face);
                self.rect(
                    bounds.x,
                    bounds.y,
                    bounds.width,
                    height,
                    shade(self.theme.rgb(DARK), color, 1, 5),
                )?;
                if frame.rack.is_some() && height > 2 {
                    self.rect(
                        bounds.x,
                        bounds.y,
                        (3. * camera.zoom).round().max(1.) as i32,
                        height,
                        color,
                    )?;
                    self.rect(bounds.x, bounds.y + height - 1, bounds.width, 1, color)?;
                }
                if camera.zoom >= 0.4 / scene_text::HEADING_PIXEL
                    && height
                        >= (scene_text::HEADING_HEIGHT * scene_text::HEADING_PIXEL * camera.zoom)
                            .ceil() as i32
                {
                    let ink = if frame.rack.is_some() || a.frame_target == Some(id) {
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
                    self.scene_text(
                        Viewport {
                            x: bounds.x + 5,
                            y: bounds.y,
                            width: bounds.width - 10,
                            height,
                        },
                        viewport,
                        title_pixel,
                        ink,
                        &title,
                        false,
                    )?;
                }
            }
        }
        if face == View::Rear {
            self.folded_links(a)?;
        }
        let trace = a.trace().filter(|id| {
            let cable = &a.doc.cables[id];
            cable.is_cross_face() || cable.is_front() == (face == View::Front)
        });
        let selected = a.selected_ids();
        let z = camera.zoom;
        let active_unit = match (input.then_some(&a.drag).and_then(Option::as_ref), &a.sel) {
            (Some(Drag::Block { unit, .. }), _) => Some(*unit),
            (_, Selection::Unit(unit)) if input => Some(*unit),
            _ => None,
        };
        let unit_is_active = |unit| {
            active_unit == Some(unit)
                || !matches!(a.sel, Selection::Frame(_)) && a.unit_selected(unit)
        };
        let group_selected = input && matches!(a.sel, Selection::Units(_) | Selection::Frame(_));
        let mut marker_budget = 32usize;
        let mut pulse_budget = 12usize;
        let visible = |unit: UnitId, panel: &crate::layout::Block| {
            let a_screen = camera.screen(panel.pos);
            let b_screen = camera.screen(panel.pos + panel.size);
            !a.hidden_in(unit, face)
                && b_screen.x >= f64::from(viewport.x - 6)
                && b_screen.y >= f64::from(viewport.y - 6)
                && a_screen.x <= f64::from(viewport.right() + 6)
                && a_screen.y <= f64::from(viewport.bottom() + 6)
        };
        let mut units: Vec<_> = layout
            .blocks
            .iter()
            .filter_map(|(&unit, panel)| visible(unit, panel).then_some(unit))
            .collect();
        units.sort_by_key(|&unit| unit_is_active(unit));
        for &unit in &units {
            if a.doc.is_bay(unit) {
                let accent = a
                    .module_colors
                    .get(&unit)
                    .map_or_else(|| bay_color(a, unit), |&n| a.device_palette()[n]);
                self.patchbay(a, face, unit, accent, cabled)?;
            } else {
                self.hardware_block(a, face, unit, device_color(a, unit))?;
            }
        }
        if face == View::Rear {
            let geometry = a.rear_geometry();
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
                    let material = self.cord_ink(color(path.id), !selected.is_empty() && !emphasis);
                    self.canvas_cord(
                        path.points,
                        camera,
                        material,
                        emphasis,
                        [true, true],
                        a.preferences.cable_thickness,
                    )?;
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
                    self.scene_label(at, camera, color(path.id), &label)?;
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
                            crate::app::cord_curve(camera.screen(at), out, camera.screen(to), into);
                        self.canvas_line(points, viewport, PENDING, 2)?;
                    }
                }
            }
            self.multipair_fanout(a)?;
        }
        {
            let badges = a.relation_badges_for(face, camera);
            for badge in &badges {
                let pair = badge.key.units();
                let ids = a.relation_ids(badge.key).unwrap();
                let (start, end, anchor, center) =
                    (badge.start, badge.end, badge.anchor, badge.center);
                let hovered = input && a.hover == Some(Hit::Relation(badge.key));
                let active = unit_is_active(pair.0)
                    || unit_is_active(pair.1)
                    || ids.iter().any(|id| selected.contains(id));
                let signal = a.relation_signal(badge.key);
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
                } else if hovered {
                    ACTIVE
                } else if focused && !active {
                    GRID
                } else if !active {
                    shade(self.theme.rgb(BG), self.theme.rgb(material), 1, 2)
                } else {
                    material
                };
                self.canvas_line(
                    [start, end],
                    viewport,
                    if signal.is_some() { material } else { color },
                    0,
                )?;
                if a.animate_signal && marker_budget > 0 {
                    if let Some((forward, sources)) =
                        matches!(badge.key, crate::app::RelationKey::Rear(_))
                            .then(|| a.aggregate_flow(pair))
                            .flatten()
                    {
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
                if center != anchor {
                    self.canvas_line([anchor, center], viewport, color, 0)?;
                }
            }
            for badge in badges {
                let (center, key) = (badge.center, badge.key);
                let hovered = input && a.hover == Some(Hit::Relation(key));
                let color = if hovered { ACTIVE } else { WHITE };
                if z * scene_text::TITLE_PIXEL < scene_text::MIN_PIXEL {
                    self.dot(point(center), 2, color, false)?;
                } else {
                    self.scene_label(
                        center,
                        camera,
                        color,
                        &format!(
                            "{}×{}",
                            if matches!(key, crate::app::RelationKey::Cross { .. }) {
                                "X:"
                            } else {
                                ""
                            },
                            a.relation_ids(key).unwrap().len()
                        ),
                    )?;
                }
            }
        }
        let mut front_icons = Vec::new();
        for u in units {
            let b = &layout.blocks[&u];
            let panel = camera.pixel_rect(b.pos, b.size);
            let rim = Viewport {
                x: panel.x - 1,
                y: panel.y - 1,
                width: panel.width + 2,
                height: panel.height + 2,
            };
            let active = unit_is_active(u);
            let bay = a.doc.is_bay(u);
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
                        let picked = self.theme.rgb(PICKED);
                        let channel = |shift: u32| (((picked >> shift) & 255u32) + light).min(255);
                        channel(16) << 16 | channel(8) << 8 | channel(0)
                    },
                );
                self.rim(rim, ink)?;
            }
            if let Some(Hit::Relation(pair)) = a.hover {
                if input && (pair.units().0 == u || pair.units().1 == u) && !active {
                    self.rim(rim, ACTIVE)?;
                }
            }
            if !b.ports_visible(camera) {
                continue;
            }
            let radius = camera.jack_radius();
            let inner = (6. * z).round().max(1.) as u16;
            let margin = f64::from(radius) + 10.;
            for pin in &b.pins {
                let world = b.pos + pin.offset;
                let s = camera.pixel(world);
                if s.y < f64::from(viewport.y) - margin
                    || s.y > f64::from(viewport.bottom()) + margin
                    || s.x < f64::from(viewport.x) - margin
                    || s.x > f64::from(viewport.right()) + margin
                {
                    continue;
                }
                let px = s.x as i32;
                let py = s.y as i32;
                let connected = cabled.occupied(&pin.end);
                let center = point(s);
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
                let frame = if a.show_connector_icons && z >= scene_text::MIN_PIXEL {
                    bitmap::connector_frame(kind, hovered || candidate.is_some())
                } else {
                    None
                };
                let marker_ring = radius + 2;
                if let Some(frame) = frame {
                    self.dot(center, radius, color, true)?;
                    self.dot(center, inner, DARK, true)?;
                    if face == View::Front {
                        front_icons.push((world, frame, color));
                    } else {
                        self.scene_connector(world, frame, camera, color)?;
                    }
                } else {
                    self.dot(center, radius, DARK, true)?;
                    self.dot(
                        center,
                        inner,
                        color,
                        connected
                            || port_selected
                            || pending
                            || range_target
                            || candidate == Some(true),
                    )?;
                }
                if (hovered && frame.is_none()) || pending || range_target || candidate.is_some() {
                    self.dot(center, marker_ring, color, false)?;
                }
                if port_selected {
                    let d = i32::from(marker_ring) + 1;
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
                                shade(
                                    self.theme.rgb(BG),
                                    self.theme.rgb(bright),
                                    u32::from(7 - phase),
                                    7,
                                ),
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
                if !bay
                    && z >= 1.
                    && socket.label.chars().count() as f64 * scene_text::DETAIL_WIDTH
                        <= (pin.pitch - 4.).min(b.size.x - 6.)
                {
                    let room = (pin.pitch - 4.).min(b.size.x - 6.);
                    let left =
                        (world.x - room / 2.).clamp(b.pos.x + 3., b.pos.x + b.size.x - 3. - room);
                    let area =
                        camera.pixel_rect(p(left, world.y - JACK_RADIUS - 12.), p(room, 12.));
                    self.scene_detail(
                        area,
                        camera,
                        if connected { WHITE } else { MUTED },
                        &socket.label,
                    )?;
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
                    let color = self.cord_ink(color, !selected.is_empty() && !emphasized);
                    self.canvas_cord(
                        path.points,
                        camera,
                        color,
                        emphasized,
                        [true, true],
                        a.preferences.cable_thickness,
                    )?;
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
        for (lane, path) in a.cross_paths(face).enumerate() {
            let cable = &a.doc.cables[&path.id];
            let emphasized = selected.contains(&path.id) || trace == Some(path.id);
            self.canvas_cord(
                path.points,
                camera,
                self.cord_ink(cable_color(a, cable), !selected.is_empty() && !emphasized),
                emphasized,
                [true, false],
                a.preferences.cable_thickness,
            )?;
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
            // Stagger parallel cross-face stubs: their endpoints share a row,
            // while a full bitmap caption is wider than the port pitch.
            let end = path.points[path.points.len() - 1] + p(0., (lane % 4) as f64 * 16.);
            let label = format!(
                "C{:03} {}",
                path.id,
                if face == View::Rear { "AV" } else { "AR" }
            );
            self.canvas_caption(
                end,
                camera,
                if emphasized { PICKED } else { MUTED },
                &label,
                true,
            )?;
        }
        if let Some(id) = trace {
            let label = format!("C{id:03}");
            let cable = &a.doc.cables[&id];
            for end in cable.ends() {
                self.endpoint_ring(a, end, 8)?;
                if a.dock.ids && !cable.is_cross_face() {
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
                    let points = crate::app::cord_curve(start, direction, end, incoming);
                    let color = if error.is_some() {
                        ERROR
                    } else if target.is_some() {
                        READY
                    } else {
                        PENDING
                    };
                    self.canvas_cord(
                        points,
                        camera,
                        color,
                        false,
                        [fixed_here, target.is_some()],
                        a.preferences.cable_thickness,
                    )?;
                }
            }
            _ => (),
        }
        for (center, frame, color) in front_icons {
            self.scene_connector(center, frame, camera, color)?;
        }
        self.path_marker(a, face)
    }

    fn canvas_line<const N: usize>(
        &self,
        points: [P; N],
        viewport: Viewport,
        color: u32,
        width: u32,
    ) -> Result<()> {
        let draw = |points: &[Point]| {
            if width == 0 {
                self.line(points, color)
            } else {
                self.stroke_line(points, color, width)
            }
        };
        if encodable(&points) {
            return draw(&points.map(point));
        }
        let margin = f64::from(width) + 2.;
        let clip = crate::selection::Rect {
            a: p(
                f64::from(viewport.x) - margin,
                f64::from(viewport.y) - margin,
            ),
            b: p(
                f64::from(viewport.right()) + margin,
                f64::from(viewport.bottom()) + margin,
            ),
        };
        for pair in points.windows(2) {
            if let Some(segment) = clip.clip_segment(pair[0], pair[1]) {
                draw(&segment.map(point))?;
            }
        }
        Ok(())
    }

    fn canvas_cord<const N: usize>(
        &self,
        points: [P; N],
        camera: &Camera,
        color: u32,
        selected: bool,
        plugs: [bool; 2],
        thickness: u8,
    ) -> Result<()> {
        let zoom = camera.zoom;
        let width = cable_body_width(thickness, zoom, selected);
        self.physical_stroke(points, camera, color, width, selected)?;
        let plug_width = width + logical_stroke(2., zoom, 1);
        for (index, present) in plugs.into_iter().enumerate() {
            if !present {
                continue;
            }
            let reverse = index == 1;
            let tip = points[if reverse { N - 1 } else { 0 }];
            if camera.viewport.contains(tip) {
                let mut end = tip;
                let mut length = (10. * zoom).max(4.);
                for step in 1..N {
                    let next = points[if reverse { N - 1 - step } else { step }];
                    let delta = next - end;
                    let run = delta.x.hypot(delta.y);
                    if run > length {
                        end = end + delta * (length / run);
                        break;
                    }
                    end = next;
                    length -= run;
                }
                if encodable(&[tip, end]) {
                    self.cord_line(
                        &[point(tip), point(end)],
                        MUTED,
                        plug_width,
                        self.cord_plug,
                        &self.cord_plug_style,
                    )?;
                } else {
                    self.canvas_line([tip, end], camera.viewport, MUTED, plug_width)?;
                }
            }
        }
        Ok(())
    }

    fn physical_stroke<const N: usize>(
        &self,
        points: [P; N],
        camera: &Camera,
        ink: u32,
        width: u32,
        selected: bool,
    ) -> Result<()> {
        let edge = logical_stroke(1., camera.zoom, 1);
        let edge_ink = self.cord_edge_ink(ink);
        let native = encodable(&points).then(|| points.map(point));
        // The hit path retains all 25 samples. At sub-0.7 zoom the
        // intermediate screen-space vertices cannot resolve individually;
        // halve only the X11 draw segments, preserving both endpoints.
        let mut simplified = [Point { x: 0, y: 0 }; 25];
        let sampled = if camera.zoom < 0.7 && (5..=25).contains(&N) {
            let vertices = native.as_ref();
            vertices.map(|points| {
                let mut count = 0;
                for index in (0..N).step_by(2) {
                    simplified[count] = points[index];
                    count += 1;
                }
                if N.is_multiple_of(2) {
                    simplified[count] = points[N - 1];
                    count += 1;
                }
                count
            })
        } else {
            None
        };
        let stroke = |ink, width| {
            if let Some(native) = &native {
                self.stroke_line(
                    sampled.map_or(native.as_slice(), |count| &simplified[..count]),
                    ink,
                    width,
                )
            } else {
                self.canvas_line(points, camera.viewport, ink, width)
            }
        };
        if selected {
            stroke(PICKED, width + 4 * edge)?;
        }
        if let Some(native) = &native {
            self.cord_line(
                sampled.map_or(native.as_slice(), |count| &simplified[..count]),
                edge_ink,
                width + 2 * edge,
                self.cord_edge,
                &self.cord_edge_style,
            )?;
        } else {
            stroke(edge_ink, width + 2 * edge)?;
        }
        stroke(ink, width)
    }

    fn cord_edge_ink(&self, body: u32) -> u32 {
        let brightness = |color: u32| ((color >> 16) & 255) + ((color >> 8) & 255) + (color & 255);
        if brightness(self.theme.rgb(body)) < 120 && brightness(self.theme.rgb(BG)) < 180 {
            WHITE
        } else {
            CORD_EDGE
        }
    }

    fn cord_ink(&self, ink: u32, dim: bool) -> u32 {
        if dim {
            shade(self.theme.rgb(BG), self.theme.rgb(ink), 2, 5)
        } else {
            ink
        }
    }

    fn stroke_line(&self, points: &[Point], color: u32, width: u32) -> Result<()> {
        self.cord_line(points, color, width, self.stroke, &self.stroke_style)
    }

    fn cord_line(
        &self,
        points: &[Point],
        color: u32,
        width: u32,
        gc: u32,
        style: &std::cell::Cell<(u32, u32)>,
    ) -> Result<()> {
        let color = self.theme.rgb(color);
        if style.get() != (color, width) {
            self.c.change_gc(
                gc,
                &ChangeGCAux::new()
                    .foreground(bitmap::true_color(color, self.masks))
                    .line_width(width),
            )?;
            style.set((color, width));
        }
        self.c.poly_line(CoordMode::ORIGIN, self.buf, gc, points)?;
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
            if d.field >= crate::app::PreferencesDialog::SLACK_FIELD {
                return None;
            } else if d.field == 4 {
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
        let radius = (camera.jack_radius() + 2).max(fallback_radius);
        self.dot(
            point(camera.pixel(block.pos + pin.offset)),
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
        self.pin_tag(anchor, pin.direction, label, color)
    }
    fn pin_tag(&self, anchor: P, direction: P, label: &str, color: u32) -> Result<()> {
        let (x, y) = (anchor.x.round() as i32, anchor.y.round() as i32);
        let width = label.chars().count() as i32 * 5 + 6;
        let gap = 11;
        let (left, top) = if direction.x == 0. {
            (x - width / 2, y + gap)
        } else {
            (
                if direction.x > 0. {
                    x + gap
                } else {
                    x - width - gap
                },
                y - 5,
            )
        };
        self.rect(left, top, width, 11, DARK)?;
        self.small_text(left + 3, top + 8, color, label)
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
            let panel_title = format!("PARC   {}", a.doc.count());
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
                            a.device_palette()[f.color],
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
                        .map_or_else(|| bay_color(a, u), |&n| a.device_palette()[n])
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
                    a.doc.alias(pair.units().0),
                    a.doc.alias(pair.units().1),
                    a.relation_ids(*pair).map_or(0, std::collections::BTreeSet::len)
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
            let actions = a.module_actions(context.unit);
            let height = ModuleMenu::height(actions);
            self.rect(context.x, context.y, ModuleMenu::WIDTH, height, RIM)?;
            self.rect(
                context.x + 2,
                context.y + 2,
                ModuleMenu::WIDTH - 4,
                height - 4,
                DARK,
            )?;
            for (index, color) in a.device_palette().iter().enumerate() {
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
            for (index, &command) in actions.iter().enumerate() {
                let y = context.y + ModuleMenu::TOP + index as i32 * ModuleMenu::ROW;
                if command == crate::commands::Command::Delete {
                    self.rect(context.x + 6, y, ModuleMenu::WIDTH - 12, 1, RIM)?;
                }
                self.text_fit(
                    context.x + 10,
                    y + 14,
                    ModuleMenu::WIDTH - 20,
                    if a.available(command) { MUTED } else { RIM },
                    &command.label(),
                )?;
            }
        }
        Ok(())
    }
}
