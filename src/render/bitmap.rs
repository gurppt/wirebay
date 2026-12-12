//! Native X11 bitmaps. Source pixels are expanded once at an integer scale.
use super::{Result, Surface, Viewport};
use crate::{
    document::ConnectorKind,
    layout::{CONNECTOR_ATLAS, CONNECTOR_RADIUS, CONNECTOR_SIZE},
};
use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};

pub(super) struct Asset {
    scale: u16,
    data: &'static [u8],
}

pub(super) const CONNECTORS: Asset = Asset {
    scale: 1,
    data: CONNECTOR_ATLAS,
};
pub(super) const LOGO: Asset = Asset {
    scale: 3,
    data: include_bytes!("assets/logo.rgba-indexed"),
};

pub(super) fn true_color(rgb: u32, masks: [u32; 3]) -> u32 {
    [16, 8, 0]
        .into_iter()
        .zip(masks)
        .fold(0, |pixel, (shift, mask)| {
            let bits = mask.trailing_zeros();
            pixel | (((((rgb >> shift) & 255) * (mask >> bits) + 127) / 255) << bits)
        })
}

pub(super) struct Bitmap {
    pub width: u16,
    pub height: u16,
    pixmap: Pixmap,
    gc: Gcontext,
    masked: bool,
}

impl Asset {
    pub fn upload(
        &self,
        c: &RustConnection,
        win: Window,
        depth: u8,
        masks: [u32; 3],
    ) -> Result<Bitmap> {
        let source_width = u16::from_le_bytes([self.data[0], self.data[1]]);
        let source_height = u16::from_le_bytes([self.data[2], self.data[3]]);
        let (width, height) = (source_width * self.scale, source_height * self.scale);
        let colors = usize::from(self.data[4]);
        let (palette, pixels) = self.data[5..].split_at(colors * 4);
        let (palette, _) = palette.as_chunks::<4>();
        let mut runs = vec![Vec::new(); colors];
        for (y, row) in pixels.chunks_exact(source_width.into()).enumerate() {
            let mut x = 0;
            for run in row.chunk_by(|left, right| left == right) {
                runs[usize::from(run[0])].push(Rectangle {
                    x: (x * self.scale) as i16,
                    y: (y as u16 * self.scale) as i16,
                    width: run.len() as u16 * self.scale,
                    height: self.scale,
                });
                x += run.len() as u16;
            }
        }

        let pixmap = c.generate_id()?;
        let paint = c.generate_id()?;
        let gc = c.generate_id()?;
        c.create_pixmap(depth, pixmap, win, width, height)?;
        c.create_gc(paint, pixmap, &CreateGCAux::new())?;
        let mut opaque = Vec::new();
        let masked = palette.iter().any(|color| color[3] == 0);
        for (color, runs) in palette.iter().zip(runs) {
            if color[3] == 0 {
                continue;
            }
            let rgb = u32::from_be_bytes([0, color[0], color[1], color[2]]);
            c.change_gc(
                paint,
                &ChangeGCAux::new().foreground(true_color(rgb, masks)),
            )?;
            c.poly_fill_rectangle(pixmap, paint, &runs)?;
            if masked {
                opaque.extend(runs);
            }
        }
        c.free_gc(paint)?;
        let mut options = CreateGCAux::new().graphics_exposures(0);
        if masked {
            let mask = c.generate_id()?;
            let paint = c.generate_id()?;
            c.create_pixmap(1, mask, win, width, height)?;
            c.create_gc(paint, mask, &CreateGCAux::new().foreground(0))?;
            c.poly_fill_rectangle(
                mask,
                paint,
                &[Rectangle {
                    x: 0,
                    y: 0,
                    width,
                    height,
                }],
            )?;
            c.change_gc(paint, &ChangeGCAux::new().foreground(1))?;
            c.poly_fill_rectangle(mask, paint, &opaque)?;
            c.free_gc(paint)?;
            options = options.clip_mask(mask);
            c.create_gc(gc, win, &options)?;
            c.free_pixmap(mask)?;
        } else {
            c.create_gc(gc, win, &options)?;
        }
        Ok(Bitmap {
            width,
            height,
            pixmap,
            gc,
            masked,
        })
    }
}

impl Bitmap {
    pub fn draw(
        &self,
        surface: &Surface,
        source: Viewport,
        destination: Point,
        clip: Viewport,
    ) -> Result<()> {
        let x = i32::from(destination.x);
        let y = i32::from(destination.y);
        let left = x.max(clip.x);
        let top = y.max(clip.y);
        let right = (x + source.width).min(clip.right());
        let bottom = (y + source.height).min(clip.bottom());
        if right <= left || bottom <= top {
            return Ok(());
        }
        if self.masked {
            surface.c.change_gc(
                self.gc,
                &ChangeGCAux::new()
                    .clip_x_origin(x - source.x)
                    .clip_y_origin(y - source.y),
            )?;
        }
        surface.c.copy_area(
            self.pixmap,
            surface.buf,
            self.gc,
            (source.x + left - x) as i16,
            (source.y + top - y) as i16,
            left as i16,
            top as i16,
            (right - left) as u16,
            (bottom - top) as u16,
        )?;
        Ok(())
    }
}

pub(super) fn connector_frame(kind: ConnectorKind, rollover: bool) -> Option<Viewport> {
    let index = match kind {
        ConnectorKind::XlrFemale => 0,
        ConnectorKind::XlrMale => 1,
        ConnectorKind::Ts => 2,
        ConnectorKind::Trs => 3,
        ConnectorKind::Rca => 4,
        ConnectorKind::Unknown => return None,
    };
    Some(Viewport {
        x: (index * 2 + i32::from(rollover)) * CONNECTOR_SIZE,
        y: 0,
        width: CONNECTOR_SIZE,
        height: CONNECTOR_SIZE,
    })
}

impl Surface<'_> {
    pub(super) fn scene_connector(
        &self,
        center: crate::layout::P,
        frame: Viewport,
        camera: &crate::layout::Camera,
        ink: u32,
    ) -> Result<()> {
        use crate::layout::p;
        let colors = usize::from(CONNECTOR_ATLAS[4]);
        let (palette, pixels) = CONNECTOR_ATLAS[5..].split_at(colors * 4);
        let stride = usize::from(u16::from_le_bytes([CONNECTOR_ATLAS[0], CONNECTOR_ATLAS[1]]));
        let marked = |index: &u8| {
            let i = usize::from(*index) * 4;
            palette[i + 3] != 0
                && u16::from(palette[i]) + u16::from(palette[i + 1]) + u16::from(palette[i + 2])
                    >= 420
        };
        let half = f64::from(CONNECTOR_SIZE) / 2.;
        let origin = center - p(half, half);
        let clip = camera.viewport;
        let mut batch = self.scene_runs.borrow_mut();
        batch.clear();
        for (y, row) in pixels.chunks_exact(stride).enumerate() {
            let mut x = 0;
            for run in row[frame.x as usize..frame.right() as usize]
                .chunk_by(|a, b| marked(a) == marked(b))
            {
                if marked(&run[0]) {
                    let area =
                        camera.pixel_rect(origin + p(x as f64, y as f64), p(run.len() as f64, 1.));
                    let left = area.x.max(clip.x);
                    let top = area.y.max(clip.y);
                    let right = area.right().min(clip.right());
                    let bottom = area.bottom().min(clip.bottom());
                    if left < right && top < bottom {
                        batch.push(Rectangle {
                            x: left as i16,
                            y: top as i16,
                            width: (right - left) as u16,
                            height: (bottom - top) as u16,
                        });
                    }
                }
                x += run.len();
            }
        }
        if !batch.is_empty() {
            let gc = self.color_gc(ink, self.gcs.get(&ink).copied(), None)?;
            self.c.poly_fill_rectangle(self.buf, gc, &batch)?;
        }
        Ok(())
    }

    pub(super) fn draw_connector(
        &self,
        center: Point,
        frame: Viewport,
        clip: Viewport,
    ) -> Result<()> {
        let half = CONNECTOR_RADIUS as i16;
        self.connectors.draw(
            self,
            frame,
            Point {
                x: center.x.saturating_sub(half),
                y: center.y.saturating_sub(half),
            },
            clip,
        )
    }
}
