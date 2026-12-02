use super::{App, Hit, View};
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    document::End,
    layout::{Viewport, P},
};

pub struct ConnectTo {
    pub from: End,
    pub input: String,
    pub replace_text: bool,
}

impl ConnectTo {
    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 494);
        Viewport {
            x: (width - w) / 2,
            y: (height - 124) / 2,
            width: w,
            height: 124,
        }
    }

    pub fn validate(&self, a: &App) -> Result<End, &'static str> {
        let end = a
            .doc
            .resolve_patch_address(&self.input, self.from.is_front())?;
        a.doc.validate_drop(&self.from, &end)?;
        Ok(end)
    }

    pub fn button(b: Viewport) -> Viewport {
        Viewport {
            x: b.right() - 112,
            y: b.bottom() - 27,
            width: 104,
            height: 21,
        }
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
        let Some(end) = self.connection_source().cloned() else {
            return;
        };
        self.connect_to = Some(ConnectTo {
            from: end,
            input: self.last_address.clone(),
            replace_text: true,
        });
    }

    fn apply_address(&mut self) {
        let Some(dialog) = &self.connect_to else {
            return;
        };
        let Ok(to) = dialog.validate(self) else {
            return;
        };
        let address = dialog.input.clone();
        let from = dialog.from.clone();
        if self.commit_drop(&from, to).is_ok() {
            self.last_address = address.trim().to_owned();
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
                    dialog.input.clear();
                } else {
                    dialog.input.pop();
                }
                dialog.replace_text = false;
            }
            0x61 if chord.modifiers() == CTRL => dialog.replace_text = true,
            _ if chord.modifiers() & !SHIFT == 0 => {
                if let Some(ch) = character(sym)
                    .filter(|_| dialog.replace_text || dialog.input.chars().count() < 60)
                {
                    if std::mem::take(&mut dialog.replace_text) {
                        dialog.input.clear();
                    }
                    dialog.input.push(ch);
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
        }
    }
}
