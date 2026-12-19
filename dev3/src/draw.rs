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
            Font::Title => (
                include_bytes!("../assets/unscii-8-ascii.bin"),
                &[3, 2, 3, 2, 3, 2, 3, 2],
            ),
            Font::Label => (include_bytes!("../assets/unscii-16-ascii.bin"), &[1; 16]),
        };
        let scale = font.advance() / 8;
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
            x += font.advance();
        }
    }
}

#[derive(Clone, Copy)]
pub enum Font {
    Title,
    Label,
}

impl Font {
    fn advance(self) -> i32 {
        match self {
            Self::Title => 16,
            Self::Label => 8,
        }
    }

    pub fn width(self, text: &str) -> i32 {
        text.len() as i32 * self.advance()
    }
}
