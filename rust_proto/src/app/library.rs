use super::*;
use crate::paint::{Face, Rect};
use wirebay::model_library::{self, CatalogEntry};

const ROW: i32 = 23;

pub(super) struct Library {
    entries: Vec<CatalogEntry>,
    visible: Vec<usize>,
    selected: usize,
    offset: usize,
    query: String,
    notice: String,
}

impl Library {
    fn new() -> Self {
        let directory = wirebay::paths::config_directory().map(|base| base.join("devices"));
        let (entries, notice) = model_library::catalog(
            directory
                .as_deref()
                .ok_or_else(|| "No portable library directory".into()),
        );
        Self {
            visible: (0..entries.len()).collect(),
            entries,
            selected: 0,
            offset: 0,
            query: String::new(),
            notice,
        }
    }

    fn selected(&self) -> Option<&CatalogEntry> {
        self.visible
            .get(self.selected)
            .map(|&index| &self.entries[index])
    }

    fn filter(&mut self) {
        let query = self.query.trim().to_lowercase();
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.matches(&query))
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
        self.offset = 0;
    }

    fn bounds((w, h): (i32, i32)) -> Rect {
        let width = (w - 28).clamp(1, 680);
        let height = (h - 30).clamp(130, 472);
        Rect {
            x: (w - width) / 2,
            y: (h - height) / 2,
            w: width,
            h: height,
        }
    }

    fn rows(area: Rect) -> Rect {
        Rect {
            x: area.x + 8,
            y: area.y + 52,
            w: area.w - 16,
            h: area.h - 110,
        }
    }

    fn buttons(area: Rect) -> [Rect; 2] {
        let button = Rect {
            x: area.x + area.w - 200,
            y: area.y + area.h - 28,
            w: 94,
            h: 22,
        };
        [
            button,
            Rect {
                x: button.x + 98,
                ..button
            },
        ]
    }

    fn move_by(&mut self, step: isize, size: (i32, i32)) {
        let count = (Self::rows(Self::bounds(size)).h / ROW).max(1) as usize;
        self.selected = self
            .selected
            .saturating_add_signed(step)
            .min(self.visible.len().saturating_sub(1));
        self.offset = self
            .offset
            .clamp(self.selected.saturating_sub(count - 1), self.selected);
    }

    fn draw(&self, frame: &mut Frame, pal: &scene::Palette) {
        let area = Self::bounds((frame.width, frame.height));
        frame.clip(Rect {
            x: 0,
            y: 0,
            w: frame.width,
            h: frame.height,
        });
        frame.frame(area, pal.panel, pal.border, pal.accent);
        let label = |frame: &mut Frame, y, text: &str, face| {
            paint::screen_text(
                frame,
                area.x + 8,
                area.y + y,
                text,
                face,
                area.w - 16,
                pal.text,
            );
        };
        label(frame, 8, "Device library", Face::Title);
        label(frame, 32, &format!("Search: {}", self.query), Face::Body);
        let rows = Self::rows(area);
        for (row, selected) in (self.offset..self.visible.len())
            .take((rows.h / ROW) as usize)
            .enumerate()
        {
            let entry = &self.entries[self.visible[selected]];
            let rect = Rect {
                y: rows.y + row as i32 * ROW,
                h: ROW - 1,
                ..rows
            };
            item(
                frame,
                pal,
                rect,
                &entry.definition.name,
                selected == self.selected,
            );
            let source = if entry.local {
                "LOCAL"
            } else if entry.bay.is_some() {
                "BAY"
            } else {
                ""
            };
            paint::screen_text(
                frame,
                rect.x + rect.w - 44,
                rect.y + 4,
                source,
                Face::Body,
                40,
                if selected == self.selected {
                    pal.canvas
                } else {
                    pal.muted
                },
            );
        }
        let detail = self.selected().map_or_else(
            || "No matching model".into(),
            |entry| format!("{} · {} ports", entry.key, entry.definition.sockets.len()),
        );
        label(frame, area.h - 53, &detail, Face::Body);
        label(frame, area.h - 25, &self.notice, Face::Body);
        let [place, cancel] = Self::buttons(area);
        item(
            frame,
            pal,
            place,
            "Place / Enter",
            self.selected().is_some(),
        );
        item(frame, pal, cancel, "Close / Esc", false);
    }
}

fn item(frame: &mut Frame, pal: &scene::Palette, rect: Rect, text: &str, active: bool) {
    frame.frame(
        rect,
        if active { pal.accent } else { pal.chrome },
        pal.border,
        pal.panel,
    );
    paint::screen_text(
        frame,
        rect.x + 6,
        rect.y + 4,
        text,
        Face::Body,
        rect.w - 12,
        if active { pal.canvas } else { pal.text },
    );
}

impl State {
    pub(super) fn open_library(&mut self) {
        self.context = None;
        self.matrix = None;
        self.library = Some(Library::new());
    }

    fn place_library_model(&mut self, size: (i32, i32)) {
        let Some(mut library) = self.library.take() else {
            return;
        };
        let Some(entry) = library.selected().cloned() else {
            self.library = Some(library);
            return;
        };
        if self.project.is_none() {
            self.new_document(size);
        }
        if !self.overview {
            self.toggle_overview(size.0, size.1);
        }
        let project = self
            .project
            .as_mut()
            .expect("library installs into a studio");
        let mut horizontal = true;
        let mut color = None;
        let result = if let Some(bay) = entry.bay {
            horizontal = bay.horizontal;
            color = bay.color;
            let mut config = bay.config;
            project.document.next_bay_alias().and_then(|(_, alias)| {
                config.alias = alias;
                project.document.install_bay_config(config)
            })
        } else {
            let name = model_library::next_instance_name(&project.document, &entry.definition.name);
            project.document.install(&entry.key, name, entry.definition)
        };
        match result {
            Ok(unit) => {
                studio::place_new(project, &mut self.cam, unit, horizontal, color);
                self.select_unit(unit, wirebay::selection_mode::SelectionMode::Replace);
                self.push_edit(Edit::Units {
                    units: vec![unit],
                    removed: None,
                    added: true,
                });
                self.status = "MODULE PLACED | CTRL Z UNDO".into();
            }
            Err(error) => {
                library.notice = error;
                self.library = Some(library);
            }
        }
    }

    pub(super) fn library_key(&mut self, sym: u32, ctrl: bool, size: (i32, i32)) -> bool {
        let Some(library) = &mut self.library else {
            return false;
        };
        match sym {
            0xff1b => self.library = None,
            0xff0d => self.place_library_model(size),
            0xff52 | 0xff54 => library.move_by(if sym == 0xff52 { -1 } else { 1 }, size),
            0xff08 => {
                library.query.pop();
                library.filter();
            }
            0x61 | 0x41 if ctrl => {
                library.query.clear();
                library.filter();
            }
            _ if !ctrl => {
                let cp = if sym >> 24 == 1 {
                    sym & 0x00ff_ffff
                } else if sym < 256 {
                    sym
                } else {
                    0
                };
                if let Some(ch) = char::from_u32(cp).filter(|c| !c.is_control()) {
                    if library.query.len() < 256 {
                        library.query.push(ch);
                        library.filter();
                    }
                }
            }
            _ => {}
        }
        true
    }

    pub(super) fn library_press(
        &mut self,
        point: (i32, i32),
        button: u8,
        size: (i32, i32),
    ) -> bool {
        let Some(library) = &mut self.library else {
            return false;
        };
        let area = Library::bounds(size);
        let [place, close] = Library::buttons(area);
        let rows = Library::rows(area);
        if button == 1 && place.contains(point) {
            self.place_library_model(size);
        } else if button == 1 && close.contains(point) {
            self.library = None;
        } else if button == 1 && rows.contains(point) {
            let row = (point.1 - rows.y) / ROW;
            let index = library.offset + row as usize;
            if index < library.visible.len() {
                library.selected = index;
            }
        } else if matches!(button, 4 | 5) {
            library.move_by(if button == 4 { -3 } else { 3 }, size);
        }
        true
    }

    pub(super) fn draw_library(&self, frame: &mut Frame, pal: &scene::Palette) {
        if let Some(library) = &self.library {
            library.draw(frame, pal);
        }
    }
}
