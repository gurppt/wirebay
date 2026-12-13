use super::{
    scene_text::{HEADING_PIXEL, HEADING_WIDTH},
    App, Result, Surface, UnitId, View, RIM, WHITE,
};

pub(super) fn muted_fill(color: u32, base: u32) -> u32 {
    let channel = |shift: u32| (((color >> shift) & 255) + ((base >> shift) & 255)) / 2;
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

fn panel_name<'a>(title: &'a str, alias: &'a str, width: f64) -> &'a str {
    let room = width - 16.;
    [title, alias]
        .into_iter()
        .find(|label| {
            !label.is_empty()
                && label.chars().count() as f64 * HEADING_WIDTH * HEADING_PIXEL <= room
        })
        .unwrap_or(title)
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
            && camera.zoom >= 0.3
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
        self.module_panel(block, camera, accent, selected, title, alias)
    }

    pub(super) fn module_panel(
        &self,
        block: &crate::layout::Block,
        camera: &crate::layout::Camera,
        accent: u32,
        selected: bool,
        title: &str,
        alias: &str,
    ) -> Result<()> {
        use crate::layout::p;
        let area = camera.pixel_rect(block.pos, block.size);
        let inset = camera.pixel_rect(block.pos + p(2., 2.), block.size - p(4., 4.));
        let header = camera.pixel_rect(block.pos + p(2., 2.), p(block.size.x - 4., 28.));
        let separator = camera.pixel_rect(block.pos + p(2., 30.), p(block.size.x - 4., 1.));
        let rim = if selected { super::PICKED } else { RIM };
        self.rect(area.x, area.y, area.width, area.height, rim)?;
        let accent = self.theme.rgb(accent);
        let dark = self.theme.rgb(super::DARK);
        self.rect(
            inset.x,
            inset.y,
            inset.width,
            inset.height,
            muted_fill(accent, dark),
        )?;
        if header.height > 0 {
            self.rect(
                header.x,
                header.y,
                header.width,
                header.height,
                super::shade(dark, accent, 1, 3),
            )?;
        }
        if separator.height > 0 {
            self.rect(
                separator.x,
                separator.y,
                separator.width,
                separator.height,
                rim,
            )?;
        }
        let text_area = camera.pixel_rect(block.pos + p(8., 2.), p(block.size.x - 16., 28.));
        // Select the name in scene units, not projected pixels: camera rounding
        // must never toggle between the full name and its short alias.
        let label = panel_name(title, alias, block.size.x);
        self.scene_heading(text_area, camera, WHITE, label)
    }
}

#[cfg(test)]
mod tests {
    use super::panel_name;

    #[test]
    fn panel_name_prefers_full_name_by_logical_width() {
        assert_eq!(panel_name("BSS DPR-404", "bss404", 160.), "BSS DPR-404");
        assert_eq!(panel_name("Samson S-Patch Plus 1", "pb1", 112.), "pb1");
        assert_eq!(
            panel_name("Samson S-Patch Plus 1", "pb1", 280.),
            "Samson S-Patch Plus 1"
        );
    }
}
