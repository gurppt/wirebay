//! Chasses fixes en pixels écran, via X11 ou les glyphes bitmap embarqués.
use super::Result;
use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};

pub(super) const MAIN_CELL: u8 = 6;
pub(super) const SMALL_CELL: u8 = 5;

#[derive(Clone, Copy)]
pub(super) enum SceneFace {
    Caption,
    Heading,
    Detail,
}

#[derive(Clone, Copy)]
pub(super) enum Face {
    Main,
    Bold,
    Small,
}

#[derive(Clone, Copy)]
pub(super) struct TextStyle {
    pub advance: u8,
    pub bold: bool,
}

pub(super) struct BitmapFont {
    pub id: Option<Font>,
    coverage: Option<Box<[u8; 8192]>>,
    bitmap: &'static [u8],
    ascent: i16,
    descent: i16,
}

impl BitmapFont {
    fn bitmap_code(ch: char) -> usize {
        match ch {
            ' '..='~' => ch as usize - 32,
            '\u{a0}'..='ÿ' => ch as usize - 160 + 95,
            'Œ' => 191,
            'œ' => 192,
            'Ÿ' => 193,
            '’' => 194,
            '…' => 195,
            '←'..='↓' => ch as usize - '←' as usize + 196,
            _ => '?' as usize - 32,
        }
    }

    pub(super) fn scene_glyph_runs(
        text: &str,
        count: usize,
        face: SceneFace,
        mut run: impl FnMut(usize, usize, usize),
    ) {
        let (font, width, height): (&[u8], _, _) = match face {
            SceneFace::Caption => (include_bytes!("../../gfx/font/5x7.bin"), 5, 7),
            SceneFace::Heading => (include_bytes!("../../gfx/font/6x13B.bin"), 6, 13),
            SceneFace::Detail => (include_bytes!("../../gfx/font/6x12.bin"), 6, 12),
        };
        for (index, ch) in text.chars().take(count).enumerate() {
            let start = Self::bitmap_code(ch) * height;
            for (row, &bits) in font[start..start + height].iter().enumerate() {
                Self::row_runs(bits, |x, len| run(index * width + x, row, len));
            }
        }
    }

    fn row_runs(mut bits: u8, mut run: impl FnMut(usize, usize)) {
        while bits != 0 {
            let start = bits.trailing_zeros();
            let length = (bits >> start).trailing_ones();
            let span = ((1u16 << length) - 1) << start;
            bits &= !(span as u8);
            run(start as usize, length as usize);
        }
    }

    pub fn open(c: &RustConnection, face: Face) -> Result<Self> {
        if std::env::var_os("WIREBAY_EMBEDDED_FONT").is_some() {
            return Ok(Self::embedded(face));
        }
        let (names, width): (&[&[u8]], u8) = match face {
            Face::Main => (
                &[
                    b"-xos4-terminus-medium-r-normal--12-*-*-*-c-60-iso10646-1",
                    b"-misc-fixed-medium-r-normal--13-*-*-*-c-60-iso10646-1",
                    b"6x13",
                ],
                MAIN_CELL,
            ),
            Face::Bold => (
                &[
                    b"-xos4-terminus-bold-r-normal--12-*-*-*-c-60-iso10646-1",
                    b"-misc-fixed-bold-r-normal--13-*-*-*-c-60-iso10646-1",
                ],
                MAIN_CELL,
            ),
            Face::Small => (
                &[
                    b"-misc-fixed-medium-r-normal--7-*-*-*-c-50-iso10646-1",
                    b"5x7",
                ],
                SMALL_CELL,
            ),
        };
        for name in names {
            let id = c.generate_id()?;
            if c.open_font(id, name)?.check().is_err() {
                continue;
            }
            let metrics = c.query_font(id)?.reply()?;
            if metrics.max_bounds.character_width == i16::from(width)
                && metrics.min_bounds.character_width == i16::from(width)
            {
                let columns =
                    usize::from(metrics.max_char_or_byte2 - metrics.min_char_or_byte2) + 1;
                let mut coverage = Box::new([0; 8192]);
                for (row, high) in (metrics.min_byte1..=metrics.max_byte1).enumerate() {
                    for (column, low) in
                        (metrics.min_char_or_byte2..=metrics.max_char_or_byte2).enumerate()
                    {
                        if metrics.all_chars_exist
                            || metrics
                                .char_infos
                                .get(row * columns + column)
                                .is_some_and(|glyph| glyph.character_width > 0)
                        {
                            let code = usize::from(high) * 256 + usize::from(low);
                            coverage[code / 8] |= 1 << (code % 8);
                        }
                    }
                }
                return Ok(Self {
                    id: Some(id),
                    coverage: Some(coverage),
                    bitmap: &[],
                    ascent: metrics.font_ascent,
                    descent: metrics.font_descent,
                });
            }
            c.close_font(id)?;
        }
        Ok(Self::embedded(face))
    }

    fn embedded(face: Face) -> Self {
        let (ascent, descent, bitmap): (_, _, &[u8]) = match face {
            Face::Main => (10, 2, include_bytes!("../../gfx/font/6x12.bin")),
            Face::Bold => (11, 2, include_bytes!("../../gfx/font/6x13B.bin")),
            Face::Small => (6, 1, include_bytes!("../../gfx/font/5x7.bin")),
        };
        Self {
            id: None,
            coverage: None,
            bitmap,
            ascent,
            descent,
        }
    }

    pub fn raster(&self, x: i32, y: i32, advance: u8, text: &str) -> Vec<Rectangle> {
        let height = (self.ascent + self.descent) as usize;
        let mut pixels = Vec::new();
        for (i, ch) in text.chars().take(250).enumerate() {
            let code = Self::bitmap_code(ch);
            for (row, &bits) in self.bitmap[code * height..(code + 1) * height]
                .iter()
                .enumerate()
            {
                Self::row_runs(bits, |start, length| {
                    pixels.push(Rectangle {
                        x: (x + i as i32 * i32::from(advance) + start as i32) as i16,
                        y: (y - i32::from(self.ascent) + row as i32) as i16,
                        width: length as u16,
                        height: 1,
                    });
                });
            }
        }
        pixels
    }

    pub fn baseline(&self, top: i32, bottom: i32) -> Option<i32> {
        let ascent = i32::from(self.ascent);
        let slack = bottom - top - ascent - i32::from(self.descent);
        (slack >= 0).then_some(top + ascent + slack / 2)
    }

    fn glyph(&self, ch: char) -> u16 {
        let supported = |ch: char| {
            let code = ch as usize;
            self.coverage
                .as_deref()
                .and_then(|coverage| coverage.get(code / 8))
                .is_some_and(|byte| byte & (1 << (code % 8)) != 0)
        };
        if supported(ch) {
            ch as u16
        } else if ch == '…' {
            b'.' as u16
        } else {
            b'?' as u16
        }
    }

    pub fn items(&self, text: &str) -> ([u8; 502], usize) {
        let mut bytes = [0; 502];
        let mut len = 2;
        for ch in text.chars().take(250) {
            bytes[len..len + 2].copy_from_slice(&self.glyph(ch).to_be_bytes());
            len += 2;
        }
        bytes[0] = ((len - 2) / 2) as u8;
        (bytes, len)
    }
}
