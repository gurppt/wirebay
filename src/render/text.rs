//! X11 core bitmap fonts. Chasses natives, avec un glyphe de repli explicite.
use super::Result;
use x11rb::{connection::Connection, protocol::xproto::*, rust_connection::RustConnection};

pub(super) const MAIN_CELL: u8 = 6;
pub(super) const SMALL_CELL: u8 = 5;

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
    pub id: Font,
    coverage: Box<[u8; 8192]>,
    ascent: i16,
    descent: i16,
}

impl BitmapFont {
    pub fn open(c: &RustConnection, face: Face) -> Result<Option<Self>> {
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
                return Ok(Some(Self {
                    id,
                    coverage,
                    ascent: metrics.font_ascent,
                    descent: metrics.font_descent,
                }));
            }
            c.close_font(id)?;
        }
        Ok(None)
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
                .get(code / 8)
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
