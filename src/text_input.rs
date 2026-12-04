//! Shared bitmap fields keep byte offsets on UTF-8 character boundaries.
use crate::commands::{character, Chord, CTRL, ENTER, SHIFT};
use std::ops::Range;

pub(crate) const CELL: i32 = 6;
pub(crate) const LINE: i32 = 14;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextField {
    Studio(usize),
    File(bool),
    Preference(usize),
    Address,
    Catalog,
    Matrix,
    Shortcut,
    Cable(crate::cable_props::Property),
    Stock(usize),
    Editor,
    Label(usize),
    PathName,
    PresetName,
    FrameName,
    ParcSearch,
    Patchbay,
    Multipair(usize),
}

#[derive(Debug)]
pub(crate) struct TextInput {
    pub value: String,
    cursor: usize,
    anchor: usize,
    limit: usize,
    multiline: bool,
}

impl TextInput {
    pub fn new(value: String, limit: usize, multiline: bool) -> Self {
        let cursor = value.len();
        Self {
            value,
            cursor,
            anchor: cursor,
            limit,
            multiline,
        }
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.value.len();
    }

    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    pub fn insert(&mut self, text: &str) {
        let range = self.selection();
        let limit = self
            .limit
            .saturating_sub(self.value.chars().count() - self.value[range.clone()].chars().count());
        let text: String = text
            .chars()
            .filter(|&ch| !ch.is_control() || self.multiline && ch == '\n')
            .take(limit)
            .collect();
        self.value.replace_range(range.clone(), &text);
        self.move_to(range.start + text.len(), false);
    }

    fn move_to(&mut self, cursor: usize, extend: bool) {
        self.cursor = cursor;
        if !extend {
            self.anchor = cursor;
        }
    }

    fn previous(&self) -> usize {
        self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(at, _)| at)
    }

    fn next(&self) -> usize {
        self.cursor
            + self.value[self.cursor..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    pub fn key(&mut self, chord: Chord, sym: u32) -> bool {
        let extend = chord.modifiers() & SHIFT != 0;
        let range = self.selection();
        match (chord.key(), chord.modifiers() & !SHIFT) {
            (0x61, CTRL) => self.select_all(),
            (0xff51, 0) => {
                let to = if !extend && !range.is_empty() {
                    range.start
                } else {
                    self.previous()
                };
                self.move_to(to, extend);
            }
            (0xff53, 0) => {
                let to = if !extend && !range.is_empty() {
                    range.end
                } else {
                    self.next()
                };
                self.move_to(to, extend);
            }
            (0xff50, 0) => {
                let from = self.value[..self.cursor].rfind('\n').map_or(0, |at| at + 1);
                self.move_to(from, extend);
            }
            (0xff57, 0) => {
                let end = self.value[self.cursor..]
                    .find('\n')
                    .map_or(self.value.len(), |at| self.cursor + at);
                self.move_to(end, extend);
            }
            (0xff50, CTRL) => self.move_to(0, extend),
            (0xff57, CTRL) => self.move_to(self.value.len(), extend),
            (0xff08 | 0xffff, 0) => {
                if range.is_empty() {
                    self.anchor = if chord.key() == 0xff08 {
                        self.previous()
                    } else {
                        self.next()
                    };
                }
                self.insert("");
            }
            (ENTER, 0) if self.multiline => self.insert("\n"),
            (_, 0) => {
                let Some(ch) = character(sym) else {
                    return false;
                };
                self.insert(ch.encode_utf8(&mut [0; 4]));
            }
            _ => return false,
        }
        true
    }

    pub fn visible_rows(&self, columns: usize, height: usize) -> Vec<Range<usize>> {
        let columns = columns.max(1);
        let height = height.max(1);
        if !self.multiline {
            let from = self.value[..self.cursor]
                .char_indices()
                .rev()
                .nth(columns.saturating_sub(2))
                .filter(|_| self.value[..self.cursor].chars().count() >= columns)
                .map_or(0, |(at, _)| at);
            let end = self.value[from..]
                .char_indices()
                .nth(columns)
                .map_or(self.value.len(), |(at, _)| from + at);
            return std::iter::once(from..end).collect();
        }
        let mut rows = Vec::new();
        let mut start = 0;
        let mut col = 0;
        for (byte, ch) in self.value.char_indices() {
            if ch == '\n' {
                rows.push(start..byte);
                start = byte + 1;
                col = 0;
            } else {
                if col == columns {
                    rows.push(start..byte);
                    start = byte;
                    col = 0;
                }
                col += 1;
            }
        }
        rows.push(start..self.value.len());
        let active = rows
            .partition_point(|row| row.start <= self.cursor)
            .saturating_sub(1);
        let from = (active + 1).saturating_sub(height);
        rows.into_iter().skip(from).take(height).collect()
    }

    pub fn click(&mut self, columns: usize, height: usize, row: usize, col: usize, extend: bool) {
        let rows = self.visible_rows(columns, height);
        let range = &rows[row.min(rows.len() - 1)];
        let offset = self.value[range.clone()]
            .char_indices()
            .nth(col)
            .map_or(range.end, |(at, _)| range.start + at);
        self.move_to(offset, extend);
    }

    pub fn vertical(&mut self, columns: usize, down: bool, extend: bool) {
        let rows = self.visible_rows(columns, usize::MAX);
        let current = rows
            .partition_point(|row| row.start <= self.cursor)
            .saturating_sub(1);
        let col = self.value[rows[current].start..self.cursor].chars().count();
        let row = if down {
            current + 1
        } else {
            current.saturating_sub(1)
        };
        self.click(columns, usize::MAX, row, col, extend);
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }
}

impl Default for TextInput {
    fn default() -> Self {
        Self::new(String::new(), 96, false)
    }
}

impl From<String> for TextInput {
    fn from(value: String) -> Self {
        Self::new(value, 4096, false)
    }
}

impl From<&str> for TextInput {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

#[test]
fn edits_and_selects_unicode_at_the_caret() {
    let mut field = TextInput::new("été scène".into(), 64, false);
    field.click(20, 1, 0, 3, false);
    field.insert("!");
    assert_eq!(field.value, "été! scène");
    field.key(Chord::new(0xff51, SHIFT), 0);
    assert_eq!(&field.value[field.selection()], "!");
    field.insert(" Ω");
    assert_eq!(field.value, "été Ω scène");
    field.key(Chord::new(0xff50, 0), 0);
    field.key(Chord::new(0xffff, 0), 0);
    assert_eq!(field.value, "té Ω scène");
    field.select_all();
    field.insert("ABC\n123");
    assert_eq!(field.value, "ABC123");
}
