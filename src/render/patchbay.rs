use super::{
    device_color, App, Result, Surface, TextStyle, DARK, MAIN_CELL, MUTED, PANEL, SMALL_CELL,
};
use crate::{
    app::{Hit, View},
    document::{CabledPorts, PatchBadge},
    instance::UnitId,
    layout::{connector_icon_fits, CONNECTOR_RADIUS, FRONT_MODES_BOTTOM, FRONT_MODES_TOP},
};
use std::ops::Range;

const EDGE: f64 = 26.;
const STRIP: f64 = 36.;

impl Surface<'_> {
    pub(super) fn patchbay(
        &self,
        a: &App,
        face: View,
        unit: UnitId,
        accent: u32,
        cabled: &CabledPorts<'_>,
    ) -> Result<()> {
        let block = &a.layout_for(face).blocks[&unit];
        let screen = a.camera_for(face).screen(block.pos);
        let z = a.camera_for(face).zoom;
        let x = |v: f64| (screen.x + v * z).round() as i32;
        let y = |v: f64| (screen.y + v * z).round() as i32;
        let small = SMALL_CELL;
        let right = x(block.size.x);
        let bottom = y(block.size.y);
        let width = right - x(0.);
        let height = bottom - y(0.);
        self.rect(x(0.), y(0.), width, height, accent)?;
        self.rect(x(0.) + 1, y(0.) + 1, width - 2, height - 2, DARK)?;

        let alias = a.doc.alias(unit);
        let name = a.doc.name(unit);
        let definition = a.doc.device(unit).unwrap();
        let label = if name == alias || name == definition.name {
            format!("{alias} / {}", definition.name.to_uppercase())
        } else {
            format!("{alias} / {}", name.to_uppercase())
        };
        let rear = if face == View::Front { "FRONT" } else { "REAR" };
        let rear_x = x(block.size.x - 8.) - rear.len() as i32 * i32::from(small);
        if let Some(baseline) = self.text_baseline(y(62.), y(84.), small) {
            if x(8.) + (label.len() as i32 + 2) * i32::from(small) <= rear_x {
                self.raster_text(x(8.), baseline, accent, small, &label)?;
                self.raster_text(rear_x, baseline, MUTED, small, rear)?;
            } else {
                self.raster_text(x(8.), baseline, accent, small, alias)?;
            }
        }
        if face == View::Front && block.modes_visible(a.camera_for(face)) {
            for pair in 1..=block.patch_pairs {
                let (left, right) = block.pair_span(pair);
                let mode = a.doc.normal_mode(unit, pair);
                let hover = a.view == face && a.hover == Some(Hit::Mode(unit, pair));
                let label = mode.map_or("?", |m| m.abbreviation());
                let color = if hover {
                    super::AMBER
                } else if mode.is_some() {
                    accent
                } else {
                    MUTED
                };
                let width = x(right) - x(left);
                let top = y(FRONT_MODES_TOP);
                let height = y(FRONT_MODES_BOTTOM) - top;
                self.rect(
                    x(left),
                    top,
                    width - 1,
                    height,
                    if hover { super::BG } else { PANEL },
                )?;
                if height >= 8 {
                    self.strip_text(x(left)..x(right), y(97.), color, [small; 2], false, label)?;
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
            self.rect(
                x(8.),
                y(strip),
                x(block.size.x - 8.) - x(8.),
                strip_height,
                PANEL,
            )?;
            let pins = block.pins.iter().filter(|pin| pin.far_side == bottom_row);
            let labels: Vec<_> = pins
                .clone()
                .map(|pin| cabled.patch_badge(&pin.end))
                .collect();
            if labels.is_empty() {
                continue;
            }
            let step = (block.size.x - 16.) / labels.len() as f64;
            let edge = |slot: usize| x(8. + slot as f64 * step);
            let color = |label: &PatchBadge<'_>| {
                if label.automatic {
                    device_color(a, label.peer)
                } else {
                    label.color.rgb()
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
                    let preferred = if y(strip + 15.) - y(strip) >= 10 {
                        MAIN_CELL
                    } else {
                        small
                    };
                    self.strip_text(
                        edge(first)..edge(last) - separator,
                        y(strip + 15.),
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
                for (pin, label) in pins.zip(labels) {
                    let bounds = edge(pin.slot)..edge(pin.slot + 1);
                    let number = &a.doc.socket(&pin.end).unwrap().label;
                    if let Some(baseline) = number_baseline {
                        self.strip_text(
                            bounds.clone(),
                            baseline,
                            MUTED,
                            [small; 2],
                            false,
                            number,
                        )?;
                    }
                    if let Some(label) = label.filter(|_| strip_height >= 19) {
                        let role = label.role;
                        let min_room = (step * z).floor() as i32 - 2;
                        if label.automatic
                            && role.chars().count() as i32 * i32::from(small) > min_room
                        {
                            let compact: String =
                                role.chars().filter(|ch| !ch.is_whitespace()).collect();
                            self.strip_text(
                                bounds,
                                y(strip + 30.),
                                DARK,
                                [small; 2],
                                false,
                                &compact,
                            )?;
                        } else {
                            self.strip_text(bounds, y(strip + 30.), DARK, [small; 2], false, role)?;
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
