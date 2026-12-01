use super::Result;
use fontdue::{Font, FontSettings};
use std::{cell::RefCell, collections::HashSet, fs, path::PathBuf};
use x11rb::{
    connection::Connection,
    protocol::{render::*, xproto::Visualid},
    rust_connection::RustConnection,
};

#[derive(Clone, Copy)]
pub(super) struct TextStyle {
    pub advance: u8,
    pub bold: bool,
}

pub(super) struct RasterText {
    font: Font,
    format: Pictformat,
    glyphs: Glyphset,
    uploaded: RefCell<HashSet<u32>>,
}

impl RasterText {
    pub(super) fn new(c: &RustConnection, visual: Visualid) -> Result<Self> {
        let path = std::env::var_os("WIREBAY_FONT").map_or_else(
            || PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"),
            PathBuf::from,
        );
        let bytes = fs::read(&path).map_err(|e| {
            format!(
                "Police {} : {e}. Installer fonts-dejavu-core ou definir WIREBAY_FONT.",
                path.display()
            )
        })?;
        let font = Font::from_bytes(bytes, FontSettings::default())?;
        let formats = c.render_query_pict_formats()?.reply()?;
        let format = formats
            .screens
            .iter()
            .flat_map(|screen| &screen.depths)
            .flat_map(|depth| &depth.visuals)
            .find(|entry| entry.visual == visual)
            .ok_or("Format XRender du visuel introuvable")?
            .format;
        let alpha = formats
            .formats
            .iter()
            .find(|f| f.type_ == PictType::DIRECT && f.depth == 8 && f.direct.alpha_mask == 255)
            .ok_or("Format XRender A8 introuvable")?;
        let glyphs = c.generate_id()?;
        c.render_create_glyph_set(glyphs, alpha.id)?.check()?;
        Ok(Self {
            font,
            format,
            glyphs,
            uploaded: RefCell::default(),
        })
    }

    pub(super) fn target(&self, c: &RustConnection, pixmap: u32) -> Result<Picture> {
        let picture = c.generate_id()?;
        c.render_create_picture(picture, pixmap, self.format, &CreatePictureAux::default())?
            .check()?;
        Ok(picture)
    }

    pub(super) fn ink(c: &RustConnection, rgb: u32) -> Result<Picture> {
        let picture = c.generate_id()?;
        let component = |shift| ((rgb >> shift) & 255u32) as u16 * 257;
        c.render_create_solid_fill(
            picture,
            Color {
                red: component(16),
                green: component(8),
                blue: component(0),
                alpha: u16::MAX,
            },
        )?
        .check()?;
        Ok(picture)
    }

    pub(super) fn draw(
        &self,
        c: &RustConnection,
        target: Picture,
        ink: Picture,
        baseline: (i16, i16),
        style: TextStyle,
        label: &str,
    ) -> Result<()> {
        // One glyph run. XRender reserves 255 for a glyph-set change.
        let mut run = Vec::with_capacity(8 + label.len().min(250) * 4);
        run.extend([0; 4]);
        run.extend(baseline.0.to_ne_bytes());
        run.extend(baseline.1.to_ne_bytes());
        let mut uploaded = self.uploaded.borrow_mut();
        for ch in label.chars().take(250) {
            let index = self.font.lookup_glyph_index(ch);
            let id =
                (u32::from(style.bold) << 24) | (u32::from(style.advance) << 16) | u32::from(index);
            if !uploaded.contains(&id) {
                self.upload(c, id, index, style)?;
                uploaded.insert(id);
            }
            run.extend(id.to_ne_bytes());
            run[0] += 1;
        }
        if run[0] != 0 {
            c.render_composite_glyphs32(PictOp::OVER, ink, target, 0, self.glyphs, 0, 0, &run)?;
        }
        Ok(())
    }

    fn upload(&self, c: &RustConnection, id: u32, index: u16, style: TextStyle) -> Result<()> {
        // DejaVu Sans Mono at 10 px fills a 6 px cell. Keep a single cell
        // width for the editor and use the same proportions on the canvas.
        let (m, bitmap) = self
            .font
            .rasterize_indexed(index, f32::from(style.advance) * (10. / 6.));
        let bold = style.bold && m.width != 0;
        let width = m.width + usize::from(bold);
        let stride = width.next_multiple_of(4);
        let mut padded = vec![0; stride * m.height];
        for (src, dst) in bitmap
            .chunks(m.width.max(1))
            .zip(padded.chunks_mut(stride.max(1)))
        {
            dst[..src.len()].copy_from_slice(src);
            if bold {
                for (offset, &alpha) in src.iter().enumerate() {
                    dst[offset + 1] = dst[offset + 1].max(alpha);
                }
            }
        }
        c.render_add_glyphs(
            self.glyphs,
            &[id],
            &[Glyphinfo {
                width: width as u16,
                height: m.height as u16,
                x: -m.xmin as i16,
                y: (m.height as i32 + m.ymin) as i16,
                x_off: i16::from(style.advance),
                y_off: 0,
            }],
            &padded,
        )?;
        Ok(())
    }
}
