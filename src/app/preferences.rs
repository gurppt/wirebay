use super::App;
use crate::{
    commands::{character, config_directory, Chord, CTRL, ENTER, ESC, SHIFT},
    layout::{Viewport, P},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEVICE_COLORS: [u32; 10] = [
    0x8dd3c1, 0xffbc66, 0x9ebde3, 0xc6abcd, 0x9acb8c, 0xe47b78, 0xe49b63, 0x79c7d3, 0xd58bad,
    0xd7c486,
];
pub const CABLE_COLORS: [u32; 4] = [0x8dd3c1, 0xc6abcd, 0x9ebde3, 0xffbc66];
pub const LABEL_SLOTS: [u32; 4] = [0x8dd3c1, 0xffbc66, 0xc6abcd, 0x9ebde3];
pub const INTERACTION_COLORS: [u32; 5] = [0xffe26f, 0x66e8f4, 0xbeff95, 0xf5aee9, 0xf96562];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub lengths: Vec<u32>,
    pub effects: bool,
    pub devices: [u32; 10],
    pub cables: [u32; 4],
    pub labels: [u32; 4],
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            lengths: vec![1500, 3000, 6000],
            effects: true,
            devices: DEVICE_COLORS,
            cables: CABLE_COLORS,
            labels: LABEL_SLOTS,
        }
    }
}

impl Preferences {
    fn path() -> Result<PathBuf, String> {
        config_directory()
            .map(|dir| dir.join("preferences.json"))
            .ok_or("Dossier de préférences absent".into())
    }

    fn validate(&self) -> Result<(), String> {
        if self.lengths.len() > 6 || self.lengths.contains(&0) {
            return Err("Indiquer au maximum six longueurs positives en mm".into());
        }
        if self
            .devices
            .iter()
            .chain(&self.cables)
            .chain(&self.labels)
            .any(|color| *color > 0xffffff || INTERACTION_COLORS.contains(color))
        {
            return Err(
                "Utiliser des couleurs RGB et laisser les accents d’interaction réservés".into(),
            );
        }
        Ok(())
    }

    fn save(&self) -> Result<(), String> {
        self.validate()?;
        let path = Self::path()?;
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|error| error.to_string())?;
        let data = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        wirebay::document::project::atomic_write(&path, &data, true)
            .map_err(|error| error.to_string())
    }
}

pub struct PreferencesDialog {
    pub draft: Preferences,
    pub lengths: String,
    pub field: usize,
    pub slot: usize,
    pub hex: String,
    pub error: String,
    replace: bool,
}

impl PreferencesDialog {
    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 500);
        Viewport {
            x: (width - w) / 2,
            y: (height - 267) / 2,
            width: w,
            height: 267,
        }
    }

    fn set_slot(&mut self, field: usize, slot: usize) {
        self.field = field;
        self.slot = slot;
        self.hex = format!("{:06X}", self.colors()[slot]);
        self.replace = true;
    }

    pub fn colors(&self) -> &[u32] {
        match self.field {
            2 => &self.draft.cables,
            3 => &self.draft.labels,
            _ => &self.draft.devices,
        }
    }

    fn apply_hex(&mut self, ch: Option<char>) {
        if std::mem::take(&mut self.replace) {
            self.hex.clear();
        }
        if let Some(ch) = ch {
            if self.hex.len() < 6 {
                self.hex.push(ch.to_ascii_uppercase());
            }
        } else {
            self.hex.pop();
        }
        if self.hex.len() == 6 {
            if let Ok(rgb) = u32::from_str_radix(&self.hex, 16) {
                let slot = self.slot;
                match self.field {
                    2 => self.draft.cables[slot] = rgb,
                    3 => self.draft.labels[slot] = rgb,
                    _ => self.draft.devices[slot] = rgb,
                }
            }
        }
    }
}

impl App {
    pub(crate) fn load_preferences(&mut self) {
        let Ok(path) = Preferences::path() else {
            return;
        };
        match std::fs::read(path) {
            Ok(data) => match serde_json::from_slice::<Preferences>(&data)
                .map_err(|error| error.to_string())
                .and_then(|prefs| {
                    prefs.validate()?;
                    Ok(prefs)
                }) {
                Ok(prefs) => self.preferences = prefs,
                Err(error) => self.status = format!("Préférences par défaut / {error}"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => self.status = format!("Préférences par défaut / {error}"),
        }
    }

    pub(super) fn open_preferences(&mut self) {
        let draft = self.preferences.clone();
        let lengths = draft
            .lengths
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        self.preferences_dialog = Some(PreferencesDialog {
            draft,
            lengths,
            error: String::new(),
            hex: String::new(),
            field: 0,
            slot: 0,
            replace: true,
        });
    }

    fn apply_preferences(&mut self) {
        let d = self.preferences_dialog.as_mut().unwrap();
        if d.field != 0 && d.hex.len() != 6 {
            d.error = "Une couleur contient six chiffres hexadécimaux".into();
            return;
        }
        let lengths: Result<Vec<u32>, _> = d
            .lengths
            .split(|ch: char| ch == ',' || ch.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(str::parse)
            .collect();
        let Ok(lengths) = lengths else {
            d.error = "Longueurs entières en millimètres".into();
            return;
        };
        d.draft.lengths = lengths;
        match d.draft.save() {
            Ok(()) => self.preferences = self.preferences_dialog.take().unwrap().draft,
            Err(error) => d.error = error,
        }
    }

    pub(super) fn preferences_key(&mut self, chord: Chord, sym: u32) {
        let d = self.preferences_dialog.as_mut().unwrap();
        match chord.key() {
            ESC => self.preferences_dialog = None,
            ENTER => self.apply_preferences(),
            0xff09 => {
                let field = (d.field + if chord.modifiers() & SHIFT != 0 { 3 } else { 1 }) % 4;
                if field == 0 {
                    d.field = 0;
                    d.replace = true;
                } else {
                    d.set_slot(field, 0);
                }
            }
            0xff51 | 0xff53 if d.field != 0 => {
                let len = d.colors().len();
                let delta = if chord.key() == 0xff51 { len - 1 } else { 1 };
                d.set_slot(d.field, (d.slot + delta) % len);
            }
            0x61 if chord.modifiers() == CTRL => d.replace = true,
            key if chord.modifiers() & !SHIFT == 0 => {
                let ch = character(sym);
                if d.field == 0 {
                    if key == 0xff08
                        || ch.is_some_and(|c| c.is_ascii_digit() || c == ',' || c == ' ')
                    {
                        if std::mem::take(&mut d.replace) {
                            d.lengths.clear();
                        }
                        if key == 0xff08 {
                            d.lengths.pop();
                        } else if d.lengths.len() < 80 {
                            d.lengths.push(ch.unwrap());
                        }
                    }
                } else if key == 0xff08 || ch.is_some_and(|c| c.is_ascii_hexdigit()) {
                    d.apply_hex(if key == 0xff08 { None } else { ch });
                }
            }
            _ => (),
        }
    }

    pub(super) fn preferences_press(&mut self, button: u8, at: P) {
        if button != 1 {
            return;
        }
        let b = PreferencesDialog::bounds(self.width, self.height);
        let x = at.x as i32 - b.x;
        let y = at.y as i32 - b.y;
        let d = self.preferences_dialog.as_mut().unwrap();
        match (x, y) {
            _ if !b.contains(at) => self.preferences_dialog = None,
            (8.., 35..58) => {
                d.field = 0;
                d.replace = true;
            }
            (8.., 61..82) => d.draft.effects = !d.draft.effects,
            (110.., 90..=169) => {
                let field = 1 + ((y - 90) / 28) as usize;
                let slot = ((x - 110) / 26) as usize;
                let len = if field == 1 { 10 } else { 4 };
                if slot < len {
                    d.set_slot(field, slot);
                }
            }
            (8..118, 232..257) => self.preferences_dialog = None,
            (125..245, 232..257) => {
                d.draft = Preferences::default();
                d.lengths = "1500, 3000, 6000".into();
                d.set_slot(1, 0);
            }
            (_, 232..257) if x >= b.width - 110 => self.apply_preferences(),
            _ => (),
        }
    }
}
