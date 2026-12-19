//! Portable local model copies; codecs are shared with the bitmap editor.
#[cfg(test)]
use std::fs;
use std::path::PathBuf;
#[cfg(test)]
use wirebay::model_library::load_catalog;
pub use wirebay::model_library::{create_model, load, save, save_bay, BayTemplate};

pub(crate) fn directory() -> Result<PathBuf, String> {
    crate::paths::config_directory()
        .map(|base| base.join("devices"))
        .ok_or("Repertoire portable introuvable".into())
}

pub fn path(key: &str) -> Result<PathBuf, String> {
    wirebay::model_library::path(&directory()?, key)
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
        assert!(a.editor.is_some());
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
        assert!(a.editor.is_some());
        assert!(!a.editor.as_ref().unwrap().dirty());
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
