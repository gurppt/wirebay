use super::App;
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    instance::UnitId,
    layout::{Viewport, P},
};

pub struct BayDialog {
    pub rename: Option<UnitId>,
    pub input: String,
    pub replace: bool,
    pub error: String,
}

impl BayDialog {
    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 352);
        Viewport {
            x: (width - w) / 2,
            y: (height - 110) / 2,
            width: w,
            height: 110,
        }
    }

    pub fn button(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.right() - 115,
            y: bounds.bottom() - 30,
            width: 106,
            height: 22,
        }
    }
}

impl App {
    pub(super) fn open_bay_dialog(&mut self, rename: Option<UnitId>) {
        self.bay_dialog = Some(BayDialog {
            rename,
            input: rename.map_or("24", |id| self.doc.name(id)).into(),
            replace: true,
            error: String::new(),
        });
    }

    fn apply_bay_dialog(&mut self) {
        let Some(dialog) = &mut self.bay_dialog else {
            return;
        };
        let result = if let Some(unit) = dialog.rename {
            self.doc.rename(unit, &dialog.input).map(|()| (unit, false))
        } else {
            dialog
                .input
                .parse()
                .map_err(|_| "Choisir de 1 a 256 paires".to_string())
                .and_then(|pairs| self.doc.install_patchbay(pairs))
                .map(|unit| (unit, true))
        };
        match result {
            Ok((unit, added)) => {
                self.bay_dialog = None;
                if added {
                    self.place_unit(unit);
                } else {
                    self.focus(unit);
                }
            }
            Err(error) => dialog.error = error,
        }
    }

    pub(super) fn bay_key(&mut self, chord: Chord, sym: u32) {
        let Some(dialog) = &mut self.bay_dialog else {
            return;
        };
        match chord.key() {
            ESC => self.bay_dialog = None,
            ENTER => self.apply_bay_dialog(),
            0xff08 => {
                if std::mem::take(&mut dialog.replace) {
                    dialog.input.clear();
                } else {
                    dialog.input.pop();
                }
                dialog.error.clear();
            }
            0x61 if chord.modifiers() == CTRL => dialog.replace = true,
            _ if chord.modifiers() & !SHIFT == 0 => {
                if let Some(ch) =
                    character(sym).filter(|ch| dialog.rename.is_some() || ch.is_ascii_digit())
                {
                    if std::mem::take(&mut dialog.replace) {
                        dialog.input.clear();
                    }
                    if dialog.input.chars().count() < 48 {
                        dialog.input.push(ch);
                        dialog.error.clear();
                    }
                }
            }
            _ => (),
        }
    }

    pub(super) fn bay_press(&mut self, button: u8, at: P) {
        if button != 1 {
            return;
        }
        let bounds = BayDialog::bounds(self.width, self.height);
        if BayDialog::button(bounds).contains(at) {
            self.apply_bay_dialog();
        } else if !bounds.contains(at)
            || (at.x >= f64::from(bounds.right() - 68) && at.y < f64::from(bounds.y + 24))
        {
            self.bay_dialog = None;
        }
    }
}
