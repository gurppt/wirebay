use super::{App, Result, Surface, UnitId, View, MAIN_CELL, RIM, SMALL_CELL, WHITE};
use crate::layout::Viewport;

pub(super) fn muted_fill(color: u32, base: u32) -> u32 {
    let channel = |shift: u32| (((color >> shift) & 255) + ((base >> shift) & 255)) / 2;
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

pub(super) struct HardwareTile<'a> {
    pub block: &'a crate::layout::Block,
    pub camera: &'a crate::layout::Camera,
    pub title: &'a str,
    pub alias: &'a str,
    pub accent: u32,
    pub selected: bool,
}

impl Surface<'_> {
    pub(super) fn hardware_block(
        &self,
        a: &App,
        face: View,
        unit: UnitId,
        accent: u32,
    ) -> Result<()> {
        let block = &a.layout_for(face).blocks[&unit];
        let camera = a.camera_for(face);
        self.hardware_shape(HardwareTile {
            block,
            camera,
            title: a.doc.name(unit),
            alias: a.doc.alias(unit),
            accent,
            selected: false,
        })?;
        if face == View::Front
            && camera.zoom >= 0.48
            && a.doc
                .instance(unit)
                .is_some_and(|instance| instance.library_key == "generic-sink-monitor")
        {
            use super::{point, DARK, TEAL};
            use crate::layout::p;
            let active = a.layout.blocks[&unit].pins.iter().any(|pin| {
                a.signal_at(&pin.end)
                    .is_some_and(|signal| !signal.confirmed.is_empty())
            });
            let x = block.size.x * 0.5;
            let y = block.size.y * 0.64;
            let at = camera.screen(block.pos + p(x, y));
            let radius = (15. * camera.zoom).round() as u16;
            self.dot(point(at), radius, DARK, true)?;
            self.dot(
                point(at),
                radius.saturating_sub(2),
                if active { TEAL } else { RIM },
                false,
            )?;
        }
        Ok(())
    }

    pub(super) fn hardware_shape(&self, tile: HardwareTile<'_>) -> Result<()> {
        let HardwareTile {
            block,
            camera,
            title,
            alias,
            accent,
            selected,
        } = tile;
        let origin = camera.screen(block.pos);
        let end = camera.screen(block.pos + block.size);
        let x = origin.x.round() as i32;
        let y = origin.y.round() as i32;
        self.module_panel(
            Viewport {
                x,
                y,
                width: end.x.round() as i32 - x,
                height: end.y.round() as i32 - y,
            },
            camera.zoom,
            accent,
            selected,
            title,
            alias,
        )
    }

    pub(super) fn module_panel(
        &self,
        area: Viewport,
        zoom: f64,
        accent: u32,
        selected: bool,
        title: &str,
        alias: &str,
    ) -> Result<()> {
        let rim = if selected { super::PICKED } else { RIM };
        self.rect(area.x, area.y, area.width, area.height, rim)?;
        self.rect(
            area.x + 1,
            area.y + 1,
            area.width - 2,
            area.height - 2,
            muted_fill(accent, super::DARK),
        )?;

        let inset = (8. * zoom).round() as i32 + 1;
        let room = area.width - 2 * inset;
        let top = area.y + ((3. * zoom).round() as i32).max(1);
        let bottom = (area.y + (30. * zoom).round() as i32).min(area.bottom() - 1);
        for label in [title, alias] {
            for advance in [MAIN_CELL, SMALL_CELL] {
                if label.is_empty() || label.chars().count() as i32 * i32::from(advance) > room {
                    continue;
                }
                if let Some(baseline) = self.text_baseline(top, bottom, advance) {
                    return self.raster_text(area.x + inset, baseline, WHITE, advance, label);
                }
            }
        }
        if let Some(baseline) = self.text_baseline(top, bottom, SMALL_CELL) {
            self.text_fit_at_size(area.x + inset, baseline, room, WHITE, title, SMALL_CELL)?;
        }
        Ok(())
    }
}
