//! Resolved sRGB colors for the built-in Miami theme.
//!
//! Render and interaction roles describe the interface. Palette slots supply
//! defaults for document colors; a stored RGB keeps its own value.

use serde::Deserialize;
use std::{io::Read, path::Path};

// Picked, active, ready, pending, error.
pub const INTERACTION_COLORS: [u32; 5] = [0xfaf7ff, 0x57e5d2, 0x83eac1, 0xffb266, 0xff4b72];

// Role tokens live above the RGB range; document and custom colors pass through.
const ROLE_START: u32 = 0x1000000;

macro_rules! roles {
    ($($name:ident = $variant:ident => $key:literal : $rgb:expr),+ $(,)?) => {
        #[repr(u32)]
        enum Role { $($variant),+ }
        $(pub const $name: u32 = ROLE_START + Role::$variant as u32;)+
        pub const ROLES: &[u32] = &[$($name),+];
        const KEYS: &[&str] = &[$($key),+];
        const MIAMI: [u32; ROLES.len()] = [$($rgb),+];
    };
}

roles! {
    BG = Canvas => "canvas": 0x0a0b1e, GRID = Grid => "grid": 0x2c2550,
    DARK = Chrome => "chrome": 0x141235, PANEL = Panel => "panel": 0x221a47,
    RIM = Border => "border": 0x76538c, WHITE = Text => "text": 0xe0e4f5, MUTED = MutedText => "muted_text": 0xa59fbd,
    AMBER = Notice => "notice": 0xffc77b, TEAL = Accent => "accent": 0x00bfa5, TEAL_DARK = AccentFill => "accent_fill": 0x123c46,
    SELECTED = SelectedFill => "selected_fill": 0x3d1e5a, BLUE = Blue => "blue": 0x7ea7ff,
    VIOLET = Violet => "violet": 0xae91f2, GREEN = Green => "green": 0x8bda8a, RED = Red => "red": 0xec6387,
    ORANGE = Orange => "orange": 0xff7a59, CYAN = Cyan => "cyan": 0x6adceb, PINK = Pink => "pink": 0xee95d7, SAND = Sand => "sand": 0xe7cf99,
    PICKED = Picked => "picked": INTERACTION_COLORS[0], ACTIVE = Active => "active": INTERACTION_COLORS[1],
    READY = Ready => "ready": INTERACTION_COLORS[2], PENDING = Pending => "pending": INTERACTION_COLORS[3],
    ERROR = Error => "error": INTERACTION_COLORS[4], CORD_EDGE = CordEdge => "cord_edge": 0x080916,
}

pub const DEVICE_COLORS: [u32; 10] = [
    0xff0066, 0xff4500, 0xff9900, 0xffd700, 0x39ff14, 0x00ffcc, 0x00e5ff, 0x1a75ff, 0x8b00ff,
    0xff00cc,
];

// Teal, violet, blue, amber. Cables otherwise inherit their owner’s color.
pub const CABLE_COLORS: [u32; 4] = [
    DEVICE_COLORS[5],
    DEVICE_COLORS[8],
    DEVICE_COLORS[7],
    DEVICE_COLORS[2],
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    roles: [u32; ROLES.len()],
    pub devices: [u32; 10],
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ThemeFile {
    roles: std::collections::BTreeMap<String, String>,
    devices: Option<[String; 10]>,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            roles: MIAMI,
            devices: DEVICE_COLORS,
        }
    }
}

#[test]
fn theme_overrides_roles_without_remapping_rgb() {
    let theme = Theme::parse(br##"{"roles":{"canvas":"#123456"}}"##).unwrap();
    assert_eq!(theme.rgb(BG), 0x123456);
    assert_eq!(theme.rgb(WHITE), Theme::default().rgb(WHITE));
    assert_eq!(theme.rgb(0x0a0b1e), 0x0a0b1e);
    assert!(Theme::parse(br##"{"roles":{"canvas":"#zzzzzz"}}"##).is_err());
    assert!(Theme::parse(br##"{"roles":{"unknown":"#123456"}}"##).is_err());
}

impl Theme {
    pub fn rgb(&self, color: u32) -> u32 {
        color
            .checked_sub(ROLE_START)
            .and_then(|index| self.roles.get(index as usize).copied())
            .unwrap_or(color)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let file: ThemeFile = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
        let mut theme = Self::default();
        for (key, value) in file.roles {
            let index = KEYS
                .iter()
                .position(|name| *name == key)
                .ok_or_else(|| format!("Rôle inconnu : {key}"))?;
            theme.roles[index] = rgb(&value)?;
        }
        if let Some(colors) = file.devices {
            for (slot, value) in theme.devices.iter_mut().zip(colors) {
                *slot = rgb(&value)?;
            }
        }
        Ok(theme)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(error.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(16_385)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() > 16_384 {
            return Err("Fichier de thème trop volumineux".into());
        }
        Self::parse(&bytes)
    }
}

fn rgb(value: &str) -> Result<u32, String> {
    let digits = value.strip_prefix('#').filter(|digits| {
        digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
    });
    digits
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| format!("Couleur invalide : {value}"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CableFile {
    cables: [String; 10],
}

pub fn load_cable_palette(path: &Path) -> Result<[u32; 10], String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(16_385)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > 16_384 {
        return Err("Palette de câbles trop volumineuse".into());
    }
    parse_cable_palette(&bytes)
}

pub fn parse_cable_palette(bytes: &[u8]) -> Result<[u32; 10], String> {
    let file: CableFile = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    let mut colors = [0; 10];
    for (slot, value) in colors.iter_mut().zip(file.cables) {
        *slot = rgb(&value)?;
    }
    Ok(colors)
}

pub fn valid_selection(name: &str, prefix: &str) -> bool {
    name.is_empty()
        || (name.len() <= 64
            && name.starts_with(prefix)
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
}

pub fn selections(directory: &Path, prefix: &str) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.take(128).flatten() {
            let filename = entry.file_name();
            if let Some(name) = filename
                .to_str()
                .and_then(|name| name.strip_suffix(".json"))
            {
                if valid_selection(name, prefix) && !name.is_empty() {
                    names.push(name.to_owned());
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names.truncate(64);
    names
}

#[test]
fn cable_palette_is_separate_and_strict() {
    let parsed: CableFile = serde_json::from_slice(
        br##"{"cables":["#000000","#111111","#222222","#333333","#444444","#555555","#666666","#777777","#888888","#999999"]}"##,
    )
    .unwrap();
    assert_eq!(parsed.cables.len(), 10);
    assert!(rgb(&parsed.cables[0]).is_ok());
    assert!(rgb("#nope00").is_err());
    assert!(serde_json::from_slice::<CableFile>(br#"{"roles":{}}"#).is_err());
}
