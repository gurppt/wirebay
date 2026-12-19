//! Precompiled, complete Unicode BDF/HEX glyph records. No runtime font engine.
use crate::paint::{Camera, Color, Frame, Rect};

const RECORD: usize = 41;
pub struct Font {
    data: &'static [u8],
    pub height: i32,
    pub ascent: i32,
    fallback: Option<&'static Font>,
}

pub static UNSCII8: Font = Font {
    data: include_bytes!("../gfx/glyphs/unscii-8.bin"),
    height: 8,
    ascent: 8,
    fallback: None,
};
pub static UNSCII8_ALT: Font = Font {
    data: include_bytes!("../gfx/glyphs/unscii-8-alt.bin"),
    height: 8,
    ascent: 8,
    fallback: None,
};
pub static UNSCII16: Font = Font {
    data: include_bytes!("../gfx/glyphs/unscii-16.bin"),
    height: 16,
    ascent: 16,
    fallback: None,
};
pub static COZETTE: Font = Font {
    data: include_bytes!("../gfx/glyphs/cozette.bin"),
    height: 13,
    ascent: 10,
    fallback: Some(&UNSCII16),
};

impl Font {
    pub fn width(&'static self, text: &str) -> i32 {
        text.chars()
            .filter_map(|ch| self.find(ch).1)
            .map(|glyph| i32::from(glyph[4]))
            .sum()
    }

    /// Word wrapping in native pixels; split a single long word at a glyph boundary.
    pub fn lines<'a>(
        &'static self,
        mut text: &'a str,
        width: i32,
    ) -> impl Iterator<Item = &'a str> {
        std::iter::from_fn(move || {
            text = text.trim_start();
            if text.is_empty() {
                return None;
            }
            let mut used = 0;
            let mut word_break = None;
            for (index, ch) in text.char_indices() {
                if ch.is_whitespace() {
                    word_break = Some(index);
                }
                used += self.find(ch).1.map_or(0, |glyph| i32::from(glyph[4]));
                if used > width {
                    let end = word_break.filter(|&end| end > 0).unwrap_or(if index == 0 {
                        ch.len_utf8()
                    } else {
                        index
                    });
                    let (line, rest) = text.split_at(end);
                    text = rest;
                    return Some(line.trim_end());
                }
            }
            Some(std::mem::take(&mut text).trim_end())
        })
    }

    fn glyph(&self, ch: char) -> Option<&'static [u8]> {
        let code = ch as u32;
        let (mut lo, mut hi) = (0, self.data.len() / RECORD);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let stored = u32::from_le_bytes(
                self.data[mid * RECORD..mid * RECORD + 4]
                    .try_into()
                    .unwrap(),
            );
            match stored.cmp(&code) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    return Some(&self.data[mid * RECORD..(mid + 1) * RECORD])
                }
            }
        }
        None
    }

    fn find(&'static self, ch: char) -> (&'static Self, Option<&'static [u8]>) {
        if let Some(glyph) = self.glyph(ch) {
            (self, Some(glyph))
        } else if let Some(fallback) = self.fallback {
            fallback.find(ch)
        } else {
            (self, self.glyph('?'))
        }
    }
}

pub fn draw(
    f: &mut Frame,
    cam: Camera,
    pos: (i32, i32),
    content: &str,
    font: &'static Font,
    max_width: i32,
    color: Color,
) {
    let mut x = pos.0;
    for ch in content.chars() {
        let (source, record) = font.find(ch);
        let Some(g) = record else { continue };
        let advance = i32::from(g[4]);
        if x + advance > pos.0 + max_width {
            break;
        }
        let xoff = i32::from(g[5] as i8);
        let yoff = i32::from(g[6] as i8);
        let width = i32::from(g[7]);
        let height = i32::from(g[8]);
        debug_assert!(source.height >= source.ascent);
        let top = pos.1 + source.ascent - yoff - height;
        if cam.zoom.fract() != 0.0 && cam.zoom >= 0.5 {
            filtered_glyph(
                f,
                cam,
                Rect {
                    x: x + xoff,
                    y: top,
                    w: width,
                    h: height,
                },
                g,
                color,
            );
            x += advance;
            continue;
        }
        for row in 0..height {
            let offset = 9 + row as usize * 2;
            let bits = u16::from_le_bytes([g[offset], g[offset + 1]]);
            for col in 0..width {
                if bits & (1 << col) != 0 {
                    let r = Rect {
                        x: x + xoff + col,
                        y: top + row,
                        w: 1,
                        h: 1,
                    };
                    crate::paint::rect_world(f, cam, r, color);
                }
            }
        }
        x += advance;
    }
}

// Local coverage of the original 1-bit mask. Sample the glyph as a whole
// so two adjacent lit pixels contribute to the same output pixel.
fn filtered_glyph(f: &mut Frame, cam: Camera, glyph: Rect, bits: &[u8], color: Color) {
    if !glyph.visible() {
        return;
    }
    let rect = cam.rect(glyph);
    let area = f.clipped(cam.viewport.intersection(Rect {
        x: rect.x.saturating_sub(1),
        y: rect.y.saturating_sub(1),
        w: rect.w + 2,
        h: rect.h + 2,
    }));
    if !area.visible() {
        return;
    }
    let offset = 0.25 / cam.zoom;
    let taps = |center: f64, start, size| {
        [center - offset, center + offset].map(|p| {
            let i = p.floor() as i32 - start;
            (0..size).contains(&i).then_some(i as usize)
        })
    };
    for y in area.y..area.y + area.h {
        let rows = taps(cam.sample_y(y), glyph.y, glyph.h).map(|row| {
            row.map_or(0, |row| {
                let offset = 9 + row * 2;
                u16::from_le_bytes([bits[offset], bits[offset + 1]])
            })
        });
        if rows == [0, 0] {
            continue;
        }
        for x in area.x..area.x + area.w {
            let mut covered = 0;
            for col in taps(cam.sample_x(x), glyph.x, glyph.w)
                .into_iter()
                .flatten()
            {
                covered += (rows[0] >> col & 1) + (rows[1] >> col & 1);
            }
            if covered != 0 {
                let dst = &mut f.pixels[(y * f.width + x) as usize];
                *dst = crate::paint::blend(*dst, color, (u32::from(covered) * 255 + 2) / 4);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_unicode_tables_and_metrics() {
        assert_eq!(COZETTE.data.len() / RECORD, 6046);
        assert_eq!(UNSCII8.data.len() / RECORD, 3191);
        assert_eq!(UNSCII16.data.len() / RECORD, 3240);
        assert_eq!(COZETTE.glyph('é').unwrap()[4], 6);
        assert!(COZETTE.glyph('\u{e0b0}').is_some()); // Powerline symbol
        assert!(COZETTE.glyph('◆').is_some() || UNSCII16.glyph('◆').is_some());
        assert!(UNSCII8_ALT.glyph('A').is_some());
    }
}
