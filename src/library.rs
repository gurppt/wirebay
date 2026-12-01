//! Explicit, versioned user copies. Opening a studio never silently reloads a model.
use crate::document::{Definition, Role, Socket};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

impl Definition {
    pub fn validate(&self) -> Result<(), String> {
        let text = |s: &str| !s.trim().is_empty() && s.bytes().all(|b| (32..127).contains(&b));
        if !text(&self.name) {
            return Err("Nom de modele vide ou non affichable".into());
        }
        let mut ids = BTreeSet::new();
        for p in &self.sockets {
            if !text(&p.id) || p.id.starts_with("front-") || !ids.insert(&p.id) {
                return Err("Identifiant de prise invalide ou duplique".into());
            }
            if ![&p.group, &p.label, &p.connector]
                .into_iter()
                .all(|s| text(s))
            {
                return Err("Groupe, label ou connecteur invalide".into());
            }
        }
        let mut paths = BTreeSet::new();
        for r in &self.relations {
            self.check_relation(r)?;
            if !paths.insert((&r.from, &r.to)) {
                return Err("Chemin interne duplique".into());
            }
        }
        Ok(())
    }
    pub fn add_series(
        &mut self,
        group: &str,
        count: usize,
        role: Role,
        connector: &str,
    ) -> Result<(), String> {
        if group.trim().is_empty() || count == 0 || count > 256 {
            return Err("Saisir un groupe et 1 a 256 prises par operation".into());
        }
        let last = self
            .sockets
            .iter()
            .filter_map(|s| s.id.strip_prefix("user-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            .max(self.last_socket_serial);
        let end = last
            .checked_add(count as u32)
            .ok_or("Numerotation des prises epuisee")?;
        for i in 1..=count {
            let id = format!("user-{}", last + i as u32);
            self.sockets.push(Socket {
                id,
                label: format!("{group} {i:02}"),
                group: group.into(),
                connector: connector.into(),
                role,
            });
        }
        self.last_socket_serial = end;
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
struct Entry {
    schema_version: u32,
    model: String,
    definition: Definition,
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
                definition: def.clone(),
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
pub fn load(path: &Path, unit: &str) -> Result<Definition, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let entry: Entry =
        serde_json::from_reader(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
    if entry.schema_version != 1 || entry.model != unit {
        return Err("Version ou modele incompatible".into());
    }
    entry.definition.validate()?;
    Ok(entry.definition)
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
        let u = "DL241";
        let mut d = a.doc.device(u).clone();
        let endpoints = a.doc.cables.clone();
        let width = a.layout.blocks[&u.into()].size.x;
        d.add_series("AUX RETURN", 8, Role::Input, "TRS").unwrap();
        let e = End::new(u, "in1");
        d.sockets
            .iter_mut()
            .find(|s| s.id == e.socket)
            .unwrap()
            .label = "LINE SOURCE A".into();
        let file =
            std::env::temp_dir().join(format!("wirebay-model-test-{}.json", std::process::id()));
        save(&file, u, &d).unwrap();
        let restored = load(&file, u).unwrap();
        assert!(load(&file, "3630").is_err());
        let mut corrupt = restored.clone();
        corrupt.sockets.retain(|s| s.id != "in1");
        assert!(a.doc.apply_definition(u, corrupt).is_err());
        a.doc.apply_definition(u, restored).unwrap();
        a.layout.rebuild_device(&a.doc, u.into());
        assert!(a.layout.blocks[&u.into()].size.x > width);
        assert_eq!(a.doc.socket(&e).unwrap().label, "LINE SOURCE A");
        assert_eq!(a.doc.cables, endpoints);
        assert_eq!(Document::studio().device(u).sockets.len(), 4);
        fs::write(&file, b"{\"schema_version\":99}").unwrap();
        assert!(load(&file, u).is_err());
        fs::remove_file(file).unwrap();
    }
    #[test]
    fn editor_discards_draft_and_applies_once() {
        let mut a = App::new(1000, 532);
        a.focus("DL241");
        a.open_editor();
        let controls = a.height - 95;
        a.press(1, p(190., controls as f64), false, false);
        a.press(1, p(680., controls as f64), false, false);
        assert_eq!(a.doc.device("DL241").sockets.len(), 4);
        a.editor_press(1, 970, 18, false, false);
        assert!(a.editor.is_none());
        assert_eq!(a.doc.device("DL241").sockets.len(), 4);
        a.open_editor();
        a.editor_press(1, 190, controls, false, false);
        a.editor_press(1, 680, controls, false, false);
        a.editor_press(1, 100, 55, false, false);
        a.editor_press(1, 700, a.height - 65, false, false);
        assert!(a.editor.is_none());
        assert_eq!(a.doc.device("DL241").sockets.len(), 12);
    }
}
