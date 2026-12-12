use super::{device_color, hardware::muted_fill, App, Result, Surface, DARK, MUTED, PANEL, WHITE};
use crate::{
    app::{BayDialog, Hit, View},
    document::{CabledPorts, PatchBadge},
    instance::UnitId,
    layout::{p, Block, Camera, Viewport},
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
        let z = camera.zoom;
        let x = |v: f64| camera.pixel(block.pos + p(v, 0.)).x as i32;
        let y = |v: f64| camera.pixel(block.pos + p(0., v)).y as i32;
        self.module_panel(
            block,
            camera,
            accent,
            draft.is_none() && a.unit_selected(unit),
            title,
            alias,
        )?;
        if !block.ports_visible(camera) {
            return Ok(());
        }
        let centered_text = |area: Viewport, top, bottom, ink, text: &str| {
            self.scene_text(
                Viewport {
                    y: top,
                    height: bottom - top,
                    ..area
                },
                camera.viewport,
                z * super::scene_text::DETAIL_PIXEL,
                ink,
                text,
                true,
            )
        };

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
            let column = if face == View::Front {
                pin.slot + 1
            } else {
                block.patch_pairs - pin.slot
            };
            let (left_edge, right_edge) = block.pair_span(column);
            let left = x(left_edge + 1.);
            let top = y(pin.offset.y - 24.);
            let bottom = y(pin.offset.y + if block.single_row { 26. } else { 19. });
            let cell = Viewport {
                x: left,
                y: top,
                width: x(right_edge - 1.) - left,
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
                muted_fill(self.theme.rgb(color), self.theme.rgb(DARK))
            });
            self.rect(cell.x, cell.y, cell.width, cell.height, fill)?;
            let number_bottom = y(pin.offset.y - 9.);
            if z >= super::scene_text::MIN_PIXEL {
                let number = format!(
                    "{}{:02}",
                    if pin.far_side { 'B' } else { 'T' },
                    pin.slot + 1
                );
                centered_text(cell, cell.y + 1, number_bottom, MUTED, &number)?;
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
            let text_top = y(pin.offset.y + 10.);
            let text_bottom = cell.bottom() - 1;
            let name = if role.is_empty() { group } else { role };
            let group_top = (text_top + text_bottom) / 2;
            if !role.is_empty()
                && !group.is_empty()
                && f64::from((text_bottom - group_top).min(group_top - text_top))
                    >= super::scene_text::CELL_HEIGHT * z
            {
                centered_text(cell, text_top, group_top, WHITE, role)?;
                centered_text(cell, group_top, text_bottom, MUTED, group)?;
            } else {
                centered_text(cell, text_top, text_bottom, WHITE, name)?;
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
            let cell = block.mode_cell(camera, column);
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
            centered_text(
                label_area,
                cell.y,
                cell.bottom(),
                ink,
                mode.map_or("?", |m| m.abbreviation()),
            )?;
        }
        Ok(())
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
