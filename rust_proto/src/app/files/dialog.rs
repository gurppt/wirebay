use super::{CheckedPath, Path, PathBuf, WriteKind};
use crate::{
    paint::{self, Face, Frame, Rect},
    scene::Palette,
};
use wirebay::file_browser::Browser;

pub(super) enum Intent {
    Stay,
    Cancel,
    Save,
    Discard,
    Open(PathBuf),
    Write(PathBuf, WriteKind),
    Replace,
}

pub(super) enum Dialog {
    Browse(Box<FilePicker>),
    Leave,
    Replace(CheckedPath, WriteKind),
}

pub(super) struct FilePicker {
    write: Option<WriteKind>,
    browser: Browser,
    input: String,
    typing: bool,
    select_all: bool,
    notice: String,
}

impl Dialog {
    pub fn browser(write: Option<WriteKind>, path: Option<&Path>) -> Result<Self, String> {
        let save = write.is_some();
        let current = std::env::current_dir().map_err(|error| error.to_string())?;
        let browser = Browser::open(
            path.and_then(Path::parent)
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(&current),
        )?;
        let input = if save {
            path.and_then(Path::file_name).map_or_else(
                || "studio.wirebay.json".into(),
                |name| name.to_string_lossy().into_owned(),
            )
        } else {
            String::new()
        };
        Ok(Self::Browse(Box::new(FilePicker {
            write,
            browser,
            input,
            typing: save,
            select_all: save,
            notice: String::new(),
        })))
    }

    pub fn notice(&mut self, message: String) {
        if let Self::Browse(picker) = self {
            picker.notice = message;
        }
    }

    fn bounds(&self, (w, h): (i32, i32)) -> Rect {
        let w_panel = (w - 24).clamp(1, 620);
        let height = match self {
            Self::Browse(_) => (h - 20).clamp(100, 89 + Browser::ROW * Browser::ROWS as i32),
            _ => 106,
        };
        Rect {
            x: (w - w_panel) / 2,
            y: (h - height) / 2,
            w: w_panel,
            h: height,
        }
    }

    pub fn key(&mut self, sym: u32, ctrl: bool) -> Intent {
        if sym == 0xff1b {
            return Intent::Cancel;
        }
        match self {
            Self::Leave => match sym {
                0xff0d | 0x73 | 0x53 => Intent::Save,
                0x64 | 0x44 => Intent::Discard,
                _ => Intent::Stay,
            },
            Self::Replace(..) if sym == 0xff0d => Intent::Replace,
            Self::Replace(..) => Intent::Stay,
            Self::Browse(picker) => picker.key(sym, ctrl),
        }
    }

    pub fn press(&mut self, point: (i32, i32), button: u8, size: (i32, i32)) -> Intent {
        let rect = self.bounds(size);
        let [first, second, third] = buttons(rect);
        match self {
            Self::Browse(picker) => {
                if matches!(button, 4 | 5) {
                    picker.browser.select(if button == 4 { -3 } else { 3 });
                    return Intent::Stay;
                }
                if button != 1 {
                    return Intent::Stay;
                }
                if third.contains(point) {
                    return Intent::Cancel;
                }
                if first.contains(point) {
                    return picker.submit();
                }
                if second.contains(point) {
                    return picker.choose();
                }
                if field(rect).contains(point) {
                    picker.typing = true;
                    return Intent::Stay;
                }
                if rows(rect).contains(point) {
                    let index =
                        picker.browser.offset + ((point.1 - rows(rect).y) / Browser::ROW) as usize;
                    if index < picker.browser.entries.len() {
                        picker.browser.selected = index;
                        if picker.write.is_some() {
                            picker.typing = false;
                            if !picker.browser.entries[index].1 {
                                picker.input = picker.browser.label(index);
                                picker.typing = true;
                            }
                        } else {
                            picker.input.clear();
                        }
                    }
                }
                Intent::Stay
            }
            Self::Leave if button == 1 => {
                if first.contains(point) {
                    Intent::Save
                } else if second.contains(point) {
                    Intent::Discard
                } else if third.contains(point) {
                    Intent::Cancel
                } else {
                    Intent::Stay
                }
            }
            Self::Replace(..) if button == 1 => {
                if first.contains(point) {
                    Intent::Replace
                } else if third.contains(point) {
                    Intent::Cancel
                } else {
                    Intent::Stay
                }
            }
            _ => Intent::Stay,
        }
    }

    pub fn draw(&self, f: &mut Frame, pal: &Palette) {
        let rect = self.bounds((f.width, f.height));
        f.clip(Rect {
            x: 0,
            y: 0,
            w: f.width,
            h: f.height,
        });
        f.frame(rect, pal.panel, pal.border, pal.accent);
        let [first, second, third] = buttons(rect);
        button(f, pal, third, "Cancel / Esc", false);
        match self {
            Self::Leave => {
                text(f, pal, rect, 9, "Unsaved studio changes", Face::Title);
                text(
                    f,
                    pal,
                    rect,
                    34,
                    "Save before leaving this studio?",
                    Face::Body,
                );
                button(f, pal, first, "Save / Enter", true);
                button(f, pal, second, "Discard / D", false);
            }
            Self::Replace(file, _) => {
                text(f, pal, rect, 9, "Replace existing file?", Face::Title);
                text(f, pal, rect, 34, &file.path.to_string_lossy(), Face::Body);
                button(f, pal, first, "Replace / Enter", true);
            }
            Self::Browse(picker) => {
                text(
                    f,
                    pal,
                    rect,
                    7,
                    match picker.write {
                        Some(WriteKind::Studio) => "Save studio as",
                        Some(WriteKind::Export(export)) => export.title(),
                        None => "Open studio",
                    },
                    Face::Title,
                );
                let directory = if picker.notice.is_empty() {
                    picker.browser.directory.to_string_lossy()
                } else {
                    (&picker.notice).into()
                };
                text(f, pal, rect, 24, &directory, Face::Body);
                let input = field(rect);
                button(f, pal, input, &picker.input, picker.typing);
                let list = rows(rect);
                for (i, index) in (picker.browser.offset..picker.browser.entries.len())
                    .take((list.h / Browser::ROW) as usize)
                    .enumerate()
                {
                    let row = Rect {
                        y: list.y + i as i32 * Browser::ROW,
                        h: Browser::ROW,
                        ..list
                    };
                    button(
                        f,
                        pal,
                        row,
                        &picker.browser.label(index),
                        picker.browser.selected == index && !picker.typing,
                    );
                }
                button(
                    f,
                    pal,
                    first,
                    match picker.write {
                        Some(WriteKind::Studio) => "Save / Enter",
                        Some(WriteKind::Export(_)) => "Export / Enter",
                        None => "Open / Enter",
                    },
                    true,
                );
                button(f, pal, second, "Browse selection", false);
            }
        }
    }
}

impl FilePicker {
    fn key(&mut self, sym: u32, ctrl: bool) -> Intent {
        match sym {
            0xff0d => self.submit(),
            0xff09 => {
                self.typing = !self.typing;
                Intent::Stay
            }
            0xff52 | 0xff54 => {
                self.typing = false;
                self.browser.select(if sym == 0xff52 { -1 } else { 1 });
                Intent::Stay
            }
            0x61 | 0x41 if ctrl => {
                self.typing = true;
                self.select_all = true;
                Intent::Stay
            }
            0xff08 if self.typing => {
                if std::mem::take(&mut self.select_all) {
                    self.input.clear();
                } else {
                    self.input.pop();
                }
                Intent::Stay
            }
            _ => {
                if !ctrl {
                    let cp = if sym >> 24 == 1 {
                        sym & 0x00ff_ffff
                    } else if sym < 256 {
                        sym
                    } else {
                        0
                    };
                    if let Some(ch) = char::from_u32(cp).filter(|c| !c.is_control()) {
                        self.typing = true;
                        if std::mem::take(&mut self.select_all) {
                            self.input.clear();
                        }
                        if self.input.len() < 4096 {
                            self.input.push(ch);
                        }
                    }
                }
                Intent::Stay
            }
        }
    }

    fn submit(&mut self) -> Intent {
        if !self.typing || self.input.is_empty() {
            return self.choose();
        }
        let path = self.browser.directory.join(Path::new(&self.input));
        self.path(path)
    }

    fn choose(&mut self) -> Intent {
        let Some((path, _)) = self.browser.entries.get(self.browser.selected) else {
            return Intent::Stay;
        };
        self.path(path.clone())
    }

    fn path(&mut self, path: PathBuf) -> Intent {
        if path.is_dir() {
            match Browser::open(&path) {
                Ok(browser) => {
                    self.browser = browser;
                    if self.write.is_none() {
                        self.input.clear();
                    }
                    self.notice.clear();
                }
                Err(error) => self.notice = error,
            }
            Intent::Stay
        } else if let Some(kind) = self.write {
            Intent::Write(path, kind)
        } else {
            Intent::Open(path)
        }
    }
}

fn field(rect: Rect) -> Rect {
    Rect {
        x: rect.x + 8,
        y: rect.y + 42,
        w: rect.w - 16,
        h: 20,
    }
}

fn rows(rect: Rect) -> Rect {
    Rect {
        y: rect.y + 64,
        h: rect.h - 89,
        ..field(rect)
    }
}

fn buttons(rect: Rect) -> [Rect; 3] {
    let w = (rect.w - 32) / 3;
    std::array::from_fn(|i| Rect {
        x: rect.x + 8 + i as i32 * (w + 8),
        y: rect.y + rect.h - 23,
        w,
        h: 19,
    })
}

fn text(f: &mut Frame, pal: &Palette, rect: Rect, offset: i32, label: &str, face: Face) {
    paint::screen_text(
        f,
        rect.x + 8,
        rect.y + offset,
        label,
        face,
        rect.w - 16,
        pal.text,
    );
}

pub(in crate::app) fn button(f: &mut Frame, pal: &Palette, rect: Rect, label: &str, active: bool) {
    f.frame(
        rect,
        if active { pal.accent } else { pal.chrome },
        pal.border,
        pal.panel,
    );
    paint::screen_text(
        f,
        rect.x + 5,
        rect.y + 3,
        label,
        Face::Body,
        rect.w - 10,
        if active { pal.canvas } else { pal.text },
    );
}
