use super::{
    App, Result, Selection, Surface, TextStyle, UnitId, DARK, MAIN_CELL, MUTED, PANEL, RIM,
    SMALL_CELL,
};

impl Surface<'_> {
    pub(super) fn hardware_block(&self, a: &App, unit: UnitId, accent: u32) -> Result<()> {
        let block = &a.layout.blocks[&unit];
        let origin = a.camera.screen(block.pos);
        let z = a.camera.zoom;
        let x = |v: f64| (origin.x + v * z).round() as i32;
        let y = |v: f64| (origin.y + v * z).round() as i32;
        let width = x(block.size.x) - x(0.);
        let height = y(block.size.y) - y(0.);
        let bay = a.doc.is_bay(unit);
        let rim = if a.sel == Selection::Unit(unit) || bay {
            accent
        } else {
            RIM
        };
        self.rect(x(0.), y(0.), width, height, rim)?;
        self.rect(x(0.) + 1, y(0.) + 1, width - 2, height - 2, DARK)?;

        if block.horizontal && height >= 40 {
            let left = x(4.);
            let strip_width = x(block.size.x - 4.) - left;
            for (top, bottom) in [(9., 32.), (48., 71.)] {
                self.rect(left, y(top), strip_width, y(bottom) - y(top), PANEL)?;
            }
        }

        let title = a.doc.name(unit).to_uppercase();
        let alias = match a.doc.alias(unit) {
            "MICROVERB" => "MVERB",
            alias => alias,
        };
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
        if let Some((label, advance, baseline)) =
            [title.as_str(), alias].into_iter().find_map(|label| {
                [MAIN_CELL, SMALL_CELL].into_iter().find_map(|advance| {
                    let width = label.chars().count() as i32 * i32::from(advance);
                    let baseline = self.text_baseline(title_slot.start, title_slot.end, advance)?;
                    (width > 0 && width + i32::from(advance == MAIN_CELL) <= room)
                        .then_some((label, advance, baseline))
                })
            })
        {
            self.styled_text(
                x(7.),
                baseline,
                accent,
                TextStyle {
                    advance,
                    bold: true,
                },
                label,
            )?;
        }

        if !block.horizontal && y(52.) - y(0.) >= 39 {
            let (left, right) = if bay {
                ("REAR TOP", "REAR BOTTOM")
            } else if a.doc.alias(unit) == "CR1604" {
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
