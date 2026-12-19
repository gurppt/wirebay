pub type Point = (i32, i32);
pub type Pixel = [u8; 4];

pub const fn rgb(value: u32) -> Pixel {
    [value as u8, (value >> 8) as u8, (value >> 16) as u8, 0]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> i32 {
        self.x.saturating_add(self.w)
    }

    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.h)
    }

    pub fn contains(self, (x, y): Point) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    pub fn intersect(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        Self::new(
            x,
            y,
            self.right().min(other.right()).saturating_sub(x).max(0),
            self.bottom().min(other.bottom()).saturating_sub(y).max(0),
        )
    }
}

pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Pixel>,
}

impl Bitmap {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    pub fn pixel(&mut self, x: i32, y: i32) -> &mut Pixel {
        &mut self.pixels[y as usize * self.width + x as usize]
    }

    pub fn fill(&mut self, rect: Rect, color: Pixel) {
        let rect = rect.intersect(self.bounds());
        if rect.w == 0 {
            return;
        }
        for y in rect.y..rect.bottom() {
            let start = y as usize * self.width + rect.x as usize;
            self.pixels[start..start + rect.w as usize].fill(color);
        }
    }

    pub fn rgba(&mut self, x: i32, y: i32, rgba: &[u8; 4]) {
        let alpha = u16::from(rgba[3]);
        if alpha != 0 {
            let dest = self.pixel(x, y);
            for (dst, src) in dest[..3].iter_mut().zip(rgba[..3].iter().rev()) {
                *dst =
                    ((u16::from(*src) * alpha + u16::from(*dst) * (255 - alpha) + 127) / 255) as u8;
            }
        }
    }

    pub fn text(&mut self, (mut x, y): Point, text: &str, scale: i32, bold: bool, color: Pixel) {
        for ch in text.bytes() {
            let g = glyph(ch);
            let left = x + i32::from(g[1] as i8) * scale;
            let top = y + (10 - i32::from(g[2] as i8) - i32::from(g[4])) * scale;
            for row in 0..usize::from(g[4]) {
                let offset = 5 + row * 2;
                let bits = u16::from_le_bytes([g[offset], g[offset + 1]]);
                for col in 0..i32::from(g[3]) {
                    if bits & (1 << col) != 0 {
                        self.fill(
                            Rect::new(
                                left + col * scale,
                                top + row as i32 * scale,
                                scale + i32::from(bold),
                                scale,
                            ),
                            color,
                        );
                    }
                }
            }
            x += i32::from(g[0]) * scale;
        }
    }
}

// Cozette ASCII 32–126: 37-byte records, without the original codepoint field.
fn glyph(ch: u8) -> &'static [u8] {
    let data = include_bytes!("../assets/cozette-ascii.bin");
    let ch = if (32..=126).contains(&ch) { ch } else { b'?' };
    let start = usize::from(ch - 32) * 37;
    &data[start..start + 37]
}

pub fn text_width(text: &str, scale: i32) -> i32 {
    text.bytes().map(|ch| i32::from(glyph(ch)[0])).sum::<i32>() * scale
}
