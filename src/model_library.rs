//! Explicit, versioned user copies. Opening a studio never silently reloads a model.
use crate::document::{Definition, Document};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
struct Entry {
    schema_version: u32,
    model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    definition: Option<Definition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bay: Option<BayTemplate>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BayTemplate {
    pub config: crate::document::bay::BayConfig,
    pub horizontal: bool,
    pub color: Option<usize>,
}
fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'_' | b'-'))
}
pub fn path(directory: &Path, key: &str) -> Result<PathBuf, String> {
    if !valid_key(key) {
        return Err("Nom de copie : lettres, chiffres, espaces, - ou _".into());
    }
    Ok(directory.join(format!("{key}.json")))
}
pub fn list(directory: &Path) -> Result<Vec<String>, String> {
    let dir = match fs::read_dir(directory) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other.map_err(|e| e.to_string())?,
    };
    let mut keys = Vec::new();
    for entry in dir {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|s| s == "json") {
            if let Some(key) = p
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| valid_key(s))
            {
                keys.push(key.into());
            }
        }
    }
    keys.sort();
    Ok(keys)
}
pub fn save(path: &Path, unit: &str, def: &Definition) -> Result<(), String> {
    write_model(path, unit, def, true)
}

pub fn create_model(path: &Path, unit: &str, def: &Definition) -> Result<(), String> {
    write_model(path, unit, def, false)
}

fn write_model(path: &Path, unit: &str, def: &Definition, replace: bool) -> Result<(), String> {
    def.validate()?;
    fs::create_dir_all(path.parent().ok_or("Dossier de bibliothèque absent")?)
        .map_err(|error| error.to_string())?;
    let entry = Entry {
        schema_version: 1,
        model: unit.into(),
        definition: Some(def.clone()),
        bay: None,
    };
    let bytes = serde_json::to_vec_pretty(&entry).map_err(|error| error.to_string())?;
    crate::document::project::atomic_write(path, &bytes, replace).map_err(|error| error.to_string())
}

pub fn save_bay(path: &Path, key: &str, bay: BayTemplate) -> Result<(), String> {
    bay.config.validate()?;
    fs::create_dir_all(path.parent().ok_or("Dossier de bibliothèque absent")?)
        .map_err(|error| error.to_string())?;
    let entry = Entry {
        schema_version: 2,
        model: key.into(),
        definition: None,
        bay: Some(bay),
    };
    let bytes = serde_json::to_vec_pretty(&entry).map_err(|error| error.to_string())?;
    crate::document::project::atomic_write(path, &bytes, false).map_err(|error| error.to_string())
}

pub fn load(path: &Path, unit: &str) -> Result<Definition, String> {
    let (definition, bay) = load_catalog(path, unit)?;
    if bay.is_some() {
        return Err("Utiliser l’éditeur de patchbay".into());
    }
    Ok(definition)
}

pub fn load_catalog(path: &Path, unit: &str) -> Result<(Definition, Option<BayTemplate>), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let entry: Entry =
        serde_json::from_reader(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
    if entry.model != unit {
        return Err("Version ou modèle incompatible".into());
    }
    if entry.schema_version == 2 {
        let bay = entry.bay.ok_or("Modèle de patchbay absent")?;
        bay.config.validate()?;
        if bay
            .color
            .is_some_and(|index| index >= crate::document::project::MODULE_COLOR_COUNT)
        {
            return Err("Couleur de patchbay invalide".into());
        }
        let definition = bay.config.definition();
        return Ok((definition, Some(bay)));
    }
    if entry.schema_version != 1 || entry.bay.is_some() {
        return Err("Version ou modèle incompatible".into());
    }
    let mut definition = entry.definition.ok_or("Définition de modèle absente")?;
    definition.upgrade_original_inserts();
    definition.validate()?;
    Ok((definition, None))
}

#[derive(Clone)]
pub struct CatalogEntry {
    pub key: String,
    pub definition: Definition,
    pub local: bool,
    pub bay: Option<BayTemplate>,
}

impl CatalogEntry {
    pub fn matches(&self, query: &str) -> bool {
        [
            &self.definition.name,
            &self.definition.manufacturer,
            &self.key,
        ]
        .into_iter()
        .any(|text| text.to_lowercase().contains(query))
    }
}

pub const ANALOG_DESTINATIONS: [(&str, &str, usize, &str); 6] = [
    ("generic-sink-monitor", "Moniteur actif", 1, "XLRF"),
    ("generic-sink-headphones", "Entrée ampli casque", 2, "TRS"),
    ("generic-sink-recorder", "Enregistreur analogique", 2, "TRS"),
    ("generic-sink-amp", "Entrée ampli", 2, "TRS"),
    (
        "generic-sink-controller",
        "Contrôleur de monitoring",
        2,
        "TRS",
    ),
    (
        "generic-sink-computer",
        "Entrée interface ordinateur",
        2,
        "TRS",
    ),
];

pub fn analog_input(name: &'static str, channels: usize, connector: &str) -> Definition {
    let mut definition = Definition::new(name);
    definition
        .add_series("IN", channels, crate::document::Role::Input, connector)
        .expect("fixed analog template");
    definition
}

pub fn next_instance_name(doc: &Document, model: &str) -> String {
    const MAX_NAME: usize = 120;
    let base = model.trim();
    for number in 1.. {
        let suffix = if number == 1 {
            String::new()
        } else {
            format!(" {number}")
        };
        let prefix: String = base.chars().take(MAX_NAME - suffix.len()).collect();
        let name = format!("{}{suffix}", prefix.trim_end());
        if !doc.units().any(|unit| {
            doc.name(unit).eq_ignore_ascii_case(&name)
                || doc.alias(unit).eq_ignore_ascii_case(&name)
        }) {
            return name;
        }
    }
    unreachable!("unbounded instance names")
}

pub fn catalog(directory: Result<&Path, String>) -> (Vec<CatalogEntry>, String) {
    let mut entries = Vec::new();
    let mut seen = BTreeSet::new();
    let notice = match directory.and_then(|path| list(path).map(|keys| (path, keys))) {
        Ok((directory, keys)) => {
            let mut skipped = 0;
            let mut first_error = None;
            for key in keys {
                match path(directory, &key).and_then(|path| load_catalog(&path, &key)) {
                    Ok((definition, bay)) => {
                        seen.insert(key.clone());
                        entries.push(CatalogEntry {
                            key,
                            definition,
                            local: true,
                            bay,
                        });
                    }
                    Err(error) => {
                        skipped += 1;
                        first_error.get_or_insert_with(|| format!("{key}.json : {error}"));
                    }
                }
            }
            match first_error {
                Some(error) => format!("Modèles locaux ignorés ({skipped}) — {error}"),
                None => "Choisir un modèle, puis Éditer ou Placer dans le studio.".into(),
            }
        }
        Err(error) => format!("Bibliothèque locale inaccessible : {error}"),
    };
    for (key, definition) in Document::reference_hardware() {
        if seen.insert(key.to_string()) {
            entries.push(CatalogEntry {
                key: key.into(),
                definition,
                local: false,
                bay: None,
            });
        }
    }
    for config in crate::document::bay::BayConfig::reference_models() {
        let key = config.model_id.clone();
        if seen.insert(key.clone()) {
            entries.push(CatalogEntry {
                key,
                definition: config.definition(),
                local: false,
                bay: Some(BayTemplate {
                    config,
                    horizontal: true,
                    color: None,
                }),
            });
        }
    }
    // User-editable analogue templates. No implicit computer or digital connection.
    for (key, name, channels, connector) in ANALOG_DESTINATIONS {
        if seen.insert(key.into()) {
            entries.push(CatalogEntry {
                key: key.into(),
                definition: analog_input(name, channels, connector),
                local: false,
                bay: None,
            });
        }
    }
    entries.sort_by(|a, b| a.definition.name.cmp(&b.definition.name));
    (entries, notice)
}
