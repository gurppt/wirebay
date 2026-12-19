use crate::draw::{Point, Rect};

const ZOOM: [u16; 12] = [50, 63, 75, 88, 100, 125, 150, 175, 200, 250, 300, 400];

pub struct Camera {
    offset: (f64, f64),
    step: usize,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            offset: (0.0, 0.0),
            step: 4,
        }
    }

    pub fn percent(&self) -> u16 {
        ZOOM[self.step]
    }

    fn scale(&self) -> f64 {
        f64::from(self.percent()) / 100.0
    }

    pub fn pan(&mut self, (dx, dy): Point) {
        self.offset.0 += f64::from(dx);
        self.offset.1 += f64::from(dy);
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
