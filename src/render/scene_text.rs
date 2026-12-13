//! Bitmap runs projected from scene units and copied directly to the X11 pixmap.
use super::{
    text::{BitmapFont, SceneFace},
    Result, Surface, Viewport,
};
use crate::layout::p;
use x11rb::protocol::xproto::{ConnectionExt, Rectangle};

pub(super) use crate::layout::{
    SCENE_BITMAP_VISIBLE as MIN_PIXEL, SCENE_CELL_HEIGHT as CELL_HEIGHT,
    SCENE_CELL_WIDTH as CELL_WIDTH, SCENE_DETAIL_HEIGHT as DETAIL_HEIGHT,
    SCENE_DETAIL_WIDTH as DETAIL_WIDTH, SCENE_TITLE_PIXEL as TITLE_PIXEL,
};
pub(super) const DETAIL_PIXEL: f64 = 1.;
pub(super) const HEADING_PIXEL: f64 = 2.;
pub(super) const HEADING_WIDTH: f64 = 6.;
pub(super) const HEADING_HEIGHT: f64 = 13.;

impl Surface<'_> {
    pub(super) fn scene_label(
        &self,
        center: crate::layout::P,
        camera: &crate::layout::Camera,
        ink: u32,
        text: &str,
    ) -> Result<()> {
        self.canvas_caption(center, camera, ink, text, false)
    }

    pub(super) fn canvas_caption(
        &self,
        center: crate::layout::P,
        camera: &crate::layout::Camera,
        ink: u32,
        text: &str,
        keep_in_view: bool,
    ) -> Result<()> {
        let Some(mut area) = camera.scene_label_bounds(center, text.chars().count()) else {
            return Ok(());
        };
        let clip = camera.viewport;
        if keep_in_view {
            area.x = area
                .x
                .clamp(clip.x, (clip.right() - area.width).max(clip.x));
            area.y = area
                .y
                .clamp(clip.y, (clip.bottom() - area.height).max(clip.y));
        }
        if area.right() <= clip.x
            || area.x >= clip.right()
            || area.bottom() <= clip.y
            || area.y >= clip.bottom()
        {
            return Ok(());
        }
        self.rect(area.x, area.y, area.width, area.height, super::DARK)?;
        self.scene_text(area, clip, TITLE_PIXEL * camera.zoom, ink, text, true)
    }

    /// `area` is the available projected space. `pixel` is the projected
    /// length of one bitmap pixel, derived from a fixed scene metric.
    pub(super) fn scene_text(
        &self,
        area: Viewport,
        clip: Viewport,
        pixel: f64,
        ink: u32,
        text: &str,
        centered: bool,
    ) -> Result<()> {
        self.scene_bitmap(area, clip, pixel, ink, text, centered, SceneFace::Caption)
    }

    pub(super) fn scene_heading(
        &self,
        area: Viewport,
        camera: &crate::layout::Camera,
        ink: u32,
        text: &str,
    ) -> Result<()> {
        self.scene_bitmap(
            area,
            camera.viewport,
            camera.zoom * HEADING_PIXEL,
            ink,
            text,
            false,
            SceneFace::Heading,
        )
    }

    pub(super) fn scene_detail(
        &self,
        area: Viewport,
        camera: &crate::layout::Camera,
        ink: u32,
        text: &str,
    ) -> Result<()> {
        // Detail labels are either present at readable scale or absent; do not
        // render fractional bitmap strokes while passing through low zoom.
        if camera.zoom < 1. {
            return Ok(());
        }
        self.scene_bitmap(
            area,
            camera.viewport,
            camera.zoom * DETAIL_PIXEL,
            ink,
            text,
            true,
            SceneFace::Detail,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn scene_bitmap(
        &self,
        area: Viewport,
        clip: Viewport,
        pixel: f64,
        ink: u32,
        text: &str,
        centered: bool,
        face: SceneFace,
    ) -> Result<()> {
        let (cell_width, cell_height) = match face {
            SceneFace::Caption => (CELL_WIDTH, CELL_HEIGHT),
            SceneFace::Heading => (HEADING_WIDTH, HEADING_HEIGHT),
            SceneFace::Detail => (DETAIL_WIDTH, DETAIL_HEIGHT),
        };
        let height = cell_height * pixel;
        let min_pixel = match face {
            SceneFace::Heading => 0.4,
            SceneFace::Caption => crate::layout::SCENE_CAPTION_VISIBLE,
            SceneFace::Detail => MIN_PIXEL,
        };
        let rounding_slack = if matches!(face, SceneFace::Detail | SceneFace::Heading) {
            1.
        } else {
            0.
        };
        if pixel < min_pixel
            || height > f64::from(area.height) + rounding_slack
            || area.right() <= clip.x
            || area.x >= clip.right()
            || area.bottom() <= clip.y
            || area.y >= clip.bottom()
        {
            return Ok(());
        }
        let advance = cell_width * pixel;
        let max_cells = ((f64::from(area.width) + rounding_slack) / advance).floor() as usize;
        let cells = text.chars().take(max_cells.min(250)).count();
        if cells == 0 {
            return Ok(());
        }
        let width = cells as f64 * advance;
        let left = f64::from(area.x)
            + if centered {
                (f64::from(area.width) - width) / 2.
            } else {
                0.
            };
        let top = f64::from(area.y) + (f64::from(area.height) - height) / 2.;
        let mut batch = self.scene_runs.borrow_mut();
        batch.clear();
        BitmapFont::scene_glyph_runs(text, cells, face, |x, y, len| {
            let projected = |x: usize, y: usize| p(left + x as f64 * pixel, top + y as f64 * pixel);
            let start = projected(x, y);
            let end = projected(x + len, y + 1);
            let x = (start.x.round() as i32).max(clip.x);
            let y = (start.y.round() as i32).max(clip.y);
            let right = (end.x.round() as i32).min(clip.right());
            let bottom = (end.y.round() as i32).min(clip.bottom());
            if x < right && y < bottom {
                batch.push(Rectangle {
                    x: x as i16,
                    y: y as i16,
                    width: (right - x) as u16,
                    height: (bottom - y) as u16,
                });
            }
        });
        if !batch.is_empty() {
            let gc = self.color_gc(ink, self.gcs.get(&ink).copied(), None)?;
            for chunk in batch.chunks(2048) {
                self.c.poly_fill_rectangle(self.buf, gc, chunk)?;
            }
        }
        Ok(())
    }
}
