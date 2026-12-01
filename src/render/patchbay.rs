use super::{device_color, App, Result, Surface, TextStyle, DARK, MUTED, PANEL};
use crate::{document::PatchLabel, instance::UnitId, layout::REAR_BAY_HEIGHT};
use std::ops::Range;

const EDGE: f64 = 26.;
const STRIP: f64 = 36.;

impl Surface<'_> {
    pub(super) fn rear_patchbay(
        &self,
        a: &App,
        unit: UnitId,
        accent: u32,
        muted: bool,
    ) -> Result<()> {
        let block = &a.layout.blocks[&unit];
        let screen = a.camera.screen(block.pos);
        let z = a.camera.zoom;
        let x = |v: f64| (screen.x + v * z).round() as i32;
        let y = |v: f64| (screen.y + v * z).round() as i32;
        let cell = |v: f64| (v * z).round().max(1.) as u8;
        let small = cell(5.);
        let right = x(block.size.x);
        let bottom = y(REAR_BAY_HEIGHT);
        let width = right - x(0.);
        let height = bottom - y(0.);
        self.rect(x(0.), y(0.), width, height, accent)?;
        self.rect(x(0.) + 1, y(0.) + 1, width - 2, height - 2, DARK)?;

        let label = format!("{unit} / SAMSON S-PATCH PLUS");
        let rear = "REAR";
        let title_baseline = y(REAR_BAY_HEIGHT / 2. + 3.);
        let rear_x = x(block.size.x - 8.) - rear.len() as i32 * i32::from(small);
        if x(8.) + (label.len() as i32 + 2) * i32::from(small) <= rear_x {
            self.raster_text(x(8.), title_baseline, accent, small, &label)?;
            self.raster_text(rear_x, title_baseline, MUTED, small, rear)?;
        } else {
            self.raster_text(x(8.), title_baseline, accent, small, &unit.to_string())?;
        }

        for bottom_row in [false, true] {
            let strip = if bottom_row {
                REAR_BAY_HEIGHT - EDGE - STRIP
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
            if muted {
                continue;
            }
            let pins = block.pins.iter().filter(|pin| pin.far_side == bottom_row);
            let labels: Vec<_> = pins
                .clone()
                .map(|pin| a.doc.patch_label(&pin.end))
                .collect();
            if labels.is_empty() {
                continue;
            }
            let step = (block.size.x - 16.) / labels.len() as f64;
            let edge = |slot: usize| x(8. + slot as f64 * step);
            let color = |label: &PatchLabel| {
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
                        next.as_ref()
                            .is_some_and(|next| next.peer == label.peer && color(next) == fill)
                    })
                    .count()
                    + first;
                let width = edge(last) - edge(first);
                let separator = i32::from(z >= 0.5 && width > 1);
                self.rect(edge(first), y(strip), width - separator, strip_height, fill)?;
                if cell(6.) >= 3 {
                    self.strip_text(
                        edge(first)..edge(last) - separator,
                        y(strip + 15.),
                        DARK,
                        [cell(6.), cell(4.5)],
                        true,
                        &label.peer.to_string(),
                    )?;
                }
                first = last;
            }
            if z >= 0.55 {
                let number_baseline = y(if bottom_row {
                    REAR_BAY_HEIGHT - 12.
                } else {
                    18.
                });
                for (pin, label) in pins.zip(labels) {
                    let bounds = edge(pin.slot)..edge(pin.slot + 1);
                    let number = &a.doc.socket(&pin.end).unwrap().label;
                    self.strip_text(
                        bounds.clone(),
                        number_baseline,
                        MUTED,
                        [small; 2],
                        false,
                        number,
                    )?;
                    if let Some(label) = label {
                        let prefix = format!("{} ", label.peer);
                        let role = label.label.strip_prefix(&prefix).unwrap_or(&label.label);
                        self.strip_text(
                            bounds,
                            y(strip + 30.),
                            DARK,
                            [small, cell(4.)],
                            false,
                            role,
                        )?;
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
