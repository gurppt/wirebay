use super::{App, Hit, Selection, View};
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    document::End,
    layout::{Viewport, P},
};

pub struct ConnectTo {
    pub sources: Vec<End>,
    pub input: String,
    pub replace_text: bool,
    pub cursor: usize,
}

impl ConnectTo {
    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 620);
        Viewport {
            x: (width - w) / 2,
            y: (height - 150) / 2,
            width: w,
            height: 150,
        }
    }

    pub fn destinations(&self, a: &App) -> Result<Vec<End>, &'static str> {
        a.doc
            .resolve_patch_range(&self.input, self.sources[0].is_front())
    }

    pub fn validate(&self, a: &App, dest: &[End]) -> Result<(), &'static str> {
        match (self.sources.as_slice(), dest) {
            ([from], [to]) => a.doc.validate_drop(from, to),
            (src, dest) => a.doc.validate_ordered_connections(src, dest),
        }
    }

    pub fn text_window(&self, cells: usize) -> (&str, usize) {
        let cursor = self.input[..self.cursor].chars().count();
        let hidden = cursor.saturating_sub(cells.saturating_sub(1));
        let start = self
            .input
            .char_indices()
            .nth(hidden)
            .map_or(self.input.len(), |(i, _)| i);
        (&self.input[start..], cursor - hidden)
    }

    pub fn button(b: Viewport) -> Viewport {
        Viewport {
            x: b.right() - 112,
            y: b.bottom() - 27,
            width: 104,
            height: 21,
        }
    }

    fn clear_selection(&mut self) {
        if std::mem::take(&mut self.replace_text) {
            self.input.clear();
            self.cursor = 0;
        }
    }

    fn left_of_cursor(&self) -> usize {
        self.input[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(pos, _)| pos)
    }
}

impl App {
    pub(super) fn connection_source(&self) -> Option<&End> {
        let end = match &self.hover {
            Some(Hit::Pin(end)) => Some(end),
            _ => self.port_context.as_ref().or(self.pending.as_ref()),
        }?;
        (end.is_front() == (self.view == View::Front)).then_some(end)
    }

    pub(super) fn open_connect_to(&mut self) {
        let sources = match &self.sel {
            Selection::Ports(ends) if !ends.is_empty() => ends.clone(),
            _ => self.connection_source().cloned().into_iter().collect(),
        };
        if sources.is_empty() {
            return;
        }
        self.connect_to = Some(ConnectTo {
            sources,
            cursor: self.last_address.len(),
            input: self.last_address.clone(),
            replace_text: true,
        });
    }

    fn apply_address(&mut self) {
        let Some(dialog) = &self.connect_to else {
            return;
        };
        let Ok(dest) = dialog.destinations(self) else {
            return;
        };
        if dialog.validate(self, &dest).is_err() {
            return;
        }
        let address = dialog.input.trim().to_owned();
        let first = dest.first().and_then(|end| self.doc.patch_address(end));
        let src = dialog.sources.clone();
        let result = if src.len() == 1 {
            self.commit_drop(&src[0], dest.into_iter().next().unwrap())
        } else {
            self.doc
                .connect_ordered(&src, &dest)
                .map(|ids| self.connected_batch(ids))
        };
        if result.is_ok() {
            if let Some(first) = first {
                self.status.push_str(&format!(" / Destination {first}"));
            }
            self.last_address = address;
            self.connect_to = None;
        }
    }

    pub(super) fn connect_key(&mut self, chord: Chord, sym: u32) {
        let Some(dialog) = &mut self.connect_to else {
            return;
        };
        match chord.key() {
            ESC => self.connect_to = None,
            ENTER => self.apply_address(),
            0xff08 => {
                if dialog.replace_text {
                    dialog.clear_selection();
                } else {
                    let before = dialog.left_of_cursor();
                    dialog.input.replace_range(before..dialog.cursor, "");
                    dialog.cursor = before;
                }
            }
            0xff51 | 0xff53 | 0xff50 | 0xff57 => {
                let key = chord.key();
                let next = match key {
                    0xff51 => dialog.left_of_cursor(),
                    0xff53 => {
                        dialog.cursor
                            + dialog.input[dialog.cursor..]
                                .chars()
                                .next()
                                .map_or(0, char::len_utf8)
                    }
                    0xff50 => 0,
                    _ => dialog.input.len(),
                };
                dialog.cursor = next;
                dialog.replace_text = false;
            }
            0xffff => {
                if dialog.replace_text {
                    dialog.clear_selection();
                } else if dialog.cursor < dialog.input.len() {
                    dialog.input.remove(dialog.cursor);
                }
            }
            0x61 if chord.modifiers() == CTRL => dialog.replace_text = true,
            _ if chord.modifiers() & !SHIFT == 0 => {
                if let Some(ch) =
                    character(sym).filter(|_| dialog.replace_text || dialog.input.len() < 2048)
                {
                    dialog.clear_selection();
                    dialog.input.insert(dialog.cursor, ch);
                    dialog.cursor += ch.len_utf8();
                }
            }
            _ => (),
        }
    }

    pub(super) fn connect_press(&mut self, button: u8, screen: P) {
        if button != 1 {
            return;
        }
        let bbox = ConnectTo::bounds(self.width, self.height);
        if !bbox.contains(screen)
            || screen.y < f64::from(bbox.y + 24) && screen.x >= f64::from(bbox.right() - 70)
        {
            self.connect_to = None;
        } else if ConnectTo::button(bbox).contains(screen) {
            self.apply_address();
        } else if (bbox.y + 31..bbox.y + 54).contains(&(screen.y as i32)) {
            let dialog = self.connect_to.as_mut().unwrap();
            let (window, _) = dialog.text_window(((bbox.width - 26).max(6) / 6) as usize);
            let start = dialog.input.len() - window.len();
            let visible = ((screen.x as i32 - bbox.x - 13 + 3).max(0) / 6) as usize;
            dialog.cursor = start
                + window
                    .char_indices()
                    .nth(visible)
                    .map_or(window.len(), |(i, _)| i);
            dialog.replace_text = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        commands::Command,
        document::{Definition, Document, Role},
    };

    #[test]
    fn address_batches_are_ordered_and_undo_together_after_full_validation() {
        let mut doc = Document::empty();
        let first = doc.install_patchbay(24).unwrap();
        doc.install_patchbay(24).unwrap();
        let third = doc.install_patchbay(24).unwrap();
        let mut definition = Definition::new("Source de test");
        definition
            .add_series("OUT", 8, Role::Output, "TRS")
            .unwrap();
        let device = doc.install("test", "Pistes".into(), definition).unwrap();
        let sources: Vec<_> = (1..=8)
            .map(|i| End::new(device, format!("user-{i}")))
            .collect();
        let busy = doc
            .connect(End::new(first, "rear-top-2"), End::new(third, "rear-top-2"))
            .unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.sel = Selection::Ports(sources.clone());
        app.execute(Command::ConnectTo);
        for invalid in [
            "PB03_T01-06,PB02_B23-24",
            "PB03_T01-05,PB02_B23-24",
            "PB03_T01-06,PB02_B23-25",
        ] {
            app.connect_to.as_mut().unwrap().input = invalid.into();
            app.apply_address();
            assert!(app.connect_to.is_some());
            assert_eq!(app.doc.cables.len(), 1);
        }
        app.doc.cables.remove(&busy);
        app.update_rear_links();
        app.connect_to.as_mut().unwrap().input = "PB03_T06-01,PB02_B24-23".into();
        app.apply_address();
        assert!(app.connect_to.is_none());
        let targets = app
            .doc
            .resolve_patch_range("PB03_T06-01,PB02_B24-23", false)
            .unwrap();
        for ((_, cable), (source, target)) in
            app.doc.cables.iter().zip(sources.iter().zip(&targets))
        {
            assert_eq!((&cable.a, &cable.b), (source, target));
        }
        app.undo(false);
        assert!(app.doc.cables.is_empty());
        app.undo(true);
        assert_eq!(app.doc.cables.len(), 8);
    }
}
