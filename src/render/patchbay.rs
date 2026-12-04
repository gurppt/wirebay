use super::{
    device_color, App, Result, Surface, TextStyle, DARK, MAIN_CELL, MUTED, PANEL, SMALL_CELL,
};
use crate::{
    app::{BayDialog, Hit, View},
    document::{CabledPorts, PatchBadge},
    instance::UnitId,
    layout::{
        connector_icon_fits, Block, Camera, CONNECTOR_RADIUS, FRONT_MODES_BOTTOM, FRONT_MODES_TOP,
    },
};
use std::ops::Range;

const EDGE: f64 = 26.;
const STRIP: f64 = 36.;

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
        let small = SMALL_CELL;
        let right = x(block.size.x);
        let bottom = y(block.size.y);
        let width = right - x(0.);
        let height = bottom - y(0.);
        self.rect(x(0.), y(0.), width, height, accent)?;
        self.rect(x(0.) + 1, y(0.) + 1, width - 2, height - 2, DARK)?;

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
        if !block.horizontal {
            let room = (width / 2 - 9).max(0);
            self.text_fit(x(7.), y(26.), width - 14, accent, title)?;
            for pin in &block.pins {
                let at = camera.screen(block.pos + pin.offset);
                let top = at.y.round() as i32 - (8. * z).round() as i32;
                let bottom = at.y.round() as i32 + (8. * z).round() as i32;
                let left = if pin.far_side {
                    x(0.) + width / 2 + 2
                } else {
                    x(0.) + 5
                };
                let fill = badge(pin);
                if let Some(label) = &fill {
                    self.rect(
                        left,
                        top,
                        room,
                        bottom - top - 1,
                        if label.automatic {
                            device_color(a, label.peer)
                        } else {
                            super::label_color(a, label.color)
                        },
                    )?;
                }
                if let Some(baseline) = self.text_baseline(top, bottom, MAIN_CELL) {
                    let number = format!(
                        "{}{:02}",
                        if pin.far_side { 'B' } else { 'T' },
                        pin.slot + 1
                    );
                    let text = fill.map_or(number.clone(), |label| {
                        let group = if label.automatic {
                            a.doc.alias(label.peer)
                        } else {
                            label.group
                        };
                        if pin.far_side {
                            format!("{group} {} {number}", label.role)
                        } else {
                            format!("{number} {} {group}", label.role)
                        }
                    });
                    self.text_fit(
                        left + 3,
                        baseline,
                        room - 6,
                        if badge(pin).is_some() { DARK } else { MUTED },
                        &text,
                    )?;
                }
            }
            return Ok(());
        }
        if block.single_row {
            for pin in &block.pins {
                let center = x(pin.offset.x);
                let pitch = (block.pin_pitch(pin) * z).round() as i32;
                let left = center - pitch / 2 + 1;
                let right = left + pitch - 1;
                if let Some(label) = badge(pin) {
                    let color = if label.automatic {
                        device_color(a, label.peer)
                    } else {
                        super::label_color(a, label.color)
                    };
                    self.rect(left, y(27.), right - left, y(46.) - y(27.), color)?;
                    if let Some(baseline) = self.text_baseline(y(27.), y(46.), small) {
                        let group = if label.automatic {
                            a.doc.alias(label.peer)
                        } else {
                            label.group
                        };
                        self.strip_text(left..right, baseline, DARK, [small; 2], true, group)?;
                    }
                }
                if let Some(baseline) = self.text_baseline(y(11.), y(25.), small) {
                    self.strip_text(
                        left..right,
                        baseline,
                        MUTED,
                        [small; 2],
                        false,
                        &format!("T{:02}", pin.slot + 1),
                    )?;
                }
            }
            if let Some(baseline) = self.text_baseline(y(49.), y(74.), small) {
                self.text_fit(x(8.), baseline, width - 16, accent, title)?;
            }
            return Ok(());
        }
        let rear = if face == View::Front { "FRONT" } else { "REAR" };
        let rear_x = x(block.size.x - 8.) - rear.len() as i32 * i32::from(small);
        if let Some(baseline) = self.text_baseline(y(62.), y(84.), small) {
            if x(8.) + (title.chars().count() as i32 + 2) * i32::from(small) <= rear_x {
                self.raster_text(x(8.), baseline, accent, small, title)?;
                self.raster_text(rear_x, baseline, MUTED, small, rear)?;
            } else {
                self.raster_text(x(8.), baseline, accent, small, alias)?;
            }
        }
        if face == View::Front && block.modes_visible(camera) {
            for pair in 1..=block.patch_pairs {
                let (left, right) = block.pair_span(pair);
                let mode = a.doc.normal_mode(unit, pair);
                let hover = a.view == face && a.hover == Some(Hit::Mode(unit, pair));
                let label = mode.map_or("?", |m| m.abbreviation());
                let width = x(right) - x(left) - 1;
                let top = y(FRONT_MODES_TOP);
                let height = y(FRONT_MODES_BOTTOM) - top;
                let ink = if mode.is_some() { DARK } else { MUTED };
                self.rect(x(left), top, width, height, mode_ink(mode))?;
                if hover {
                    self.rim(
                        crate::layout::Viewport {
                            x: x(left),
                            y: top,
                            width,
                            height,
                        },
                        super::WHITE,
                    )?;
                }
                let contact = cabled.normal_continuity(unit, pair);
                let reserved = if width >= 18 && contact.is_some() {
                    7
                } else {
                    0
                };
                if height >= 8 {
                    self.strip_text(
                        x(left)..x(right) - reserved,
                        y(97.),
                        ink,
                        [small; 2],
                        false,
                        label,
                    )?;
                }
                if reserved > 0 {
                    let cx = x(right) - 5;
                    if contact == Some(true) {
                        self.rect(cx, top + 3, 1, height - 6, ink)?;
                    } else {
                        self.rect(cx, top + 3, 1, 2, ink)?;
                        self.rect(cx, top + height - 5, 1, 2, ink)?;
                    }
                }
            }
        }

        for bottom_row in [false, true] {
            let strip = if bottom_row {
                block.size.y - EDGE - STRIP
            } else {
                EDGE
            };
            let strip_height = y(strip + STRIP) - y(strip);
            let detail = strip_height >= 25;
            let name_y = if !detail || bottom_row {
                strip + 15.
            } else {
                strip + 30.
            };
            let role_y = if bottom_row { strip + 30. } else { strip + 15. };
            self.rect(
                x(8.),
                y(strip),
                x(block.size.x - 8.) - x(8.),
                strip_height,
                PANEL,
            )?;
            let mut pins: Vec<_> = block
                .pins
                .iter()
                .filter(|pin| pin.far_side == bottom_row)
                .collect();
            pins.sort_unstable_by(|a, b| a.offset.x.total_cmp(&b.offset.x));
            let labels: Vec<_> = pins.iter().copied().map(badge).collect();
            if labels.is_empty() {
                continue;
            }
            let step = (block.size.x - 16.) / labels.len() as f64;
            let edge = |slot: usize| x(8. + slot as f64 * step);
            let color = |label: &PatchBadge<'_>| {
                if label.automatic {
                    device_color(a, label.peer)
                } else {
                    super::label_color(a, label.color)
                }
            };
            let mut first = 0;
            while first < labels.len() {
                let Some(label) = &labels[first] else {
                    first += 1;
                    continue;
                };
                let fill = color(label);
                let last = labels[first..]
                    .iter()
                    .take_while(|next| {
                        next.as_ref().is_some_and(|next| {
                            next.automatic == label.automatic
                                && (if label.automatic {
                                    next.peer == label.peer
                                } else {
                                    next.group == label.group
                                })
                                && color(next) == fill
                        })
                    })
                    .count()
                    + first;
                let width = edge(last) - edge(first);
                let separator = i32::from(z >= 0.5 && width > 1);
                self.rect(edge(first), y(strip), width - separator, strip_height, fill)?;
                if strip_height >= 12 {
                    let preferred = if strip_height >= 18 { MAIN_CELL } else { small };
                    self.strip_text(
                        edge(first)..edge(last) - separator,
                        y(name_y),
                        DARK,
                        [preferred, small],
                        true,
                        if label.automatic {
                            a.doc.alias(label.peer)
                        } else {
                            label.group
                        },
                    )?;
                }
                first = last;
            }
            if y(EDGE) - y(0.) >= 16 {
                let number_baseline = if connector_icon_fits(a.show_connector_icons, step * z) {
                    let inset = i32::from(CONNECTOR_RADIUS) + 2;
                    let (top, bottom) = if bottom_row {
                        (y(strip + STRIP) + 1, bottom - inset)
                    } else {
                        (y(0.) + inset, y(EDGE) - 1)
                    };
                    self.text_baseline(top, bottom, small)
                } else {
                    Some(y(if bottom_row { block.size.y - 12. } else { 18. }))
                };
                for (display_slot, (pin, label)) in pins.into_iter().zip(labels).enumerate() {
                    let bounds = edge(display_slot)..edge(display_slot + 1);
                    let number =
                        format!("{}{:02}", if bottom_row { 'B' } else { 'T' }, pin.slot + 1);
                    if let Some(baseline) = number_baseline {
                        self.strip_text(
                            bounds.clone(),
                            baseline,
                            MUTED,
                            [small; 2],
                            false,
                            &number,
                        )?;
                    }
                    if let Some(label) = label.filter(|_| detail) {
                        let role = label.role;
                        let min_room = (step * z).floor() as i32 - 2;
                        if label.automatic
                            && role.chars().count() as i32 * i32::from(small) > min_room
                        {
                            let compact: String =
                                role.chars().filter(|ch| !ch.is_whitespace()).collect();
                            self.strip_text(bounds, y(role_y), DARK, [small; 2], false, &compact)?;
                        } else {
                            self.strip_text(bounds, y(role_y), DARK, [small; 2], false, role)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn strip_text(
        &self,
        bounds: Range<i32>,
        baseline: i32,
        color: u32,
        advances: [u8; 2],
        bold: bool,
        label: &str,
    ) -> Result<()> {
        let width = bounds.end - bounds.start;
        let len = label.chars().count() as i32;
        for advance in advances {
            let text_width = len * i32::from(advance) + i32::from(bold);
            if text_width + 2 <= width {
                return self.styled_text(
                    bounds.start + (width - text_width) / 2,
                    baseline,
                    color,
                    TextStyle { advance, bold },
                    label,
                );
            }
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
