use super::{
    App, Result, Surface, TextStyle, UnitId, View, DARK, MAIN_CELL, MUTED, PANEL, RIM, SMALL_CELL,
};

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
        let title = a.doc.name(unit).to_uppercase();
        self.hardware_shape(HardwareTile {
            block: &a.layout_for(face).blocks[&unit],
            camera: a.camera_for(face),
            title: &title,
            alias: a.doc.alias(unit),
            accent,
            selected: a.unit_selected(unit),
        })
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
        let z = camera.zoom;
        let x = |v: f64| (origin.x + v * z).round() as i32;
        let y = |v: f64| (origin.y + v * z).round() as i32;
        let width = x(block.size.x) - x(0.);
        let height = y(block.size.y) - y(0.);
        let rim = if selected { super::PICKED } else { RIM };
        self.rect(x(0.), y(0.), width, height, rim)?;
        self.rect(x(0.) + 1, y(0.) + 1, width - 2, height - 2, DARK)?;

        if block.horizontal && height >= 40 {
            let left = x(4.);
            let strip_width = x(block.size.x - 4.) - left;
            for (top, bottom) in [(9., 32.), (48., 71.)] {
                self.rect(left, y(top), strip_width, y(bottom) - y(top), PANEL)?;
            }
        }

        let alias = if alias == "MICROVERB" { "MVERB" } else { alias };
        let title_slot = if block.horizontal {
            if height >= 40 {
                y(32.)..y(48.)
            } else {
                y(0.) + 2..y(block.size.y) - 2
            }
        } else {
            y(0.) + 2..y(26.)
        };
        let room = x(block.size.x - 7.) - x(7.);
        self.rect(
            x(0.) + 1,
            title_slot.start.max(y(0.) + 1),
            width - 2,
            (title_slot.end - title_slot.start).min(height - 2),
            accent,
        )?;
        let ink =
            if ((accent >> 16) & 255) * 299 + ((accent >> 8) & 255) * 587 + (accent & 255) * 114
                >= 133000
            {
                DARK
            } else {
                super::WHITE
            };

        if let Some((label, advance, baseline)) = [title, alias].into_iter().find_map(|label| {
            [MAIN_CELL, SMALL_CELL].into_iter().find_map(|advance| {
                let width = label.chars().count() as i32 * i32::from(advance);
                let baseline = self.text_baseline(title_slot.start, title_slot.end, advance)?;
                (width > 0 && width + i32::from(advance == MAIN_CELL) <= room)
                    .then_some((label, advance, baseline))
            })
        }) {
            self.styled_text(
                x(7.),
                baseline,
                ink,
                TextStyle {
                    advance,
                    bold: true,
                },
                label,
            )?;
        }

        if !block.horizontal && y(52.) - y(0.) >= 39 {
            let (left, right) = if alias == "CR1604" {
                ("INPUT", "INSERT / OUT")
            } else {
                ("INPUT", "OUTPUT")
            };
            let advance = SMALL_CELL;
            self.raster_text(x(8.), y(36.), MUTED, advance, left)?;
            self.raster_text(
                x(block.size.x - 8.) - right.len() as i32 * i32::from(advance),
                y(36.),
                MUTED,
                advance,
                right,
            )?;
        }
        Ok(())
    }
}
