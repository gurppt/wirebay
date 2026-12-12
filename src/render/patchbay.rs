use super::{
    device_color, hardware::muted_fill, App, Result, Surface, DARK, MUTED, PANEL, SMALL_CELL, WHITE,
};
use crate::{
    app::{BayDialog, Hit, View},
    document::{CabledPorts, PatchBadge},
    instance::UnitId,
    layout::{Block, Camera, Viewport, FRONT_MODES_BOTTOM, FRONT_MODES_TOP},
};

pub(super) struct BayGraphic<'a> {
    pub block: &'a Block,
    pub camera: &'a Camera,
    pub unit: UnitId,
    pub face: View,
    pub accent: u32,
    pub alias: &'a str,
    pub title: &'a str,
    pub draft: Option<&'a BayDialog>,
}

pub(super) fn mode_ink(mode: Option<crate::document::NormalMode>) -> u32 {
    use crate::document::NormalMode::*;
    match mode {
        Some(HalfNormal) => super::TEAL,
        Some(Normal) => super::AMBER,
        Some(Thru) => super::BLUE,
        Some(Parallel) => super::VIOLET,
        Some(RearSplit) => super::RIM,
        None => super::PANEL,
    }
}

impl Surface<'_> {
    pub(super) fn patchbay(
        &self,
        a: &App,
        face: View,
        unit: UnitId,
        accent: u32,
        cabled: &CabledPorts<'_>,
    ) -> Result<()> {
        let alias = a.doc.alias(unit);
        let name = a.doc.name(unit);
        let definition = a.doc.device(unit).unwrap();
        let manufacturer = &definition.manufacturer;
        let model = if manufacturer.is_empty() {
            definition.name.clone()
        } else {
            format!("{manufacturer} {}", definition.name)
        };
        let title = if name == alias || name == model {
            format!("{alias} / {model}")
        } else {
            format!("{name} / {model}")
        };
        self.patchbay_shape(
            a,
            BayGraphic {
                block: &a.layout_for(face).blocks[&unit],
                camera: a.camera_for(face),
                unit,
                face,
                accent,
                alias,
                title: &title,
                draft: None,
            },
            cabled,
        )
    }

    pub(super) fn patchbay_shape(
        &self,
        a: &App,
        graphic: BayGraphic<'_>,
        cabled: &CabledPorts<'_>,
    ) -> Result<()> {
        let BayGraphic {
            block,
            camera,
            unit,
            face,
            accent,
            alias,
            title,
            draft,
        } = graphic;
        let screen = camera.screen(block.pos);
        let z = camera.zoom;
        let x = |v: f64| (screen.x + v * z).round() as i32;
        let y = |v: f64| (screen.y + v * z).round() as i32;
        let panel = Viewport {
            x: x(0.),
            y: y(0.),
            width: x(block.size.x) - x(0.),
            height: y(block.size.y) - y(0.),
        };
        self.module_panel(
            panel,
            z,
            accent,
            draft.is_none() && a.unit_selected(unit),
            title,
            alias,
        )?;
        if !block.ports_visible(camera) {
            return Ok(());
        }

        let badge = |pin: &crate::layout::Pin| {
            if let Some(editor) = draft {
                if let Some(label) = editor.config.labels.get(&pin.end.socket) {
                    return Some(PatchBadge {
                        role: &label.label,
                        group: &label.group,
                        color: label.color,
                        peer: unit,
                        automatic: false,
                    });
                }
                return a.doc.automatic_patch_badge(&pin.end, cabled);
            }
            cabled.patch_badge(&pin.end)
        };
        for pin in &block.pins {
            let half_pitch = block.pin_pitch(pin) * 0.5;
            let left = x(pin.offset.x - half_pitch) + 1;
            let top = y(pin.offset.y - 24.);
            let bottom = y(pin.offset.y + if block.single_row { 26. } else { 19. });
            let cell = Viewport {
                x: left,
                y: top,
                width: x(pin.offset.x + half_pitch) - left - 1,
                height: bottom - top,
            };
            if cell.x >= camera.viewport.right()
                || cell.right() <= camera.viewport.x
                || cell.y >= camera.viewport.bottom()
                || cell.bottom() <= camera.viewport.y
            {
                continue;
            }
            let label = badge(pin);
            let fill = label.as_ref().map_or(PANEL, |label| {
                let color = if label.automatic {
                    device_color(a, label.peer)
                } else {
                    super::label_color(a, label.color)
                };
                muted_fill(color, DARK)
            });
            self.rect(cell.x, cell.y, cell.width, cell.height, fill)?;
            let jack = y(pin.offset.y);
            let number_bottom = y(pin.offset.y - 8.).min(jack - 6);
            let number = format!(
                "{}{:02}",
                if pin.far_side { 'B' } else { 'T' },
                pin.slot + 1
            );
            if number.len() as i32 * i32::from(SMALL_CELL) + 2 <= cell.width {
                self.centered_bay_text(cell, cell.y + 1, number_bottom, MUTED, &number)?;
            }
            let (role, group) = label.map_or(("", ""), |label| {
                (
                    label.role,
                    if label.automatic {
                        a.doc.alias(label.peer)
                    } else {
                        label.group
                    },
                )
            });
            let text_top = y(pin.offset.y + 7.).max(jack + 6);
            let text_bottom = cell.bottom() - 1;
            let name = if role.is_empty() { group } else { role };
            let group_top = (text_top + text_bottom) / 2;
            if !role.is_empty()
                && !group.is_empty()
                && self
                    .text_baseline(text_top, group_top, SMALL_CELL)
                    .is_some()
                && self
                    .text_baseline(group_top, text_bottom, SMALL_CELL)
                    .is_some()
            {
                self.centered_bay_text(cell, text_top, group_top, WHITE, role)?;
                self.centered_bay_text(cell, group_top, text_bottom, MUTED, group)?;
            } else {
                self.centered_bay_text(cell, text_top, text_bottom, WHITE, name)?;
            }
        }

        if !block.modes_visible(camera) {
            return Ok(());
        }
        let switched = draft.map_or_else(
            || a.doc.has_normalisation(unit),
            |editor| editor.config.wiring.switched(),
        );
        if !switched {
            return Ok(());
        }
        for pair in 1..=block.patch_pairs {
            let column = if face == View::Front {
                pair
            } else {
                block.patch_pairs + 1 - pair
            };
            let (left, right) = block.pair_span(column);
            let cell = Viewport {
                x: x(left) + 1,
                y: y(FRONT_MODES_TOP),
                width: x(right) - x(left) - 2,
                height: y(FRONT_MODES_BOTTOM) - y(FRONT_MODES_TOP),
            };
            if cell.x >= camera.viewport.right() || cell.right() <= camera.viewport.x {
                continue;
            }
            let mode = draft.map_or_else(
                || a.doc.normal_mode(unit, pair),
                |editor| {
                    editor
                        .config
                        .modes
                        .get(pair - 1)
                        .copied()
                        .unwrap_or(editor.initial)
                },
            );
            let contact = if let Some(editor) = draft {
                use crate::{document::End, instance::BayWiring};
                let occupied = |id| cabled.occupied(&End::new(unit, format!("{id}-{pair}")));
                editor.config.wiring.rear_contact(
                    mode,
                    occupied("front-top"),
                    occupied("front-bottom"),
                    editor.config.wiring == BayWiring::NeutrikTrs && occupied("rear-top"),
                )
            } else {
                cabled.normal_continuity(unit, pair)
            };
            let ink = if mode.is_some() { DARK } else { MUTED };
            self.rect(cell.x, cell.y, cell.width, cell.height, mode_ink(mode))?;
            if draft.is_none()
                && face == View::Front
                && a.view == face
                && a.hover == Some(Hit::Mode(unit, pair))
            {
                self.rim(cell, WHITE)?;
            }
            let mut label_area = cell;
            if let Some(closed) = contact.filter(|_| cell.width >= 18) {
                label_area.width -= 6;
                let cx = cell.right() - 4;
                if closed {
                    self.rect(cx, cell.y + 2, 1, cell.height - 4, ink)?;
                } else {
                    let dash = (cell.height - 5) / 2;
                    self.rect(cx, cell.y + 2, 1, dash, ink)?;
                    self.rect(cx, cell.bottom() - 2 - dash, 1, dash, ink)?;
                }
            }
            self.centered_bay_text(
                label_area,
                cell.y,
                cell.bottom(),
                ink,
                mode.map_or("?", |m| m.abbreviation()),
            )?;
        }
        Ok(())
    }

    fn centered_bay_text(
        &self,
        area: Viewport,
        top: i32,
        bottom: i32,
        ink: u32,
        text: &str,
    ) -> Result<()> {
        let Some(baseline) = self.text_baseline(top, bottom, SMALL_CELL) else {
            return Ok(());
        };
        let room = area.width - 2;
        if text.is_empty() || room < i32::from(SMALL_CELL) {
            return Ok(());
        }
        let width = text.chars().count() as i32 * i32::from(SMALL_CELL);
        if width <= room {
            self.raster_text(
                area.x + (area.width - width) / 2,
                baseline,
                ink,
                SMALL_CELL,
                text,
            )
        } else {
            self.text_fit_at_size(area.x + 1, baseline, room, ink, text, SMALL_CELL)
        }
    }
}

impl super::Surface<'_> {
    pub(super) fn contact_tooltip(
        &self,
        a: &super::App,
        unit: crate::instance::UnitId,
        pair: usize,
    ) -> super::Result<()> {
        use super::{p, point, View, AMBER, DARK, MUTED, RIM, TEAL, WHITE};
        use crate::document::End;
        let camera = a.camera_for(View::Front);
        let b = &a.front_layout.blocks[&unit];
        let (left, right) = b.pair_span(pair);
        let at = camera.screen(b.pos + p((left + right) * 0.5, crate::layout::FRONT_MODES_BOTTOM));
        let area = camera.viewport;
        let w = 140;
        let h = 64;
        if area.width < w || area.height < h {
            return Ok(());
        }
        let x = (at.x as i32 - 50).clamp(area.x, area.right() - w);
        let y = (at.y as i32 + 3).clamp(area.y, area.bottom() - h);
        self.rect(x, y, w, h, DARK)?;
        self.rim(
            crate::layout::Viewport {
                x,
                y,
                width: w,
                height: h,
            },
            RIM,
        )?;
        let mode = a
            .doc
            .normal_mode(unit, pair)
            .map_or("?", |mode| mode.name());
        self.text_fit(x + 6, y + 12, w - 12, WHITE, &format!("{pair:02}  {mode}"))?;
        self.small_text(x + 5, y + 24, MUTED, "FRONT")?;
        self.small_text(x + 104, y + 24, MUTED, "REAR")?;
        for (row, dy) in [("top", 34), ("bottom", 53)] {
            self.line(
                &[
                    point(p(f64::from(x + 29), f64::from(y + dy))),
                    point(p(f64::from(x + 105), f64::from(y + dy))),
                ],
                RIM,
            )?;
            for (face, dx) in [("front", 29), ("rear", 105)] {
                let end = End::new(unit, format!("{face}-{row}-{pair}"));
                let ink = a.signal_at(&end).map_or(TEAL, super::signal_color);
                self.dot(
                    point(p(f64::from(x + dx), f64::from(y + dy))),
                    3,
                    ink,
                    a.doc.occupied(&end),
                )?;
            }
        }
        let coords = |dx, dy| point(p(f64::from(x + dx), f64::from(y + dy)));
        match a.doc.normal_continuity(unit, pair) {
            Some(true) => self.line(&[coords(66, 34), coords(66, 53)], TEAL)?,
            Some(false) => self.line(&[coords(66, 34), coords(73, 47)], MUTED)?,
            None => self.small_text(x + 64, y + 46, AMBER, "?")?,
        }
        Ok(())
    }
}
