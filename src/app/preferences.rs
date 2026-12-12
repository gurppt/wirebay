use super::App;
use crate::{
    commands::{config_directory, Chord, ENTER, ESC, SHIFT},
    layout::{Viewport, P},
    text_input::{TextField, TextInput},
    theme::{CABLE_COLORS, DEVICE_COLORS},
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use wirebay::document::inventory::{metres_value, parse_metres};

pub use crate::theme::INTERACTION_COLORS;

const LEGACY_DEVICE_COLORS: [u32; 10] = [
    0x8dd3c1, 0xffbc66, 0x9ebde3, 0xc6abcd, 0x9acb8c, 0xe47b78, 0xe49b63, 0x79c7d3, 0xd58bad,
    0xd7c486,
];

// Existing sticker palette references depend on these defaults.
pub const LABEL_SLOTS: [u32; 4] = [0x8dd3c1, 0xffbc66, 0xc6abcd, 0x9ebde3];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub lengths: Vec<u32>,
    pub effects: bool,
    pub language: String,
    pub check_updates: bool,
    pub matrix_density: u8,
    pub matrix_label_width: i32,
    pub devices: [u32; 10],
    /// Captured once, before the editable defaults can change.
    #[serde(default)]
    legacy_devices: Option<[u32; 10]>,
    #[serde(rename = "cables", skip_serializing)]
    _legacy_cables: [u32; 4],
    pub labels: [u32; 4],
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            lengths: vec![500, 1500, 3000, 6000],
            effects: true,
            language: "fr".into(),
            check_updates: false,
            matrix_density: 1,
            matrix_label_width: 156,
            devices: DEVICE_COLORS,
            legacy_devices: Some(LEGACY_DEVICE_COLORS),
            _legacy_cables: CABLE_COLORS,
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

    fn decode(data: &[u8]) -> Result<Self, String> {
        let mut prefs: Self = serde_json::from_slice(data).map_err(|error| error.to_string())?;
        if prefs.legacy_devices.is_none() {
            #[derive(Deserialize)]
            struct OldPalette {
                devices: Option<[u32; 10]>,
            }
            let old: OldPalette =
                serde_json::from_slice(data).map_err(|error| error.to_string())?;
            prefs.legacy_devices = Some(old.devices.unwrap_or(LEGACY_DEVICE_COLORS));
            if old.devices == Some(LEGACY_DEVICE_COLORS) {
                prefs.devices = DEVICE_COLORS;
            }
        }
        prefs.validate()?;
        Ok(prefs)
    }

    pub(super) fn historical_device_palette() -> [u32; 10] {
        Self::path()
            .ok()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|data| Self::decode(&data).ok())
            .and_then(|prefs| prefs.legacy_devices)
            .unwrap_or(LEGACY_DEVICE_COLORS)
    }

    fn validate(&self) -> Result<(), String> {
        if self.lengths.len() > 6 || self.lengths.contains(&0) {
            return Err("Indiquer au maximum six longueurs positives".into());
        }
        if self
            .devices
            .iter()
            .chain(&self.labels)
            .chain(self.legacy_devices.iter().flatten())
            .any(|color| *color > 0xffffff)
        {
            return Err("Utiliser des couleurs RGB".into());
        }
        Ok(())
    }

    fn validate_palette_changes(&self, previous: &Self) -> Result<(), String> {
        // A theme can claim a previously saved RGB for an interaction role.
        // Keep that RGB until the user actually chooses a different color.
        if self
            .devices
            .iter()
            .chain(&self.labels)
            .zip(previous.devices.iter().chain(&previous.labels))
            .any(|(color, old)| color != old && INTERACTION_COLORS.contains(color))
        {
            return Err("Laisser les accents d’interaction réservés".into());
        }
        Ok(())
    }

    pub(super) fn save(&self) -> Result<(), String> {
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
    pub(crate) lengths: [TextInput; 4],
    languages: Vec<String>,
    pub field: usize,
    pub slot: usize,
    pub(crate) hex: TextInput,
    pub error: String,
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

    pub(crate) fn theme_button(b: Viewport) -> Viewport {
        Viewport {
            x: b.x + 242,
            y: b.y + 232,
            width: (b.width - 354).clamp(0, 128),
            height: 24,
        }
    }

    fn set_slot(&mut self, slot: usize) {
        self.field = 4;
        self.slot = slot;
        self.hex = TextInput::new(format!("{:06X}", self.draft.devices[slot]), 6, false);
    }

    pub fn channels(bounds: Viewport) -> [Viewport; 3] {
        std::array::from_fn(|i| Viewport {
            x: bounds.x + 110,
            y: bounds.y + 118 + i as i32 * 23,
            width: (bounds.width - 177).max(1),
            height: 17,
        })
    }

    fn set_channel(&mut self, channel: usize, value: u32) {
        let shift = 8 * (2 - channel);
        let color = &mut self.draft.devices[self.slot];
        *color = (*color & !(255 << shift)) | (value << shift);
        self.hex = TextInput::new(format!("{color:06X}"), 6, false);
        self.field = 4;
    }

    pub fn lengths(bounds: Viewport) -> [Viewport; 4] {
        let w = (bounds.width - 122) / 4;
        std::array::from_fn(|i| Viewport {
            x: bounds.x + 110 + i as i32 * w,
            y: bounds.y + 35,
            width: w - 4,
            height: 23,
        })
    }

    fn length_fields(prefs: &Preferences) -> [TextInput; 4] {
        std::array::from_fn(|i| {
            TextInput::new(
                prefs
                    .lengths
                    .get(i)
                    .copied()
                    .map(metres_value)
                    .unwrap_or_default(),
                14,
                false,
            )
        })
    }
}

impl App {
    pub(crate) fn load_preferences(&mut self) {
        let Ok(path) = Preferences::path() else {
            return;
        };
        match std::fs::read(path) {
            Ok(data) => match Preferences::decode(&data) {
                Ok(prefs) => self.preferences = prefs,
                Err(error) => self.status = format!("Préférences par défaut / {error}"),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => self.status = format!("Préférences par défaut / {error}"),
        }
        if let Err(error) = crate::locale::activate(&self.preferences.language) {
            self.status = format!("Langue / {error}");
        }
    }

    pub(super) fn open_preferences(&mut self) {
        let mut draft = self.preferences.clone();
        draft.devices = *self.device_palette();
        let lengths = PreferencesDialog::length_fields(&draft);
        let hex = TextInput::new(format!("{:06X}", draft.devices[0]), 6, false);
        self.preferences_dialog = Some(PreferencesDialog {
            draft,
            lengths,
            languages: crate::locale::languages(),
            error: String::new(),
            hex,
            field: 0,
            slot: 0,
        });
    }

    fn apply_preferences(&mut self) {
        let mut previous = self.preferences.clone();
        previous.devices = *self.device_palette();
        let d = self.preferences_dialog.as_mut().unwrap();
        let Ok(rgb) = u32::from_str_radix(&d.hex.value, 16) else {
            d.error = "Une couleur contient six chiffres hexadécimaux".into();
            return;
        };
        if d.hex.value.len() != 6 {
            d.error = "Une couleur contient six chiffres hexadécimaux".into();
            return;
        }
        let lengths: Option<Vec<_>> = d
            .lengths
            .iter()
            .map(|field| field.value.trim())
            .filter(|value| !value.is_empty())
            .map(parse_metres)
            .collect();
        let Some(mut lengths) = lengths else {
            d.error = "Longueurs positives en mètres, trois décimales au maximum".into();
            return;
        };
        lengths.extend(d.draft.lengths.iter().skip(4).copied());
        d.draft.lengths = lengths;
        d.draft.devices[d.slot] = rgb;
        if let Err(error) = d.draft.validate_palette_changes(&previous) {
            d.error = error;
            return;
        }
        if let Err(error) = crate::locale::activate(&d.draft.language) {
            d.error = error;
            return;
        }
        let mut prefs = d.draft.clone();
        prefs.legacy_devices = self.preferences.legacy_devices;
        if self.project_device_palette.is_some() {
            prefs.devices = self.preferences.devices;
        }
        match prefs.save() {
            Ok(()) => {
                if let Some(palette) = &mut self.project_device_palette {
                    *palette = d.draft.devices;
                }
                self.preferences = prefs;
                d.error = "Préférences enregistrées".into();
            }
            Err(error) => {
                let _ = crate::locale::activate(&self.preferences.language);
                d.error = error;
            }
        }
    }

    pub(super) fn preferences_key(&mut self, chord: Chord, sym: u32) {
        let d = self.preferences_dialog.as_mut().unwrap();
        match chord.key() {
            ESC => self.preferences_dialog = None,
            ENTER => self.apply_preferences(),
            0xff09 | 0xfe20 => {
                d.field = (d.field + if chord.modifiers() & SHIFT == 0 { 1 } else { 4 }) % 5;
            }
            _ if d.field < 4 => {
                if d.lengths[d.field].key(chord, sym) {
                    d.error.clear();
                }
            }
            _ => {
                if d.hex.key(chord, sym) {
                    d.error.clear();
                    if d.hex.value.len() == 6 {
                        if let Ok(rgb) = u32::from_str_radix(&d.hex.value, 16) {
                            d.draft.devices[d.slot] = rgb;
                        }
                    }
                }
            }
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
            (110.., 35..58) => {
                if let Some((i, area)) = PreferencesDialog::lengths(b)
                    .into_iter()
                    .enumerate()
                    .find(|(_, area)| area.contains(at))
                {
                    d.field = i;
                    self.begin_text_selection(
                        TextField::Preference(i),
                        Viewport {
                            x: area.x + 4,
                            y: area.y + 6,
                            width: area.width - 8,
                            height: 14,
                        },
                        at,
                        false,
                    );
                }
            }
            (212.., 184..207) => d.draft.check_updates = !d.draft.check_updates,
            (110..200, 184..207) => {
                d.field = 4;
                self.begin_text_selection(
                    TextField::Preference(4),
                    Viewport {
                        x: b.x + 124,
                        y: b.y + 189,
                        width: 60,
                        height: 14,
                    },
                    at,
                    false,
                );
            }
            (322.., 61..82) => {
                let index = d
                    .languages
                    .iter()
                    .position(|code| code == &d.draft.language);
                d.draft
                    .language
                    .clone_from(&d.languages[index.map_or(0, |i| (i + 1) % d.languages.len())]);
            }
            (8..322, 61..82) => d.draft.effects = !d.draft.effects,
            (110.., 90..110) => {
                let slot = ((x - 110) / 26) as usize;
                if slot < d.draft.devices.len() {
                    d.set_slot(slot);
                }
            }
            (_, 118..181) => {
                if let Some(channel) = PreferencesDialog::channels(b)
                    .iter()
                    .position(|slider| slider.contains(at))
                {
                    self.drag = Some(super::Drag::PreferenceColor(channel));
                    self.preference_color_motion(channel, at);
                }
            }
            (8..118, 232..257) => self.preferences_dialog = None,
            _ if PreferencesDialog::theme_button(b).contains(at) => self.reload_theme(),
            (125..245, 232..257) => {
                d.draft = Preferences::default();
                d.lengths = PreferencesDialog::length_fields(&d.draft);
                d.set_slot(0);
            }
            (_, 232..257) if x >= b.width - 110 => self.apply_preferences(),
            _ => (),
        }
    }

    pub(super) fn preference_color_motion(&mut self, channel: usize, at: P) -> bool {
        let Some(dialog) = &mut self.preferences_dialog else {
            return false;
        };
        let slider =
            PreferencesDialog::channels(PreferencesDialog::bounds(self.width, self.height))
                [channel];
        let span = (slider.width - 1).max(1);
        let value = (255 * (at.x as i32 - slider.x).clamp(0, span) / span) as u32;
        let previous = dialog.draft.devices[dialog.slot];
        dialog.set_channel(channel, value);
        previous != dialog.draft.devices[dialog.slot]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_keep_the_historical_palette_when_editable_defaults_change() {
        let default = Preferences::decode(br#"{"effects":false}"#).unwrap();
        assert_eq!(default.legacy_devices, Some(LEGACY_DEVICE_COLORS));
        let original = [0x234567; 10];
        let old_json = serde_json::to_vec(&serde_json::json!({ "devices": original })).unwrap();
        let mut prefs = Preferences::decode(&old_json).unwrap();
        assert_eq!(prefs.legacy_devices, Some(original));
        prefs.devices = DEVICE_COLORS;
        let saved = serde_json::to_vec(&prefs).unwrap();
        let loaded = Preferences::decode(&saved).unwrap();
        assert_eq!(loaded.legacy_devices, Some(original));
        assert_eq!(loaded.devices, DEVICE_COLORS);
    }

    #[test]
    fn stored_colors_survive_new_interaction_roles() {
        let mut stored = Preferences::default();
        let reserved = INTERACTION_COLORS[4];
        stored.devices[0] = reserved;
        stored.labels[0] = reserved;

        let saved = serde_json::to_vec(&stored).unwrap();
        let loaded: Preferences = serde_json::from_slice(&saved).unwrap();
        assert!(loaded.validate().is_ok());
        assert_eq!(loaded.devices, stored.devices);
        assert_eq!(loaded.labels, stored.labels);

        let mut draft = loaded.clone();
        draft.effects = !draft.effects;
        assert!(draft.validate_palette_changes(&loaded).is_ok());
        draft.devices[1] = reserved;
        assert!(draft.validate_palette_changes(&loaded).is_err());
    }
}
