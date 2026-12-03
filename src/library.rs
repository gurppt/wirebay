//! Explicit, versioned user copies. Opening a studio never silently reloads a model.
use crate::document::Definition;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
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
fn directory() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|p| Path::new(p).is_absolute())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .ok_or("Repertoire de donnees introuvable")?;
    Ok(base.join("wirebay/devices"))
}
fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b' ' | b'_' | b'-'))
}
pub fn path(key: &str) -> Result<PathBuf, String> {
    if !valid_key(key) {
        return Err("Nom de copie : lettres, chiffres, espaces, - ou _".into());
    }
    Ok(directory()?.join(format!("{key}.json")))
}
pub fn list() -> Result<Vec<String>, String> {
    let dir = match fs::read_dir(directory()?) {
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
    def.validate()?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = (|| -> io::Result<()> {
        let mut out = BufWriter::new(file);
        serde_json::to_writer_pretty(
            &mut out,
            &Entry {
                schema_version: 1,
                model: unit.into(),
                definition: Some(def.clone()),
                bay: None,
            },
        )?;
        out.write_all(b"\n")?;
        out.flush()?;
        out.get_ref().sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(|e| e.to_string())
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
    wirebay::document::project::atomic_write(path, &bytes, false).map_err(|error| error.to_string())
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
            .is_some_and(|index| index >= wirebay::document::project::MODULE_COLOR_COUNT)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::App,
        document::{Document, End},
        layout::p,
    };
    #[test]
    fn local_copy_roundtrip_rejects_bad_schema_without_touching_studio() {
        let mut a = App::new(1000, 532);
        let key = "DL241";
        let u = crate::document::reference_unit(key);
        let mut d = a.doc.device(u).unwrap().clone();
        let endpoints = a.doc.cables.clone();
        let width = a.layout.blocks[&u].size.x;
        d.add_series("AUX RETURN", 8, crate::document::Role::Input, "TRS")
            .unwrap();
        let e = End::new(u, "in1");
        d.sockets
            .iter_mut()
            .find(|s| s.id == e.socket)
            .unwrap()
            .label = "LINE SOURCE A".into();
        let file =
            std::env::temp_dir().join(format!("wirebay-model-test-{}.json", std::process::id()));
        save(&file, key, &d).unwrap();
        let restored = load(&file, key).unwrap();
        assert!(load(&file, "3630").is_err());
        let mut corrupt = restored.clone();
        corrupt.sockets.retain(|s| s.id != "in1");
        assert!(a.doc.apply_definition(u, corrupt).is_err());
        a.doc.apply_definition(u, restored).unwrap();
        a.layout.rebuild_device(&a.doc, u);
        assert!(a.layout.blocks[&u].size.x > width);
        assert_eq!(a.doc.socket(&e).unwrap().label, "LINE SOURCE A");
        assert_eq!(a.doc.cables, endpoints);
        assert_eq!(Document::studio().device(u).unwrap().sockets.len(), 4);
        fs::write(&file, b"{\"schema_version\":99}").unwrap();
        assert!(load(&file, key).is_err());
        fs::remove_file(file).unwrap();
    }
    #[test]
    fn editor_discards_draft_and_applies_once() {
        let mut a = App::new(1000, 532);
        a.focus(crate::document::reference_unit("DL241"));
        a.open_editor();
        let controls = a.height - 95;
        a.press(1, p(190., controls as f64), false, false);
        a.press(1, p(680., controls as f64), false, false);
        assert_eq!(
            a.doc
                .device(crate::document::reference_unit("DL241"))
                .unwrap()
                .sockets
                .len(),
            4
        );
        a.editor_press(1, 970, 18, false, false);
        assert!(a.editor.is_none());
        assert_eq!(
            a.doc
                .device(crate::document::reference_unit("DL241"))
                .unwrap()
                .sockets
                .len(),
            4
        );
        a.open_editor();
        a.editor_press(1, 190, controls, false, false);
        a.editor_press(1, 680, controls, false, false);
        a.editor_press(1, 100, 55, false, false);
        a.editor_press(1, 700, a.height - 65, false, false);
        assert!(a.editor.is_none());
        assert_eq!(
            a.doc
                .device(crate::document::reference_unit("DL241"))
                .unwrap()
                .sockets
                .len(),
            12
        );
    }
}

#[test]
fn copied_bay_model_is_reusable_with_a_new_alias_and_no_cables() {
    use crate::document::{bay::BayConfig, Document, NormalMode};
    let mut config = BayConfig::new("FX01".into(), 8);
    config.model = "FX Rack".into();
    config.modes[0] = Some(NormalMode::Thru);
    let path = std::env::temp_dir().join(format!("wirebay-bay-model-{}.json", std::process::id()));
    let template = BayTemplate {
        config,
        horizontal: false,
        color: Some(5),
    };
    save_bay(&path, "FX Rack", template.clone()).unwrap();
    assert!(save_bay(&path, "FX Rack", template).is_err());
    let (_, found) = load_catalog(&path, "FX Rack").unwrap();
    std::fs::remove_file(&path).unwrap();
    let mut app = crate::app::App::with_document(1024, 600, Document::empty());
    app.open_bay_template(found.unwrap());
    app.dispatch_key(
        crate::commands::Chord::new(crate::commands::ENTER, 0),
        crate::commands::ENTER,
    );
    let bay = app.doc.units().next().unwrap();
    assert_eq!(app.doc.alias(bay), "PB01");
    assert_eq!(app.doc.normal_mode(bay, 1), Some(NormalMode::Thru));
    assert_eq!(app.module_colors.get(&bay), Some(&5));
    assert!(!app.layout.blocks[&bay].horizontal);
    assert!(app.doc.cables.is_empty());
}
