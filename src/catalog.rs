//! Native hardware library. Embedded models and explicit local copies share one picker.
use crate::{
    app::App,
    commands::{Chord, ENTER, ESC},
    document::{Definition, Document},
    editor::Editor,
    layout::{p, Viewport},
    library,
    text_input::{TextField, TextInput},
};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

pub fn catalog_split(width: i32) -> i32 {
    if width >= 720 {
        (width * 56 / 100).clamp(420, width - 300)
    } else {
        width * 56 / 100
    }
}

pub struct CatalogEntry {
    pub key: String,
    pub definition: Definition,
    pub local: bool,
    pub bay: Option<library::BayTemplate>,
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

const CATEGORIES: &[&str] = &[
    "Tous",
    "Patchbays",
    "Consoles",
    "Interfaces",
    "Préamplis",
    "Dynamique",
    "EQ",
    "Effets",
    "Enregistreurs",
    "Destinations",
    "Autres",
    "Mes modèles",
];
impl CatalogEntry {
    fn category(&self) -> &'static str {
        if self.bay.is_some() {
            return "Patchbays";
        }
        match self.key.as_str() {
            "CR1604" => "Consoles",
            "UMC1820" => "Interfaces",
            "PRE73" | "OCTOPRE" => "Préamplis",
            "DL241" | "DPR404" | "DPR504" | "3630" | "5050" => "Dynamique",
            "231SP" => "EQ",
            "MICROVERB" => "Effets",
            "112MK2" => "Enregistreurs",
            key if key.starts_with("generic-sink-") => "Destinations",
            _ => "Autres",
        }
    }
}

pub struct Catalog {
    pub(crate) query: TextInput,
    pub searching: bool,
    category: usize,
    pub visible: Vec<usize>,
    pub entries: Vec<CatalogEntry>,
    pub offset: usize,
    pub selected: Option<usize>,
    pub notice: String,
    last_click: Option<(usize, Instant)>,
}

impl Catalog {
    fn new(entries: Vec<CatalogEntry>, notice: String) -> Self {
        let visible = (0..entries.len()).collect();
        Self {
            query: TextInput::new(String::new(), 64, false),
            searching: false,
            category: 0,
            selected: (!entries.is_empty()).then_some(0),
            entries,
            visible,
            notice,
            offset: 0,
            last_click: None,
        }
    }
    pub fn category_name(&self) -> &str {
        CATEGORIES[self.category]
    }
    pub fn entry(&self) -> Option<&CatalogEntry> {
        self.selected
            .and_then(|i| self.visible.get(i))
            .map(|&i| &self.entries[i])
    }
    pub(crate) fn filter(&mut self) {
        let query = self.query.value.trim().to_lowercase();
        self.visible = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                (self.category == 0
                    || e.category() == self.category_name()
                    || self.category_name() == "Mes modèles" && e.local)
                    && [&e.definition.name, &e.definition.manufacturer, &e.key]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        self.selected = (!self.visible.is_empty()).then_some(0);
        self.offset = 0;
        self.last_click = None;
    }
}

impl App {
    pub fn open_catalog(&mut self) {
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        let notice = match library::list() {
            Ok(keys) => {
                let mut skipped = 0;
                let mut first_error = None;
                for key in keys {
                    match library::path(&key).and_then(|path| library::load_catalog(&path, &key)) {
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
                    bay: Some(crate::library::BayTemplate {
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
        self.catalog = Some(Catalog::new(entries, notice));
    }

    fn catalog_open_selected(&mut self) {
        let Some(cat) = self.catalog.as_ref() else {
            return;
        };
        let Some(entry) = cat.entry() else {
            return;
        };
        if let Some(template) = entry.bay.clone() {
            self.catalog = None;
            self.open_bay_template(template);
            return;
        }
        self.editor = Some(Editor::new(
            None,
            entry.key.clone(),
            entry.definition.clone(),
        ));
        self.catalog = None;
    }

    fn catalog_place_selected(&mut self) {
        let Some(cat) = self.catalog.as_mut() else {
            return;
        };
        let Some(entry) = cat.entry() else {
            return;
        };
        if entry.bay.is_some() {
            self.catalog_open_selected();
            return;
        }

        let name = next_instance_name(&self.doc, &entry.definition.name);
        match self.doc.install(&entry.key, name, entry.definition.clone()) {
            Ok(unit) => {
                self.catalog = None;
                self.place_unit(unit);
            }
            Err(error) => cat.notice = error,
        }
    }

    pub fn catalog_key(&mut self, chord: Chord, sym: u32) {
        let Some(cat) = self.catalog.as_mut() else {
            return;
        };
        cat.last_click = None;
        if cat.searching {
            match chord.key() {
                ESC | ENTER => cat.searching = false,
                _ if cat.query.key(chord, sym) => cat.filter(),
                _ => {}
            }
            return;
        }
        match sym {
            47 => cat.searching = true,
            0xff1b => self.catalog = None,
            0xff52 | 0xff54 if !cat.visible.is_empty() => {
                let current = cat.selected.unwrap_or(0);
                let next = if sym == 0xff52 {
                    current.saturating_sub(1)
                } else {
                    current.saturating_add(1).min(cat.visible.len() - 1)
                };
                cat.selected = Some(next);
                let rows = Editor::rows(self.height);
                if next < cat.offset {
                    cat.offset = next;
                }
                if next >= cat.offset + rows {
                    cat.offset = next + 1 - rows;
                }
            }
            _ if chord.key() == ENTER && chord.modifiers() == 0 => self.catalog_place_selected(),
            _ => (),
        }
    }

    pub fn catalog_press(&mut self, button: u8, x: i32, y: i32, extend: bool) {
        let Some(cat) = self.catalog.as_mut() else {
            return;
        };
        let rows = Editor::rows(self.height);
        let last_click = cat.last_click.take();
        if matches!(button, 4 | 5) {
            cat.offset = if button == 4 {
                cat.offset.saturating_sub(3)
            } else {
                (cat.offset + 3).min(cat.visible.len().saturating_sub(rows))
            };
            return;
        }
        if button != 1 {
            return;
        }
        if y < 38 && x >= self.width - 100 {
            self.catalog = None;
            return;
        }
        let split = catalog_split(self.width);
        if (52..80).contains(&y) && (12..split - 12).contains(&x) {
            cat.searching = x < split - 140;
            if cat.searching {
                self.begin_text_selection(
                    TextField::Catalog,
                    Viewport {
                        x: 22,
                        y: 62,
                        width: split - 170,
                        height: 14,
                    },
                    p(f64::from(x), f64::from(y)),
                    extend,
                );
            } else {
                cat.category = (cat.category + 1) % CATEGORIES.len();
                cat.filter();
            }
            return;
        }
        cat.searching = false;
        let bottom = self.height - 70;
        if (bottom..bottom + 28).contains(&y) {
            if (12..130).contains(&x) {
                self.editor = Some(Editor::new(
                    None,
                    String::new(),
                    Definition::new("Nouveau modele"),
                ));
                self.catalog = None;
            } else if (136..254).contains(&x) {
                self.catalog_open_selected();
            } else if (self.width - 210..self.width - 12).contains(&x) {
                self.catalog_place_selected();
            }
            return;
        }
        let split = catalog_split(self.width);
        if x >= split || y < crate::editor::LIST_Y {
            return;
        }
        let row = ((y - crate::editor::LIST_Y) / crate::editor::ROW_H) as usize;
        if row < rows {
            let index = cat.offset + row;
            if index < cat.visible.len() {
                cat.selected = Some(index);
                let now = Instant::now();
                if !extend {
                    if last_click.is_some_and(|(previous, at)| {
                        previous == index && now.duration_since(at) < Duration::from_millis(350)
                    }) {
                        self.catalog_place_selected();
                    } else {
                        cat.last_click = Some((index, now));
                    }
                }
            }
        }
    }
}

fn next_instance_name(doc: &Document, model: &str) -> String {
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

#[test]
fn search_uses_filtered_indices_and_generic_sinks_have_typed_analog_inputs() {
    let mut app = App::with_document(1024, 600, Document::empty());
    app.open_catalog();
    app.catalog_key(Chord::new('/' as u32, 0), '/' as u32);
    for c in "moniteur".chars() {
        app.catalog_key(Chord::new(c as u32, 0), c as u32);
    }
    let cat = app.catalog.as_ref().unwrap();
    let d = &cat.entry().unwrap().definition;
    assert_eq!(cat.visible.len(), 1);
    assert_eq!(
        d.sockets[0].connector_kind(),
        crate::document::ConnectorKind::XlrFemale
    );
    app.catalog_key(Chord::new(0xff0d, 0), 0xff0d);
    app.catalog_key(Chord::new(0xff0d, 0), 0xff0d);
    assert!(app.editor.is_none());
    assert!(app.catalog.is_none());
    let unit = app.doc.units().next().unwrap();
    assert_eq!(app.doc.name(unit), "Moniteur actif");
    assert_eq!(
        app.doc.device(unit).unwrap().sockets[0].connector_kind(),
        crate::document::ConnectorKind::XlrFemale
    );
}

#[test]
fn placing_a_model_directly_names_selects_and_keeps_each_instance_visible() {
    fn entry() -> CatalogEntry {
        let mut definition = analog_input("Amplificateur", 2, "TRS");
        definition.name = "Amplificateur analogue ".repeat(6);
        CatalogEntry {
            key: "ampli-local".into(),
            definition,
            local: true,
            bay: None,
        }
    }

    let mut app = App::with_document(1024, 600, Document::empty());
    let before = app.camera;
    app.catalog = Some(Catalog::new(vec![entry()], String::new()));
    app.catalog_press(1, 900, 544, false);
    let crate::app::Selection::Unit(first) = app.sel else {
        panic!("le modèle placé doit être sélectionné");
    };
    assert!(app.catalog.is_none());
    assert!(app.editor.is_none());

    app.catalog = Some(Catalog::new(vec![entry()], String::new()));
    let row = crate::editor::LIST_Y + 5;
    app.catalog_press(1, 40, row, false);
    assert_eq!(app.doc.count(), 1);
    app.catalog_press(1, 40, row, false);
    let crate::app::Selection::Unit(second) = app.sel else {
        panic!("le second modèle doit être sélectionné");
    };
    assert_ne!(first, second);
    assert_eq!(app.doc.count(), 2);
    assert!(app.catalog.is_none());
    assert!(app.editor.is_none());
    assert_ne!(app.doc.name(first), app.doc.name(second));
    for unit in [first, second] {
        assert!(app.doc.name(unit).chars().count() <= 120);
        assert_eq!(app.doc.instance(unit).unwrap().library_key, "ampli-local");
        let block = &app.layout.blocks[&unit];
        assert!(before.viewport.contains(before.screen(block.pos)));
        assert!(before
            .viewport
            .contains(before.screen(block.pos + block.size)));
    }
    assert!(app.camera.viewport == before.viewport);
    assert_eq!(app.camera.origin, before.origin);
    assert_eq!(app.camera.zoom, before.zoom);
    assert_ne!(
        app.layout.blocks[&first].pos,
        app.layout.blocks[&second].pos
    );

    app.undo(false);
    assert_eq!(app.doc.count(), 1);
    assert!(app.doc.instance(second).is_none());
    app.undo(true);
    assert_eq!(app.doc.count(), 2);

    app.catalog = Some(Catalog::new(vec![entry()], String::new()));
    app.catalog_press(1, 180, 544, false);
    assert_eq!(app.doc.count(), 2);
    assert!(app.editor.is_some());
}

#[test]
fn placing_a_library_patchbay_still_opens_its_configuration() {
    let mut app = App::with_document(1024, 600, Document::empty());
    let config = crate::document::bay::BayConfig::reference_models()
        .next()
        .unwrap();
    let model_id = config.model_id.clone();
    app.catalog = Some(Catalog::new(
        vec![CatalogEntry {
            key: model_id.clone(),
            definition: config.definition(),
            local: true,
            bay: Some(library::BayTemplate {
                config,
                horizontal: true,
                color: None,
            }),
        }],
        String::new(),
    ));
    app.catalog_key(Chord::new(ENTER, 0), ENTER);
    assert_eq!(app.doc.count(), 0);
    assert!(app.editor.is_none());
    assert!(app.catalog.is_none());
    let panel = app.bay_dialog.unwrap();
    assert_eq!(panel.config.model_id, model_id);
    assert_eq!(panel.config.alias, "PB01");
}

#[test]
fn direct_installation_preserves_a_valid_project_with_a_custom_technical_alias() {
    let mut app = App::with_document(1024, 600, Document::empty());
    let mut config = crate::document::bay::BayConfig::new("Patchbay".into(), 4);
    config.alias = "M-02".into();
    let bay = app.doc.install_bay_config(config).unwrap();
    app.place_unit(bay);
    app.catalog = Some(Catalog::new(
        vec![CatalogEntry {
            key: "moniteur".into(),
            definition: analog_input("Moniteur actif", 1, "XLRF"),
            local: false,
            bay: None,
        }],
        String::new(),
    ));
    app.catalog_key(Chord::new(ENTER, 0), ENTER);
    let crate::app::Selection::Unit(device) = app.sel else {
        panic!("le modèle placé doit être sélectionné");
    };
    assert_eq!(app.doc.alias(bay), "M-02");
    assert_ne!(app.doc.alias(device), app.doc.alias(bay));

    let path = std::env::temp_dir().join(format!(
        "wirebay-catalog-alias-{}.wirebay.json",
        std::process::id()
    ));
    app.project().save(&path, false).unwrap();
    let saved = wirebay::document::project::Project::load(&path).unwrap();
    assert_eq!(saved.document.count(), 2);
    assert_eq!(saved.document.alias(device), app.doc.alias(device));
    std::fs::remove_file(path).unwrap();
}
