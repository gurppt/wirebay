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

fn valid_selection(name: &str, prefix: &str) -> bool {
    name.is_empty()
        || (name.len() <= 64
            && name.starts_with(prefix)
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub lengths: Vec<u32>,
    pub effects: bool,
    pub cable_slack: u8,
    pub cable_thickness: u8,
    pub ui_theme: String,
    pub cable_palette: String,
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
            cable_slack: 50,
            cable_thickness: 2,
            ui_theme: String::new(),
            cable_palette: String::new(),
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
        if self.cable_slack > 100 {
            return Err(crate::locale::text(
                "ui.cable_slack_range",
                "Mou des câbles : de 0 à 100 %",
            )
            .into_owned());
        }
        if !(1..=5).contains(&self.cable_thickness) {
            return Err("Épaisseur des câbles : de 1 à 5 pixels".into());
        }
        if !valid_selection(&self.ui_theme, "wbtheme_")
            || !valid_selection(&self.cable_palette, "wbcables_")
        {
            return Err("Nom de palette invalide".into());
        }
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

#[derive(Clone, Copy)]
pub enum PreferenceSlider {
    Color(usize),
    CableSlack,
    CableThickness,
}

pub struct PreferencesDialog {
    pub draft: Preferences,
    pub(crate) lengths: [TextInput; 4],
    languages: Vec<String>,
    pub field: usize,
    pub slot: usize,
    pub(crate) hex: TextInput,
    pub error: String,
    pub(crate) ui_themes: Vec<String>,
    pub(crate) cable_palettes: Vec<String>,
}

impl PreferencesDialog {
    pub(crate) const SLACK_FIELD: usize = 5;
    pub(crate) const THICKNESS_FIELD: usize = 6;

    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 500);
        let h = 355;
        Viewport {
            x: (width - w) / 2,
            y: (height - h) / 2,
            width: w,
            height: h,
        }
    }

    pub(crate) fn theme_button(b: Viewport) -> Viewport {
        Viewport {
            x: b.x + 242,
            y: b.y + 316,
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

    pub(crate) fn cable_slack_slider(bounds: Viewport) -> Viewport {
        Viewport {
            y: bounds.y + 210,
            ..Self::channels(bounds)[0]
        }
    }

    pub(crate) fn thickness_slider(bounds: Viewport) -> Viewport {
        Viewport {
            y: bounds.y + 234,
            ..Self::cable_slack_slider(bounds)
        }
    }

    fn selections(directory: &str, prefix: &str) -> Vec<String> {
        let mut names = Vec::new();
        if let Some(path) = config_directory().map(|dir| dir.join(directory)) {
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.take(128).flatten() {
                    if let Some(name) = entry
                        .file_name()
                        .to_str()
                        .and_then(|name| name.strip_suffix(".json"))
                    {
                        if valid_selection(name, prefix) && !name.is_empty() {
                            names.push(name.to_owned());
                        }
                    }
                }
            }
        }
        names.sort();
        names.dedup();
        names.truncate(64);
        names
    }

    fn cycle(current: &mut String, choices: &[String], backwards: bool) {
        let current_index = choices
            .iter()
            .position(|name| name == current)
            .map_or(0, |i| i + 1);
        let index =
            (current_index + if backwards { choices.len() } else { 1 }) % (choices.len() + 1);
        *current = if index == 0 {
            String::new()
        } else {
            choices[index - 1].clone()
        };
    }

    fn set_cable_slack(&mut self, value: u8) -> bool {
        if self.draft.cable_slack == value {
            return false;
        }
        self.draft.cable_slack = value;
        self.error.clear();
        true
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

#[cfg(test)]
mod portable_preferences_tests {
    use super::*;

    #[test]
    fn selections_cycle_without_skipping_and_validate_paths() {
        let names = ["wbtheme_miami", "wbtheme_paper"]
            .map(str::to_owned)
            .to_vec();
        let mut current = String::new();
        PreferencesDialog::cycle(&mut current, &names, false);
        assert_eq!(current, names[0]);
        PreferencesDialog::cycle(&mut current, &names, false);
        assert_eq!(current, names[1]);
        PreferencesDialog::cycle(&mut current, &names, false);
        assert!(current.is_empty());
        PreferencesDialog::cycle(&mut current, &names, true);
        assert_eq!(current, names[1]);
        assert!(!valid_selection("wbtheme_../oops", "wbtheme_"));
    }

    #[test]
    fn thickness_and_selections_round_trip() {
        let prefs = Preferences {
            cable_thickness: 5,
            ui_theme: "wbtheme_paper".into(),
            cable_palette: "wbcables_classic".into(),
            ..Preferences::default()
        };
        let restored = Preferences::decode(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(restored.cable_thickness, 5);
        assert_eq!(restored.cable_palette, "wbcables_classic");
        assert_eq!(restored.devices, prefs.devices);
        assert!(Preferences::decode(br#"{"cable_thickness":6}"#).is_err());
    }
}

impl App {
    pub(crate) fn load_preferences(&mut self) {
        let Ok(path) = Preferences::path() else {
            return;
        };
        let contents = match std::fs::read(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                crate::paths::legacy_preferences()
                    .and_then(|legacy| std::fs::read(legacy).ok())
                    .and_then(|data| {
                        Preferences::decode(&data).ok()?;
                        let directory = path.parent()?;
                        let saved = std::fs::create_dir_all(directory).and_then(|()| {
                            wirebay::document::project::atomic_write(&path, &data, false)
                        });
                        if let Err(error) = saved {
                            self.status = format!("Anciennes préférences préservées / {error}");
                        }
                        Some(data)
                    })
                    .ok_or(error)
            }
            other => other,
        };
        match contents {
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
            ui_themes: PreferencesDialog::selections("themes", "wbtheme_"),
            cable_palettes: PreferencesDialog::selections("cables", "wbcables_"),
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
        if let Err(error) = d.draft.validate() {
            d.error = error;
            return;
        }
        let Some(config) = config_directory() else {
            d.error = "Dossier portable introuvable".into();
            return;
        };
        if !d.draft.ui_theme.is_empty() {
            let path = config
                .join("themes")
                .join(format!("{}.json", d.draft.ui_theme));
            if !path.is_file() {
                d.error = "Thème d’interface introuvable".into();
                return;
            }
            if let Err(error) = crate::theme::Theme::load(&path) {
                d.error = error;
                return;
            }
        }
        if !d.draft.cable_palette.is_empty() {
            let path = config
                .join("cables")
                .join(format!("{}.json", d.draft.cable_palette));
            if let Err(error) = crate::theme::load_cable_palette(&path) {
                d.error = error;
                return;
            }
        }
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
                self.reload_theme();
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
                let count = PreferencesDialog::THICKNESS_FIELD + 1;
                let forward = chord.key() == 0xff09 && chord.modifiers() & SHIFT == 0;
                d.field = (d.field + if forward { 1 } else { count - 1 }) % count;
            }
            _ if d.field == PreferencesDialog::SLACK_FIELD => {
                let value = match chord.key() {
                    0xff50 => 0,
                    0xff51 => d.draft.cable_slack.saturating_sub(1),
                    0xff53 => (d.draft.cable_slack + 1).min(100),
                    0xff57 => 100,
                    _ => return,
                };
                d.set_cable_slack(value);
            }
            _ if d.field == PreferencesDialog::THICKNESS_FIELD => {
                d.draft.cable_thickness = match chord.key() {
                    0xff50 => 1,
                    0xff51 => d.draft.cable_thickness.saturating_sub(1).max(1),
                    0xff53 => (d.draft.cable_thickness + 1).min(5),
                    0xff57 => 5,
                    _ => return,
                };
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
                    let slider = PreferenceSlider::Color(channel);
                    self.drag = Some(super::Drag::PreferenceSlider(slider));
                    self.preference_slider_motion(slider, at);
                }
            }
            _ if PreferencesDialog::cable_slack_slider(b).contains(at) => {
                d.field = PreferencesDialog::SLACK_FIELD;
                let slider = PreferenceSlider::CableSlack;
                self.drag = Some(super::Drag::PreferenceSlider(slider));
                self.preference_slider_motion(slider, at);
            }
            _ if PreferencesDialog::thickness_slider(b).contains(at) => {
                d.field = PreferencesDialog::THICKNESS_FIELD;
                let slider = PreferenceSlider::CableThickness;
                self.drag = Some(super::Drag::PreferenceSlider(slider));
                self.preference_slider_motion(slider, at);
            }
            (8.., 257..280) if x < b.width - 8 => {
                PreferencesDialog::cycle(&mut d.draft.ui_theme, &d.ui_themes, x < 42);
            }
            (8.., 282..305) if x < b.width - 8 => {
                PreferencesDialog::cycle(&mut d.draft.cable_palette, &d.cable_palettes, x < 42);
            }
            (8..118, 316..341) => self.preferences_dialog = None,
            _ if PreferencesDialog::theme_button(b).contains(at) => {
                d.ui_themes = PreferencesDialog::selections("themes", "wbtheme_");
                d.cable_palettes = PreferencesDialog::selections("cables", "wbcables_");
                self.reload_theme();
            }
            (125..245, 316..341) => {
                d.draft = Preferences::default();
                d.lengths = PreferencesDialog::length_fields(&d.draft);
                d.set_slot(0);
            }
            (_, 316..341) if x >= b.width - 110 => self.apply_preferences(),
            _ => (),
        }
    }

    pub(super) fn preference_slider_motion(&mut self, slider: PreferenceSlider, at: P) -> bool {
        let Some(dialog) = &mut self.preferences_dialog else {
            return false;
        };
        let bounds = PreferencesDialog::bounds(self.width, self.height);
        let area = match slider {
            PreferenceSlider::Color(channel) => PreferencesDialog::channels(bounds)[channel],
            PreferenceSlider::CableSlack => PreferencesDialog::cable_slack_slider(bounds),
            PreferenceSlider::CableThickness => PreferencesDialog::thickness_slider(bounds),
        };
        let span = (area.width - 1).max(1);
        let position = (at.x as i32 - area.x).clamp(0, span);
        match slider {
            PreferenceSlider::Color(channel) => {
                let previous = dialog.draft.devices[dialog.slot];
                dialog.set_channel(channel, (255 * position / span) as u32);
                previous != dialog.draft.devices[dialog.slot]
            }
            PreferenceSlider::CableSlack => {
                dialog.set_cable_slack(((100 * position + span / 2) / span) as u8)
            }
            PreferenceSlider::CableThickness => {
                let next = 1 + ((4 * position + span / 2) / span) as u8;
                let changed = dialog.draft.cable_thickness != next;
                dialog.draft.cable_thickness = next;
                changed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cable_slack_defaults_for_old_preferences_and_validates_on_decode() {
        let old = Preferences::decode(br#"{"effects":false}"#).unwrap();
        assert_eq!(old.cable_slack, 50);
        assert!(!old.effects);

        for cable_slack in [0, 37, 100] {
            let prefs = Preferences {
                cable_slack,
                ..Preferences::default()
            };
            let saved = serde_json::to_vec(&prefs).unwrap();
            assert_eq!(
                Preferences::decode(&saved).unwrap().cable_slack,
                cable_slack
            );
        }
        for invalid in [101, 255, 256, -1] {
            let json = format!(r#"{{"cable_slack":{invalid}}}"#);
            assert!(Preferences::decode(json.as_bytes()).is_err());
        }
    }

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
