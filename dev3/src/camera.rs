use crate::draw::{Bitmap, Point, Rect};

const ZOOM: [u16; 20] = [
    10, 13, 16, 20, 25, 30, 33, 40, 50, 63, 75, 88, 100, 125, 150, 175, 200, 250, 300, 400,
];

#[derive(Clone, PartialEq)]
pub struct Camera {
    offset: (f64, f64),
    step: usize,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            offset: (0.0, 0.0),
            step: 12,
        }
    }

    pub fn percent(&self) -> u16 {
        ZOOM[self.step]
    }

    pub fn fit(view: Rect, bounds: Rect) -> Self {
        let step = ZOOM
            .iter()
            .rposition(|&z| {
                bounds.w * i32::from(z) <= (view.w + 2) * 100
                    && bounds.h * i32::from(z) <= (view.h + 2) * 100
            })
            .unwrap_or(0)
            .min(12);
        let mut camera = Self {
            step,
            ..Self::new()
        };
        let scale = camera.scale();
        let center = view.center();
        let (x, y) = bounds.center();
        camera.pan((
            center.0 - (x as f64 * scale).round() as i32,
            center.1 - (y as f64 * scale).round() as i32,
        ));
        camera
    }

    pub fn scale(&self) -> f64 {
        f64::from(self.percent()) / 100.0
    }

    pub fn pan(&mut self, (dx, dy): Point) {
        self.offset.0 += f64::from(dx);
        self.offset.1 += f64::from(dy);
    }

    pub fn at(&self, (x, y): Point) -> Self {
        Self {
            offset: (
                self.offset.0 + f64::from(x) * self.scale(),
                self.offset.1 + f64::from(y) * self.scale(),
            ),
            step: self.step,
        }
    }

    pub fn screen(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            self.offset.0 + x * self.scale(),
            self.offset.1 + y * self.scale(),
        )
    }

    fn sample(&self, (x, y): Point) -> (f64, f64) {
        let scale = self.scale();
        (
            (f64::from(x) + 0.5 - self.offset.0) / scale,
            (f64::from(y) + 0.5 - self.offset.1) / scale,
        )
    }

    pub fn logical_pixel(&self, point: Point) -> Point {
        let (x, y) = self.sample(point);
        (x.floor() as i32, y.floor() as i32)
    }

    // Both projection and hit-testing use the centre of the screen pixel.
    pub fn project(&self, rect: Rect) -> Rect {
        let scale = self.scale();
        let edge = |coord: i32, offset: f64| {
            let coord = f64::from(coord);
            let guess = (coord * scale + offset - 0.5).ceil() as i32;
            // Correct ties using the same inverse transform as the sampler.
            let sample = |screen: i32| (f64::from(screen) + 0.5 - offset) / scale;
            if sample(guess.saturating_sub(1)) >= coord {
                guess.saturating_sub(1)
            } else if sample(guess) < coord {
                guess.saturating_add(1)
            } else {
                guess
            }
        };
        let x = edge(rect.x, self.offset.0);
        let y = edge(rect.y, self.offset.1);
        let right = edge(rect.right(), self.offset.0);
        let bottom = edge(rect.bottom(), self.offset.1);
        Rect::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }

    pub fn zoom_at(&mut self, point: Point, up: bool) -> bool {
        let next = if up {
            (self.step + 1).min(ZOOM.len() - 1)
        } else {
            self.step.saturating_sub(1)
        };
        if next == self.step {
            return false;
        }
        let (x, y) = self.sample(point);
        self.step = next;
        let scale = self.scale();
        self.offset = (
            f64::from(point.0) + 0.5 - x * scale,
            f64::from(point.1) + 0.5 - y * scale,
        );
        true
    }

    // The local sprite is rebuilt only on zoom or content changes. Integer pans
    // translate the same samples; neither the screen nor a previous zoom is filtered.
    pub fn rasterize(&self, source: Bitmap) -> Bitmap {
        if self.percent() == 100 {
            return source;
        }
        if self.percent().is_multiple_of(100) {
            let factor = usize::from(self.percent() / 100);
            let mut result = Bitmap::new(source.width * factor, source.height * factor);
            for (y, row) in result.pixels.chunks_mut(result.width).enumerate() {
                let start = y / factor * source.width;
                for (col, block) in row.chunks_mut(factor).enumerate() {
                    block.fill(source.pixels[start + col]);
                }
            }
            return result;
        }

        let rect = self.project(source.bounds());
        let mut result = Bitmap::new(rect.w as usize, rect.h as usize);
        let scale = self.scale();
        let columns: Vec<_> = (rect.x..rect.right())
            .map(|x| coverage(x, self.offset.0, scale, source.width))
            .collect();
        for (y, row) in result.pixels.chunks_mut(result.width).enumerate() {
            let rows = coverage(rect.y + y as i32, self.offset.1, scale, source.height);
            for (pixel, cols) in row.iter_mut().zip(&columns) {
                let mut sum = [0u32; 3];
                for (sy, wy) in rows.clone() {
                    for (sx, wx) in cols.clone() {
                        let color = source.pixels[sy * source.width + sx];
                        for (value, channel) in sum.iter_mut().zip(color) {
                            *value += u32::from(channel) * wx * wy;
                        }
                    }
                }
                for (channel, value) in pixel.iter_mut().zip(sum) {
                    *channel = ((value + 32768) >> 16) as u8;
                }
            }
        }
        result
    }
}

// Split its area into weights summing to 256, extending the edge texels.
fn coverage(
    screen: i32,
    offset: f64,
    scale: f64,
    size: usize,
) -> impl Iterator<Item = (usize, u32)> + Clone {
    let start = (f64::from(screen) - offset) / scale;
    let first = start.floor() as i32;
    let mut previous = 0;
    (first..(start + 1. / scale).ceil() as i32).map(move |index| {
        let end = ((f64::from(index + 1) - start) * scale).min(1.0);
        let cumulative = (end * 256.0).round() as u32;
        let weight = cumulative - previous;
        previous = cumulative;
        (index.clamp(0, size as i32 - 1) as usize, weight)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::rgb;

    #[test]
    fn fractional_zoom_retains_single_pixel_lines_and_integer_zoom_is_exact() {
        let line = || {
            let mut image = Bitmap::new(4, 4);
            image.fill(Rect::new(1, 0, 1, 4), rgb(0xffffff));
            image
        };
        let mut camera = Camera::new();
        camera.zoom_at((0, 0), true);
        let filtered = camera.rasterize(line());
        assert_eq!(filtered.width, 5);
        for row in filtered.pixels.chunks(5) {
            let total: u16 = row.iter().map(|pixel| u16::from(pixel[0])).sum();
            assert!((318..=320).contains(&total));
        }
        for _ in 0..3 {
            camera.zoom_at((0, 0), true);
        }
        let doubled = camera.rasterize(line());
        assert_eq!((doubled.width, doubled.height), (8, 8));
        for row in doubled.pixels.chunks(8) {
            for (x, &pixel) in row.iter().enumerate() {
                assert_eq!(pixel, rgb(if x / 2 == 1 { 0xffffff } else { 0 }));
            }
        }
    }

    #[test]
    fn zoom_preserves_pointer_anchor_and_projected_pixels_after_pan() {
        let mut camera = Camera::new();
        camera.pan((17, -31));
        let pointer = (112, 62);
        let anchor = camera.sample(pointer);
        let rect = Rect::new(81, 80, 16, 16);
        for up in [
            true, true, true, true, false, false, false, false, false, false, false, false,
        ] {
            assert!(camera.zoom_at(pointer, up));
            let (x, y) = camera.sample(pointer);
            assert!((x - anchor.0).abs() < 1e-10 && (y - anchor.1).abs() < 1e-10);
            let screen = camera.project(rect);
            for y in screen.y - 1..=screen.bottom() {
                for x in screen.x - 1..=screen.right() {
                    assert_eq!(
                        screen.contains((x, y)),
                        rect.contains(camera.logical_pixel((x, y)))
                    );
                }
            }
        }
    }
}
