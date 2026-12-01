use super::{App, Result, Selection, Surface, TextStyle, UnitId, DARK, MUTED, PANEL, RIM};

impl Surface<'_> {
    pub(super) fn hardware_block(
        &self,
        a: &App,
        unit: UnitId,
        accent: u32,
        muted: bool,
    ) -> Result<()> {
        let block = &a.layout.blocks[&unit];
        let origin = a.camera.screen(block.pos);
        let z = a.camera.zoom;
        let x = |v: f64| (origin.x + v * z).round() as i32;
        let y = |v: f64| (origin.y + v * z).round() as i32;
        let width = x(block.size.x) - x(0.);
        let height = y(block.size.y) - y(0.);
        let rim = if a.sel == Selection::Unit(unit) || unit.is_bay() {
            accent
        } else {
            RIM
        };
        self.rect(x(0.), y(0.), width, height, rim)?;
        self.rect(x(0.) + 1, y(0.) + 1, width - 2, height - 2, DARK)?;

        if block.horizontal && !muted {
            let left = x(4.);
            let strip_width = x(block.size.x - 4.) - left;
            for (top, bottom) in [(9., 32.), (48., 71.)] {
                self.rect(left, y(top), strip_width, y(bottom) - y(top), PANEL)?;
            }
        }

        let title = a.doc.name(unit).to_uppercase();
        let alias = unit.to_string();
        let title_baseline = y(if block.horizontal {
            block.size.y / 2. + 4.
        } else {
            18.
        });
        let room = x(block.size.x - 7.) - x(7.);
        for label in [&title, &alias] {
            let count = label.chars().count() as i32;
            if count == 0 || count + 1 > room {
                continue;
            }
            let advance = ((6.5 * z).round() as i32).clamp(1, (room - 1) / count);
            self.styled_text(
                x(7.),
                title_baseline,
                accent,
                TextStyle {
                    advance: advance as u8,
                    bold: advance >= 3,
                },
                label,
            )?;
            break;
        }

        if !block.horizontal && !muted && z >= 0.55 {
            let (left, right) = if unit.is_bay() {
                ("REAR TOP", "REAR BOTTOM")
            } else if unit.model == "CR1604" {
                ("INPUT", "INSERT / OUT")
            } else {
                ("INPUT", "OUTPUT")
            };
            let advance = (5. * z).round() as u8;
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
