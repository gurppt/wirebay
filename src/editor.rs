//! Hardware editor for the active installation. Draft changes are explicit.
use crate::instance::UnitId;
use crate::{
    app::{App, Selection},
    document::{Definition, Role},
    library,
};
#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Name,
    Label,
    Group,
    Series,
    Count,
    InstanceName,
    RenameInstance,
    LibraryKey,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    Definition,
    Connectors,
    Routing,
}
pub const ROW_H: i32 = 19;
pub const PORT_ROW_H: i32 = if crate::layout::CONNECTOR_SIZE + 2 > ROW_H {
    crate::layout::CONNECTOR_SIZE + 2
} else {
    ROW_H
};
pub const LIST_Y: i32 = 110;
pub const CONNECTORS: [&str; 5] = ["TRS", "TS", "XLRF", "XLRM", "RCA (genre a verifier)"];
pub struct Editor {
    pub tab: EditorTab,
    pub relations: Option<crate::relations::RelationEditor>,
    pub target: Option<UnitId>,
    pub library_key: String,
    pub draft: Definition,
    pub index: usize,
    pub selected: std::collections::BTreeSet<usize>,
    pub port_tools: bool,
    pub series_tools: bool,
    pub scroll: usize,
    pub field: Option<Field>,
    pub input: String,
    pub series: String,
    pub count: usize,
    pub role: Role,
    pub connector: usize,
    pub notice: String,
}
impl Editor {
    pub fn new(target: Option<UnitId>, library_key: String, draft: Definition) -> Self {
        Self {
            tab: EditorTab::Connectors,
            selected: (0..draft.sockets.len().min(1)).collect(),
            port_tools: false,
            series_tools: false,
            target,
            library_key,
            draft,
            relations: None,
            index: 0,
            scroll: 0,
            field: None,
            input: String::new(),
            series: "LINE".into(),
            count: 8,
            role: Role::Input,
            connector: 0,
            notice: "Choisir une prise ou ajouter une serie.".into(),
        }
    }
    pub fn rows(height: i32) -> usize {
        ((height - LIST_Y - 190) / ROW_H).max(1) as usize
    }
    pub fn port_rows(height: i32) -> usize {
        ((height - LIST_Y - 190) / PORT_ROW_H).max(1) as usize
    }
    pub fn start(&mut self, field: Field) {
        let socket = self
            .selected
            .first()
            .and_then(|&i| self.draft.sockets.get(i));
        self.input = match field {
            Field::Name => self.draft.name.clone(),
            Field::Label => socket.map(|s| s.label.clone()).unwrap_or_default(),
            Field::Group => socket.map(|s| s.group.clone()).unwrap_or_default(),
            Field::Series => self.series.clone(),
            Field::Count => self.count.to_string(),
            Field::InstanceName | Field::RenameInstance => String::new(),
            Field::LibraryKey => self.draft.name.clone(),
        };
        self.field = Some(field);
        self.notice = "Saisir le texte. Ctrl+A efface, Entree accepte, Echap annule.".into();
    }
    fn finish_field(&mut self) {
        let value = self.input.trim();
        if value.is_empty() {
            self.notice = "Valeur vide".into();
            return;
        }
        match self.field {
            Some(Field::Name) => self.draft.name = value.into(),
            Some(Field::Group) => {
                for &i in &self.selected {
                    self.draft.sockets[i].group = value.into();
                }
            }
            Some(Field::Label) => {
                for (n, &i) in self.selected.iter().enumerate() {
                    self.draft.sockets[i].label = if self.selected.len() == 1 {
                        value.into()
                    } else {
                        format!("{value} {:02}", n + 1)
                    };
                }
            }
            Some(Field::Series) => self.series = value.into(),
            Some(Field::Count) => match value.parse::<usize>() {
                Ok(n @ 1..=256) => self.count = n,
                _ => {
                    self.notice = "Choisir de 1 a 256 prises par operation".into();
                    return;
                }
            },
            Some(Field::InstanceName | Field::RenameInstance | Field::LibraryKey) => return,
            None => (),
        }
        self.field = None;
        self.notice = "Brouillon modifie".into();
    }
    pub fn key(&mut self, sym: u32, ctrl: bool) -> bool {
        if self.field.is_none() {
            return false;
        }
        match sym {
            0xff1b => {
                self.field = None;
                self.notice = "Saisie annulee".into()
            }
            0xff0d | 0xff8d => self.finish_field(),
            0xff08 => {
                self.input.pop();
            }
            0x61 | 0x41 if ctrl => self.input.clear(),
            _ if !ctrl => {
                if let Some(c) = crate::commands::character(sym) {
                    self.input.push(c);
                }
            }
            _ => (),
        }
        true
    }
}
pub const BUTTON_H: i32 = 27;
impl App {
    pub fn editor_key(&mut self, sym: u32, ctrl: bool) {
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        if ed.field == Some(Field::RenameInstance) && matches!(sym, 0xff0d | 0xff8d) {
            let unit = ed.target.unwrap();
            match self.doc.rename(unit, &ed.input) {
                Ok(()) => {
                    ed.field = None;
                    self.editor = None;
                    self.focus(unit);
                }
                Err(error) => ed.notice = error,
            }
        } else if ed.field == Some(Field::LibraryKey) && matches!(sym, 0xff0d | 0xff8d) {
            let key = ed.input.trim();
            let result = library::path(key).and_then(|path| {
                if path.exists() && key != ed.library_key {
                    return Err("Nom deja utilise. Choisir un autre nom.".into());
                }
                library::save(&path, key, &ed.draft)
            });
            match result {
                Ok(()) => {
                    ed.library_key = key.into();
                    ed.field = None;
                    ed.notice = "Copie enregistree".into();
                }
                Err(error) => ed.notice = error,
            }
        } else if ed.field == Some(Field::InstanceName) && matches!(sym, 0xff0d | 0xff8d) {
            match self
                .doc
                .install(&ed.library_key, ed.input.clone(), ed.draft.clone())
            {
                Ok(u) => {
                    self.editor = None;
                    self.place_unit(u);
                }
                Err(message) => ed.notice = message,
            }
        } else if !ed.key(sym, ctrl) && sym == 0xff1b {
            self.editor = None;
        }
    }
    pub fn open_editor(&mut self) {
        if let Selection::Unit(u) = self.sel {
            if let Some(instance) = self.doc.instance(u).filter(|_| !self.doc.is_bay(u)) {
                self.editor = Some(Editor::new(
                    Some(u),
                    instance.library_key.clone(),
                    instance.definition.clone(),
                ));
                return;
            }
        }
        self.open_catalog();
    }
    pub fn editor_press(&mut self, button: u8, x: i32, y: i32, shift: bool, ctrl: bool) {
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        let rows = if ed.relations.is_some() {
            Editor::rows(self.height)
        } else {
            Editor::port_rows(self.height)
        };
        let len = match &ed.relations {
            None => ed.draft.sockets.len(),
            Some(r) if r.page == crate::relations::RelationPage::List => ed.draft.relations.len(),
            Some(r) => r.choices(&ed.draft).count(),
        };
        let scroll = ed
            .relations
            .as_mut()
            .map(|r| &mut r.scroll)
            .unwrap_or(&mut ed.scroll);
        if matches!(button, 4 | 5) {
            *scroll = if button == 4 {
                scroll.saturating_sub(3)
            } else {
                (*scroll + 3).min(len.saturating_sub(rows))
            };
            return;
        }
        if button != 1 {
            return;
        }
        if y < 38 && x >= self.width - 100 {
            self.editor = None;
            return;
        }
        if ed.field.is_some() {
            ed.finish_field();
            if ed.field.is_some() {
                return;
            }
        }
        if (44..72).contains(&y) {
            let tab = ((x - 12).max(0) * 3 / (self.width - 24).max(1)).clamp(0, 2);
            ed.tab = [
                EditorTab::Definition,
                EditorTab::Connectors,
                EditorTab::Routing,
            ][tab as usize];
            ed.relations = (ed.tab == EditorTab::Routing).then(Default::default);
            ed.port_tools = false;
            ed.series_tools = false;
            return;
        }
        if ed.tab == EditorTab::Definition {
            if (116..144).contains(&y) {
                ed.start(Field::Name);
                return;
            }
            let action_y = self.height - 70;
            if (action_y..action_y + 28).contains(&y) {
                let index = (x - 12).max(0) / ((self.width - 32) / 5 + 2);
                match index {
                    0 => match library::path(&ed.library_key)
                        .and_then(|p| library::load(&p, &ed.library_key))
                    {
                        Ok(d) => {
                            ed.draft = d;
                            ed.notice = "Copie locale rechargee".into();
                        }
                        Err(e) => ed.notice = e,
                    },
                    1 if ed.library_key.is_empty() => ed.start(Field::LibraryKey),
                    1 => match library::path(&ed.library_key)
                        .and_then(|p| library::save(&p, &ed.library_key, &ed.draft))
                    {
                        Ok(()) => ed.notice = "Modele enregistre".into(),
                        Err(e) => ed.notice = e,
                    },
                    2 => ed.start(Field::LibraryKey),
                    3 => {
                        let Some(u) = ed.target else {
                            ed.notice =
                                "Ce brouillon n'est pas encore une instance du studio".into();
                            return;
                        };
                        if self.history.compatible(&self.doc, u, &ed.draft)
                            && self.doc.apply_definition(u, ed.draft.clone()).is_ok()
                        {
                            self.layout.rebuild_device(&self.doc, u);
                            self.editor = None;
                            self.refresh_signal();
                            self.focus(u);
                        } else {
                            ed.notice =
                                "Definition incompatible avec le cablage ou l'historique".into();
                        }
                    }
                    4 => {
                        ed.start(Field::InstanceName);
                        ed.input = format!("{} {}", ed.draft.name, self.doc.count() + 1);
                    }
                    _ => (),
                }
            }
            return;
        }
        if y < LIST_Y {
            return;
        }
        if let Some(r) = &mut ed.relations {
            if x < self.width - 220 {
                let row = ((y - LIST_Y) / ROW_H) as usize;
                if row < rows {
                    r.pick(&ed.draft, row + r.scroll);
                }
            } else {
                let n = ((y - LIST_Y) / BUTTON_H) as usize;
                if n == 5 {
                    ed.relations = None;
                    ed.notice = "Editeur de ports".into();
                } else {
                    ed.notice = r
                        .action(&mut ed.draft, n)
                        .err()
                        .unwrap_or_else(|| "Chemins du brouillon".into());
                }
            }
            return;
        }
        if y < self.height - 100 {
            let row = (y - LIST_Y) / PORT_ROW_H;
            if row >= 0 && (row as usize) < rows {
                ed.select_ports(ed.scroll + row as usize, shift, ctrl);
            }
            return;
        }
        let actions = 6;
        let bw = (self.width - 30) / actions;
        let index = ((x - 12).max(0) / (bw + 1)) as usize;
        if ed.port_tools {
            ed.port_action(index);
            return;
        }
        if ed.series_tools {
            match index {
                0 => ed.start(Field::Series),
                1 => ed.start(Field::Count),
                2 => {
                    ed.role = if ed.role == Role::Input {
                        Role::Output
                    } else {
                        Role::Input
                    }
                }
                3 => ed.connector = (ed.connector + 1) % CONNECTORS.len(),
                4 => {
                    let first = len;
                    match ed.draft.add_series(
                        &ed.series,
                        ed.count,
                        ed.role,
                        CONNECTORS[ed.connector],
                    ) {
                        Ok(()) => {
                            ed.index = first;
                            ed.selected = (first..ed.draft.sockets.len()).collect();
                            ed.scroll = first.min(ed.draft.sockets.len().saturating_sub(rows));
                            ed.series_tools = false;
                            ed.notice = format!("{} prises ajoutees au brouillon", ed.count);
                        }
                        Err(e) => ed.notice = e,
                    }
                }
                5 => ed.series_tools = false,
                _ => (),
            }
            return;
        }
        match index {
            0 => {
                ed.count = 1;
                ed.series_tools = true;
                ed.notice = "Configurer cette prise, puis l'ajouter au modele.".into();
            }
            1 => {
                ed.series_tools = true;
                ed.notice = "Configurer la serie, puis l'ajouter au modele.".into();
            }
            2 => {
                ed.port_tools = true;
                ed.notice = "Outils des prises selectionnees".into();
            }
            3 => {
                ed.port_action(4);
            }
            4 | 5 => {
                ed.notice = "Reordonnancement des prises : prochain sous-lot M2.".into();
            }
            _ => (),
        }
    }
}
