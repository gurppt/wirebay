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

pub struct Catalog {
    pub entries: Vec<CatalogEntry>,
    pub offset: usize,
    pub selected: Option<usize>,
    pub notice: String,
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
        entries.sort_by(|a, b| a.definition.name.cmp(&b.definition.name));
        self.catalog = Some(Catalog {
            selected: (!entries.is_empty()).then_some(0),
            entries,
            notice,
            offset: 0,
        });
    }

    fn open_catalog_error(&mut self, notice: String) {
        self.catalog = Some(Catalog {
            entries: Vec::new(),
            notice,
            offset: 0,
            selected: None,
        });
    }

    fn catalog_open_selected(&mut self) {
        let Some(cat) = self.catalog.as_ref() else {
            return;
        };
        let Some(entry) = cat.selected.and_then(|index| cat.entries.get(index)) else {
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
        let Some(entry) = cat.selected.and_then(|index| cat.entries.get(index)) else {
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
        match sym {
            0xff1b => self.catalog = None,
            0xff52 | 0xff54 if !cat.entries.is_empty() => {
                let current = cat.selected.unwrap_or(0);
                let next = if sym == 0xff52 {
                    current.saturating_sub(1)
                } else {
                    current.saturating_add(1).min(cat.entries.len() - 1)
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
                (cat.offset + 3).min(cat.entries.len().saturating_sub(rows))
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
            if index < cat.entries.len() {
                cat.selected = Some(index);
                cat.notice = "Modele selectionne. Entree pour editer.".into();
            }
        }
    }
}
