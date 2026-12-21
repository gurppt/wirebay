use super::*;
use crate::{
    bay,
    camera::Camera,
    catalog::{Faceplate, MODELS, Model, initial},
    draw::Font,
    equipment,
    geometry::Module,
    model::Bay,
};

const WIDTH: i32 = 744;
const HEIGHT: i32 = 458;
const TITLE: Rect = Rect::new(0, 0, WIDTH, 40);
pub(super) const CLOSE: Rect = Rect::new(WIDTH - 37, 5, 30, 30);
const CLEAR: Rect = Rect::new(WIDTH - 46, 51, 30, 30);
pub(super) const ADD: Rect = Rect::new(464, 411, 156, 32);
const DONE: Rect = Rect::new(630, 411, 98, 32);
const CATEGORIES: [&str; 5] = [
    "All modules",
    "Dynamics",
    "Interfaces",
    "Patchbays",
    "Pedals",
];
const TEXT: u32 = 0xe7eef8;
const MUTED: u32 = 0x9ab3cd;
const ACCENT: u32 = 0x56deca;

fn category(model: Model) -> usize {
    match model.definition().face {
        Faceplate::Stereo => 1,
        Faceplate::Interface => 2,
        Faceplate::Patchbay => 3,
        Faceplate::Pedal { .. } => 4,
    }
}

pub(super) fn category_row(i: usize) -> Rect {
    Rect::new(16, 110 + i as i32 * 36, 140, 34)
}

fn model_row(i: usize) -> Rect {
    Rect::new(172, 110 + i as i32 * 36, 276, 34)
}

pub(super) enum Outcome {
    Stay,
    Close,
    Add(Model),
}

pub(super) struct Library {
    pub origin: Point,
    grab: Option<Point>,
    search: String,
    category: usize,
    selected: Option<(Model, Bitmap)>,
    hovered: Option<Model>,
}

impl Library {
    pub fn new(bounds: Rect, studio: &Studio) -> Self {
        let mut library = Self {
            origin: (
                (bounds.w - WIDTH).max(0) / 2,
                (bounds.h - HEIGHT).max(0) / 2,
            ),
            grab: None,
            search: String::new(),
            category: 0,
            selected: None,
            hovered: None,
        };
        library.filter(studio);
        library
    }

    pub fn constrain(&mut self, bounds: Rect) {
        self.origin.0 = self.origin.0.clamp(0, (bounds.w - WIDTH).max(0));
        self.origin.1 = self.origin.1.clamp(0, (bounds.h - HEIGHT).max(0));
    }

    pub fn dragging(&self) -> bool {
        self.grab.is_some()
    }

    pub fn release(&mut self) {
        self.grab = None;
    }

    pub fn rows(&self) -> impl Iterator<Item = (Rect, Model)> + '_ {
        MODELS
            .into_iter()
            .filter(|&m| {
                (self.category == 0 || self.category == category(m))
                    && (self.search.is_empty()
                        || m.definition()
                            .title
                            .as_bytes()
                            .windows(self.search.len())
                            .any(|s| s.eq_ignore_ascii_case(self.search.as_bytes())))
            })
            .enumerate()
            .map(|(i, model)| (model_row(i).translated(self.origin), model))
    }

    fn model_at(&self, point: Point) -> Option<Model> {
        self.rows()
            .find(|(row, _)| row.contains(point))
            .map(|(_, m)| m)
    }

    pub fn motion(&mut self, point: Option<Point>, bounds: Rect) -> bool {
        if let Some((x, y)) = self.grab {
            let before = self.origin;
            if let Some((px, py)) = point {
                self.origin = (px - x, py - y);
                self.constrain(bounds);
            }
            return self.origin != before;
        }
        let next = point.and_then(|p| self.model_at(p));
        std::mem::replace(&mut self.hovered, next) != next
    }

    fn filter(&mut self, studio: &Studio) {
        self.hovered = None;
        let first = self.rows().next().map(|(_, model)| model);
        self.select(first, studio);
    }

    fn select(&mut self, model: Option<Model>, studio: &Studio) {
        if self.selected.as_ref().map(|s| s.0) == model {
            return;
        }
        self.selected = model.map(|model| {
            // Render a fresh instance, independent of edits to units on the canvas.
            let device = if model == Model::Samson {
                initial::SAMSON
            } else {
                Device::Native(0, model)
            };
            let module = Module::native(device, &studio.front);
            let sprite = if device.is_bay() {
                bay::draw(&Bay::reference(), &studio.front, &module, None)
            } else {
                equipment::draw(&module, Side::Front, None)
            };
            let camera = Camera::fit(Rect::new(0, 0, 254, 96), sprite.bounds());
            (model, camera.rasterize(sprite))
        });
    }

    fn accept(&self) -> Outcome {
        self.selected
            .as_ref()
            .map_or(Outcome::Stay, |s| Outcome::Add(s.0))
    }

    pub fn press(&mut self, point: Point, studio: &Studio) -> Outcome {
        let local = (point.0 - self.origin.0, point.1 - self.origin.1);
        if CLOSE.contains(local) || DONE.contains(local) {
            return Outcome::Close;
        } else if ADD.contains(local) {
            return self.accept();
        } else if TITLE.contains(local) {
            self.grab = Some(local);
            self.hovered = None;
        } else if CLEAR.contains(local) {
            self.search.clear();
            self.filter(studio);
        } else if let Some(i) = (0..CATEGORIES.len()).find(|&i| category_row(i).contains(local)) {
            self.category = i;
            self.filter(studio);
        } else if let Some(model) = self.model_at(point) {
            self.select(Some(model), studio);
        }
        Outcome::Stay
    }

    pub fn key(&mut self, sym: u32, studio: &Studio) -> Outcome {
        match sym {
            0xff1b => return Outcome::Close,
            _ if self.dragging() => return Outcome::Stay,
            0xff0d | 0xff8d => return self.accept(),
            0xff08 => {
                self.search.pop();
            }
            0x20..=0x7e if self.search.len() < 48 => self.search.push(sym as u8 as char),
            _ => return Outcome::Stay,
        }
        self.filter(studio);
        Outcome::Stay
    }

    pub fn draw(&self, frame: &mut Bitmap) {
        let (x, y) = self.origin;
        let at = |r: Rect| r.translated(self.origin);
        let label = |frame: &mut Bitmap, dx, dy, s: &str, color| {
            frame.text((x + dx, y + dy), s, Font::Label, rgb(color));
        };
        frame.bevel(
            Rect::new(x, y, WIDTH, HEIGHT),
            rgb(0x687f99),
            rgb(0x151f33),
            rgb(0x040917),
        );
        frame.fill(Rect::new(x + 1, y + 1, WIDTH - 2, 39), rgb(0x253651));
        frame.fill(Rect::new(x + 1, y + 39, WIDTH - 2, 1), rgb(0x546a85));
        label(frame, 17, 12, "LIBRARY", ACCENT);
        for i in 0..3 {
            frame.fill(
                Rect::new(x + WIDTH / 2 - 26, y + 15 + 4 * i, 52, 1),
                rgb(0x516886),
            );
        }
        let close = at(CLOSE);
        let ink = rgb(chrome::button(frame, close, false));
        let (cx, cy) = close.center();
        frame.fill(Rect::new(cx - 6, cy - 1, 14, 3), ink);
        for i in -6i32..=6 {
            frame.fill(Rect::new(cx - 7 + i.abs(), cy + i, 3, 1), ink);
        }
        frame.bevel(
            Rect::new(x + 16, y + 51, WIDTH - 32, 30),
            rgb(0x52667f),
            rgb(0x0b1528),
            rgb(0x52667f),
        );
        label(frame, 28, 58, "Search", MUTED);
        frame.fill(Rect::new(x + 87, y + 57, 1, 18), rgb(0x445774));
        label(frame, 101, 58, &self.search, TEXT);
        frame.fill(
            Rect::new(x + 101 + Font::Label.width(&self.search), y + 59, 1, 14),
            rgb(ACCENT),
        );
        if self.search.is_empty() {
            label(frame, 106, 58, "Type a model name...", MUTED);
        } else {
            label(frame, WIDTH - 35, 58, "X", MUTED);
        }
        for (dx, title) in [(16, "CATEGORIES"), (172, "MODULES"), (464, "PREVIEW")] {
            label(frame, dx, 90, title, MUTED);
        }
        for (i, title) in CATEGORIES.iter().enumerate() {
            let rect = at(category_row(i));
            let active = self.category == i;
            if active {
                highlight(frame, rect);
            }
            frame.text(
                (rect.x + 11, rect.y + 9),
                title,
                Font::Label,
                rgb(if active { ACCENT } else { TEXT }),
            );
        }
        for (row, model) in self.rows() {
            let active = self.selected.as_ref().is_some_and(|s| s.0 == model);
            if active {
                highlight(frame, row);
            } else {
                frame.fill(
                    row,
                    rgb(if self.hovered == Some(model) {
                        0x304460
                    } else {
                        0x1d2b42
                    }),
                );
            }
            icon(frame, (row.x + 10, row.y + 9), model);
            frame.text(
                (row.x + 44, row.y + 9),
                model.definition().title,
                Font::Label,
                rgb(TEXT),
            );
            if active {
                frame.text((row.right() - 20, row.y + 9), ">", Font::Label, rgb(ACCENT));
            }
        }
        if let Some((model, preview)) = &self.selected {
            let area = Rect::new(x + 464, y + 110, 264, 118);
            frame.fill(area, rgb(0x0c1628));
            frame.blit(
                preview,
                (
                    area.center().0 - preview.width as i32 / 2,
                    area.center().1 - preview.height as i32 / 2,
                ),
            );
            label(frame, 464, 240, model.definition().title, TEXT);
            label(frame, 464, 264, CATEGORIES[category(*model)], ACCENT);
            label(frame, 464, 301, "CONNECTIONS", MUTED);
            let lines = match model.definition().face {
                Faceplate::Stereo => ["Rear   2 x IN    TRS", "       2 x OUT   TRS", ""],
                Faceplate::Interface => [
                    "Front  2 combo / 2 phones",
                    "Rear   6 combo",
                    "      10 line outputs",
                ],
                Faceplate::Patchbay => [
                    "Front  24 pairs  TRS",
                    "Rear   24 pairs  TRS",
                    "Normal / Half / Thru",
                ],
                Faceplate::Pedal { .. } => ["Front  1 x IN    TS", "       1 x OUT   TS", ""],
            };
            for (i, line) in lines.iter().enumerate() {
                label(frame, 464, 326 + i as i32 * 21, line, TEXT);
            }
        } else {
            label(frame, 182, 119, "No matching modules", MUTED);
        }
        frame.fill(Rect::new(x + 16, y + 401, WIDTH - 32, 1), rgb(0x344762));
        for (rect, text, active) in [
            (ADD, "Add to canvas", self.selected.is_some()),
            (DONE, "Close", false),
        ] {
            let ink = chrome::button(frame, at(rect), active);
            let color = if rect == ADD && !active {
                0x7787a0
            } else {
                ink
            };
            label(
                frame,
                rect.center().0 - Font::Label.width(text) / 2,
                rect.y + 8,
                text,
                color,
            );
        }
    }
}

fn highlight(frame: &mut Bitmap, rect: Rect) {
    frame.fill(rect, rgb(0x204453));
    frame.fill(Rect::new(rect.x, rect.y, 3, rect.h), rgb(ACCENT));
}

pub(super) fn icon(frame: &mut Bitmap, (x, y): Point, model: Model) {
    let def = model.definition();
    frame.bevel(
        Rect::new(x, y, 24, 16),
        rgb(0x8cabc0),
        rgb(def.color),
        rgb(0x060d1b),
    );
    if matches!(def.face, Faceplate::Pedal { .. }) {
        frame.fill(Rect::new(x + 8, y + 4, 8, 9), rgb(0x152338));
        for dx in [3, 18] {
            frame.fill(Rect::new(x + dx, y + 8, 3, 3), rgb(TEXT));
        }
    } else {
        for i in 0..5 {
            for dy in [4, 9] {
                frame.fill(Rect::new(x + 3 + i * 4, y + dy, 2, 2), rgb(TEXT));
            }
        }
    }
}
