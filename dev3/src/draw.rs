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

    pub fn center(self) -> Point {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub fn translated(self, (x, y): Point) -> Self {
        Self::new(self.x + x, self.y + y, self.w, self.h)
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
    clip: Rect,
}

impl Bitmap {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
            clip: Rect::new(0, 0, width as i32, height as i32),
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width as i32, self.height as i32)
    }

    pub fn clip(&self) -> Rect {
        self.clip
    }

    pub fn set_clip(&mut self, area: Rect) {
        self.clip = area.intersect(self.bounds());
    }

    pub fn pixel(&mut self, x: i32, y: i32) -> &mut Pixel {
        &mut self.pixels[y as usize * self.width + x as usize]
    }

    pub fn blit(&mut self, source: &Bitmap, origin: Point) {
        let area = source.bounds().translated(origin).intersect(self.clip);
        if area.w == 0 {
            return;
        }
        for y in area.y..area.bottom() {
            let src = (y - origin.1) as usize * source.width + (area.x - origin.0) as usize;
            let dst = y as usize * self.width + area.x as usize;
            self.pixels[dst..dst + area.w as usize]
                .copy_from_slice(&source.pixels[src..src + area.w as usize]);
        }
    }

    pub fn fill(&mut self, rect: Rect, color: Pixel) {
        let rect = rect.intersect(self.clip);
        if rect.w == 0 {
            return;
        }
        for y in rect.y..rect.bottom() {
            let start = y as usize * self.width + rect.x as usize;
            self.pixels[start..start + rect.w as usize].fill(color);
        }
    }

    pub fn bevel(&mut self, rect: Rect, light: Pixel, body: Pixel, dark: Pixel) {
        let Rect { x, y, w, h } = rect;
        self.fill(rect, dark);
        self.fill(Rect::new(x, y, w - 1, h - 1), light);
        self.fill(Rect::new(x + 1, y + 1, w - 2, h - 2), body);
    }

    // Unscii (public domain, viznut.fi/unscii), ASCII 32..126 from the project's
    // unscii-8 and unscii-16 hex files. Both cuts have the same advance.
    pub fn text(&mut self, (mut x, y): Point, text: &str, font: Font, color: Pixel) {
        let (data, rows): (&[u8], &[i32]) = match font {
            // Stretch the seven ink rows to 18px, retaining whole pixel strokes.
            Font::Title | Font::CompactTitle => (
                include_bytes!("../assets/unscii-8-ascii.bin"),
                &[3, 2, 3, 2, 3, 2, 3, 2],
            ),
            Font::Label => (include_bytes!("../assets/unscii-16-ascii.bin"), &[1; 16]),
            Font::Point => {
                // Cozette ASCII: five metrics then sixteen little-endian scanlines.
                let glyphs = include_bytes!("../assets/cozette-ascii.bin");
                for ch in text.bytes() {
                    let start = usize::from(ch.clamp(32, 126) - 32) * 37;
                    let glyph = &glyphs[start..start + 37];
                    let top = y + 8 - i32::from(glyph[4]) - i32::from(glyph[2] as i8);
                    for row in 0..usize::from(glyph[4]) {
                        for col in 0..6 {
                            if glyph[5 + row * 2] & (1 << col) != 0 {
                                self.fill(Rect::new(x + col, top + row as i32, 1, 1), color);
                            }
                        }
                    }
                    x += font.spacing(ch);
                }
                return;
            }
        };
        let scale = if matches!(font, Font::Label) { 1 } else { 2 };
        for ch in text.bytes() {
            let first = usize::from(ch.clamp(32, 126) - 32) * rows.len();
            let mut top = y;
            for (&height, bits) in rows.iter().zip(&data[first..]) {
                for col in 0..8 {
                    if bits & (128 >> col) != 0 {
                        self.fill(Rect::new(x + col * scale, top, scale, height), color);
                    }
                }
                top += height;
            }
            x += font.spacing(ch);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Font {
    Title,
    CompactTitle,
    Label,
    Point,
}

impl Font {
    fn spacing(self, ch: u8) -> i32 {
        match self {
            Self::Title => 16,
            Self::CompactTitle => 14,
            Self::Label => 8,
            Self::Point if ch == b' ' => 2,
            Self::Point => 6,
        }
    }

    pub fn width(self, text: &str) -> i32 {
        text.bytes().map(|ch| self.spacing(ch)).sum()
    }
}
