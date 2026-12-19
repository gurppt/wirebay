use super::*;
use crate::paint::{Face, Rect};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};
use wirebay::{document::project::atomic_write, theme};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct Appearance {
    ui_theme: String,
    cable_palette: String,
    cable_thickness: u8,
    cable_slack: u8,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            ui_theme: String::new(),
            cable_palette: String::new(),
            cable_thickness: 2,
            cable_slack: 50,
        }
    }
}

impl Appearance {
    fn palette(
        &self,
        config: &Path,
        overrides: [Option<PathBuf>; 2],
    ) -> Result<scene::Palette, String> {
        if !theme::valid_selection(&self.ui_theme, "wbtheme_")
            || !theme::valid_selection(&self.cable_palette, "wbcables_")
            || !(1..=5).contains(&self.cable_thickness)
            || self.cable_slack > 100
        {
            return Err("Invalid theme, palette, cable width or slack".into());
        }
        let [theme_path, cable_path] = overrides;
        let ui = if let Some(path) = theme_path {
            theme::Theme::load(&path)?
        } else if self.ui_theme.is_empty() {
            theme::Theme::load(&config.join("theme.json"))?
        } else {
            let path = config
                .join("themes")
                .join(format!("{}.json", self.ui_theme));
            if !path.is_file() {
                return Err(format!("Theme unavailable: {}", self.ui_theme));
            }
            theme::Theme::load(&path)?
        };
        let cables = if let Some(path) = cable_path {
            theme::load_cable_palette(&path)?
        } else if self.cable_palette.is_empty() {
            theme::parse_cable_palette(include_bytes!(
                "../../../config/cables/wbcables_classic.json"
            ))?
        } else {
            theme::load_cable_palette(
                &config
                    .join("cables")
                    .join(format!("{}.json", self.cable_palette)),
            )?
        };
        let mut palette = scene::Palette::from_theme(ui, cables);
        palette.cable_width = self.cable_thickness.into();
        palette.cable_slack = self.cable_slack;
        Ok(palette)
    }
}

fn read_preferences(config: &Path) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let file = match std::fs::File::open(config.join("preferences.json")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(error) => return Err(error.to_string()),
    };
    let mut data = Vec::new();
    file.take(65_537)
        .read_to_end(&mut data)
        .map_err(|error| error.to_string())?;
    if data.len() > 65_536 {
        return Err("Preferences file is too large".into());
    }
    serde_json::from_slice(&data).map_err(|error| error.to_string())
}

pub(super) struct Settings {
    config: PathBuf,
    appearance: Appearance,
    draft: Option<Draft>,
}

struct Draft {
    value: Appearance,
    themes: Vec<String>,
    cables: Vec<String>,
    swatches: [u32; 10],
    notice: String,
}

fn cycle(value: &mut String, choices: &[String], direction: i32) {
    let index = choices
        .iter()
        .position(|choice| choice == value)
        .map_or(0, |i| i + 1);
    let next = (index as i32 + direction).rem_euclid(choices.len() as i32 + 1);
    *value = choices
        .get(next.wrapping_sub(1) as usize)
        .cloned()
        .unwrap_or_default();
}

impl Settings {
    pub fn load(config: PathBuf) -> (Self, scene::Palette, Option<String>) {
        let defaults = Appearance::default();
        let result = read_preferences(&config)
            .and_then(|map| {
                serde_json::from_value(serde_json::Value::Object(map)).map_err(|e| e.to_string())
            })
            .and_then(|appearance: Appearance| {
                Ok((appearance.palette(&config, [None, None])?, appearance))
            });
        let (palette, appearance, notice) = match result {
            Ok((palette, appearance)) => (palette, appearance, None),
            Err(error) => (
                scene::Palette::from_theme(
                    theme::Theme::default(),
                    theme::parse_cable_palette(include_bytes!(
                        "../../../config/cables/wbcables_classic.json"
                    ))
                    .expect("bundled cable palette"),
                ),
                defaults,
                Some(error),
            ),
        };
        (
            Self {
                config,
                appearance,
                draft: None,
            },
            palette,
            notice,
        )
    }

    pub fn override_palette(&self, paths: [Option<PathBuf>; 2]) -> Result<scene::Palette, String> {
        self.appearance.palette(&self.config, paths)
    }

    pub fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    pub fn key(&mut self, sym: u32) -> bool {
        if self.is_open() && sym == 0xff1b {
            self.draft = None;
            return true;
        }
        self.is_open()
    }

    pub fn press(
        &mut self,
        point: (i32, i32),
        button: u8,
        size: (i32, i32),
        palette: &mut scene::Palette,
    ) -> bool {
        let Some(draft) = &mut self.draft else {
            if button != 1 || !scene::SETTINGS_TAB.contains(point) {
                return false;
            }
            self.draft = Some(Draft {
                value: self.appearance.clone(),
                themes: theme::selections(&self.config.join("themes"), "wbtheme_"),
                cables: theme::selections(&self.config.join("cables"), "wbcables_"),
                swatches: palette.cables,
                notice: "Left / right click to change values".into(),
            });
            return true;
        };
        if !matches!(button, 1 | 3) {
            return true;
        }
        let area = bounds(size);
        let dir = if button == 1 { 1 } else { -1 };
        match (0..8).find(|&index| row(area, index).contains(point)) {
            Some(0) => cycle(&mut draft.value.ui_theme, &draft.themes, dir),
            Some(1) => cycle(&mut draft.value.cable_palette, &draft.cables, dir),
            Some(2) => {
                draft.value.cable_thickness =
                    (i32::from(draft.value.cable_thickness) + dir).clamp(1, 5) as u8
            }
            Some(3) => {
                draft.value.cable_slack =
                    (i32::from(draft.value.cable_slack) + 10 * dir).clamp(0, 100) as u8
            }
            Some(4) if button == 1 => {
                draft.themes = theme::selections(&self.config.join("themes"), "wbtheme_");
                draft.cables = theme::selections(&self.config.join("cables"), "wbcables_");
                draft.notice = "Portable collections reloaded".into();
            }
            Some(5 | 6) if button == 1 => {
                let save = row(area, 6).contains(point);
                let result = draft
                    .value
                    .palette(&self.config, [None, None])
                    .and_then(|next| {
                        if save {
                            let mut map = read_preferences(&self.config)?;
                            if let serde_json::Value::Object(settings) =
                                serde_json::to_value(&draft.value)
                                    .map_err(|error| error.to_string())?
                            {
                                map.extend(settings);
                            }
                            let data = serde_json::to_vec_pretty(&map)
                                .map_err(|error| error.to_string())?;
                            atomic_write(&self.config.join("preferences.json"), &data, true)
                                .map_err(|error| error.to_string())?;
                        }
                        Ok(next)
                    });
                match result {
                    Ok(next) => {
                        *palette = next;
                        self.appearance = draft.value.clone();
                        self.draft = None;
                    }
                    Err(error) => draft.notice = error,
                }
                return true;
            }
            Some(7) if button == 1 => {
                self.draft = None;
                return true;
            }
            _ => return true,
        }
        match draft.value.palette(&self.config, [None, None]) {
            Ok(next) => draft.swatches = next.cables,
            Err(error) => draft.notice = error,
        }
        true
    }

    pub fn draw(&self, frame: &mut Frame, pal: &scene::Palette) {
        let Some(draft) = &self.draft else { return };
        let area = bounds((frame.width, frame.height));
        frame.clip(Rect {
            x: 0,
            y: 0,
            w: frame.width,
            h: frame.height,
        });
        frame.frame(area, pal.panel, pal.border, pal.accent);
        paint::screen_text(
            frame,
            area.x + 10,
            area.y + 8,
            "Appearance and cabling",
            Face::Body,
            area.w - 20,
            pal.pending,
        );
        let name = |value: &str, fallback: &'static str| {
            if value.is_empty() {
                fallback.to_owned()
            } else {
                value.to_owned()
            }
        };
        for (i, label) in [
            format!(
                "UI theme  |  {}",
                name(&draft.value.ui_theme, "Portable / Miami")
            ),
            format!(
                "Cable palette  |  {}",
                name(&draft.value.cable_palette, "Classic")
            ),
            format!("Cable thickness  |  {} px", draft.value.cable_thickness),
            format!("Cable slack  |  {}%", draft.value.cable_slack),
            "Reload collection".into(),
            "Apply for this session".into(),
            "Apply and save portable preferences".into(),
            "Cancel / Esc".into(),
        ]
        .iter()
        .enumerate()
        {
            let rect = row(area, i);
            frame.frame(rect, pal.chrome, pal.border, pal.panel);
            paint::screen_text(
                frame,
                rect.x + 6,
                rect.y + 4,
                label,
                Face::Body,
                rect.w - 12,
                pal.text,
            );
        }
        for (i, &color) in draft.swatches.iter().enumerate() {
            frame.rect(
                Rect {
                    x: area.x + 10 + i as i32 * 23,
                    y: area.y + 240,
                    w: 21,
                    h: 12,
                },
                color,
            );
        }
        paint::screen_text(
            frame,
            area.x + 10,
            area.y + 261,
            &draft.notice,
            Face::Body,
            area.w - 20,
            pal.text,
        );
    }
}

fn bounds((width, height): (i32, i32)) -> Rect {
    let w = 470.min(width - 16);
    Rect {
        x: (width - w) / 2,
        y: ((height - 285) / 2).max(4),
        w,
        h: 285,
    }
}

fn row(area: Rect, index: usize) -> Rect {
    Rect {
        x: area.x + 10,
        y: area.y + 28 + index as i32 * 26,
        w: area.w - 20,
        h: 23,
    }
}
