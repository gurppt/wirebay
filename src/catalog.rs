//! Native hardware library. Embedded models and explicit local copies share one picker.
use crate::{
    app::App,
    document::{Definition, Document},
    editor::{Editor, Field},
    library,
};
use std::collections::BTreeSet;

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
    pub query: String,
    pub searching: bool,
    category: usize,
    pub visible: Vec<usize>,
    pub entries: Vec<CatalogEntry>,
    pub offset: usize,
    pub selected: Option<usize>,
    pub notice: String,
}

impl Catalog {
    fn new(entries: Vec<CatalogEntry>, notice: String) -> Self {
        let visible = (0..entries.len()).collect();
        Self {
            query: String::new(),
            searching: false,
            category: 0,
            selected: (!entries.is_empty()).then_some(0),
            entries,
            visible,
            notice,
            offset: 0,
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
    fn filter(&mut self) {
        let query = self.query.trim().to_lowercase();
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
    }
}

impl App {
    pub fn open_catalog(&mut self) {
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        let notice = match library::list() {
            Ok(keys) => {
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
                        Err(error) => return self.open_catalog_error(error),
                    }
                }
                "Choisir un modele, puis Editer ou Placer dans le studio.".into()
            }
            Err(error) => error,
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
        // User-editable analogue templates. No implicit computer or digital connection.
        for (key, name, channels, connector) in [
            ("generic-sink-monitor", "Moniteur actif", 1, "XLRF"),
            ("generic-sink-recorder", "Enregistreur analogique", 2, "TRS"),
            ("generic-sink-amp", "Entrée ampli", 2, "TRS"),
        ] {
            if seen.insert(key.into()) {
                let mut definition = Definition::new(name);
                definition
                    .add_series("IN", channels, crate::document::Role::Input, connector)
                    .expect("fixed analog template");
                entries.push(CatalogEntry {
                    key: key.into(),
                    definition,
                    local: false,
                    bay: None,
                });
            }
        }
        entries.sort_by(|a, b| a.definition.name.cmp(&b.definition.name));
        self.catalog = Some(Catalog::new(entries, notice));
    }

    fn open_catalog_error(&mut self, notice: String) {
        self.catalog = Some(Catalog::new(Vec::new(), notice));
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
        let Some(cat) = self.catalog.as_ref() else {
            return;
        };
        let Some(entry) = cat.entry() else {
            return;
        };
        if entry.bay.is_some() {
            self.catalog_open_selected();
            return;
        }
        let mut editor = Editor::new(None, entry.key.clone(), entry.definition.clone());
        editor.start(Field::InstanceName);
        editor.input = format!("{} {}", editor.draft.name, self.doc.count() + 1);
        editor.notice = "Nom de l'exemplaire, puis Entree pour le placer.".into();
        self.editor = Some(editor);
        self.catalog = None;
    }

    pub fn catalog_key(&mut self, sym: u32) {
        let Some(cat) = self.catalog.as_mut() else {
            return;
        };
        if cat.searching {
            match sym {
                0xff1b | 0xff0d | 0xff8d => cat.searching = false,
                0xff08 => {
                    cat.query.pop();
                    cat.filter();
                }
                _ => {
                    if let Some(c) =
                        crate::commands::character(sym).filter(|_| cat.query.chars().count() < 64)
                    {
                        cat.query.push(c);
                        cat.filter();
                    }
                }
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
            0xff0d | 0xff8d => self.catalog_open_selected(),
            _ => (),
        }
    }

    pub fn catalog_press(&mut self, button: u8, x: i32, y: i32) {
        let Some(cat) = self.catalog.as_mut() else {
            return;
        };
        let rows = Editor::rows(self.height);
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
            if !cat.searching {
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
            } else if x >= self.width - 210 {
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
                cat.notice = "Modele selectionne. Entree pour editer.".into();
            }
        }
    }
}

#[test]
fn search_uses_filtered_indices_and_generic_sinks_have_typed_analog_inputs() {
    let mut app = App::with_document(1024, 600, Document::empty());
    app.open_catalog();
    app.catalog_key('/' as u32);
    for c in "moniteur".chars() {
        app.catalog_key(c as u32);
    }
    let cat = app.catalog.as_ref().unwrap();
    let d = &cat.entry().unwrap().definition;
    assert_eq!(cat.visible.len(), 1);
    assert_eq!(
        d.sockets[0].connector_kind(),
        crate::document::ConnectorKind::XlrFemale
    );
    app.catalog_key(0xff0d);
    app.catalog_key(0xff0d);
    assert_eq!(app.editor.unwrap().draft.name, "Moniteur actif");
}
