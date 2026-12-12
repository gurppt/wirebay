//! Hardware editor for the active installation. Draft changes are explicit.
use crate::instance::UnitId;
use crate::{
    app::{App, Selection},
    document::{Definition, Role},
    library,
};
use crate::{
    commands::{Chord, CTRL, ENTER, ESC},
    text_input::{TextField, TextInput},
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
    Condition,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EditorTab {
    Definition,
    Connectors,
    Routing,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorConfirm {
    Close,
    Reload,
}

pub const MODEL_ACTIONS: [&str; 5] = [
    "Recharger",
    "Enregistrer",
    "Enregistrer sous…",
    "Appliquer",
    "Installer",
];

pub fn model_button(width: i32, height: i32, index: usize) -> crate::layout::Viewport {
    let bw = (width - 32) / 5;
    crate::layout::Viewport {
        x: 12 + index as i32 * (bw + 2),
        y: height - 70,
        width: bw,
        height: 28,
    }
}

pub fn preview_bounds(width: i32, height: i32) -> crate::layout::Viewport {
    let x = width * 62 / 100;
    crate::layout::Viewport {
        x,
        y: 82,
        width: width - x - 12,
        height: height - 216,
    }
}

pub fn preview_swatch(area: crate::layout::Viewport, index: usize) -> crate::layout::Viewport {
    crate::layout::Viewport {
        x: area.x + 8 + index as i32 * 22,
        y: area.y + 25,
        width: 18,
        height: 14,
    }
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
    baseline: Definition,
    applied_color: Option<usize>,
    confirmation: Option<EditorConfirm>,
    pub color: Option<usize>,
    pub index: usize,
    pub selected: std::collections::BTreeSet<usize>,
    pub port_tools: bool,
    pub series_tools: bool,
    pub scroll: usize,
    pub field: Option<Field>,
    pub(crate) input: TextInput,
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
            baseline: draft.clone(),
            applied_color: None,
            confirmation: None,
            draft,
            color: None,
            relations: None,
            index: 0,
            scroll: 0,
            field: None,
            input: TextInput::default(),
            series: "LINE".into(),
            count: 8,
            role: Role::Input,
            connector: 0,
            notice: "Choisir une prise ou ajouter une serie.".into(),
        }
    }
    pub fn dirty(&self) -> bool {
        self.draft != self.baseline || self.target.is_some() && self.color != self.applied_color
    }
    fn reset_rows(&mut self) {
        self.index = 0;
        self.selected = (0..self.draft.sockets.len().min(1)).collect();
        self.scroll = 0;
        if let Some(routes) = &mut self.relations {
            *routes = Default::default();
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
        let input = match field {
            Field::Name => self.draft.name.clone(),
            Field::Label => socket.map(|s| s.label.clone()).unwrap_or_default(),
            Field::Group => socket.map(|s| s.group.clone()).unwrap_or_default(),
            Field::Series => self.series.clone(),
            Field::Count => self.count.to_string(),
            Field::InstanceName | Field::RenameInstance => String::new(),
            Field::LibraryKey => self.draft.name.clone(),
            Field::Condition => self
                .relations
                .as_ref()
                .map(|r| r.condition.clone())
                .unwrap_or_default(),
        };
        self.input = TextInput::new(input, 120, false);
        self.field = Some(field);
        self.notice = "Ctrl+A : sélectionner / Entrée : accepter / Échap : annuler".into();
    }
    fn finish_field(&mut self) {
        if self.field.is_none() {
            return;
        }
        let value = self.input.value.trim();
        if value.is_empty() && self.field != Some(Field::Condition) {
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
            Some(Field::Condition) => {
                if let Some(routes) = &mut self.relations {
                    routes.condition = value.into();
                }
            }
            None => (),
        }
        self.field = None;
        self.notice = "Brouillon modifie".into();
    }
    pub fn key(&mut self, chord: Chord, sym: u32) -> bool {
        if self.field.is_none() {
            return false;
        }
        match chord.key() {
            ESC => {
                self.field = None;
                self.notice = "Saisie annulée".into();
            }
            ENTER => self.finish_field(),
            _ => {
                self.input.key(chord, sym);
            }
        }
        true
    }

    pub(crate) fn field_area(&self, width: i32, height: i32) -> crate::layout::Viewport {
        let baseline = height
            - if self.tab == EditorTab::Connectors {
                122
            } else {
                94
            };
        crate::layout::Viewport {
            x: 28,
            y: baseline - 9,
            width: width - 56,
            height: 14,
        }
    }
}
pub const BUTTON_H: i32 = 27;
impl App {
    fn editor_action(&mut self, action: usize) {
        let Some(mut ed) = self.editor.take() else {
            return;
        };
        match action {
            0 => {
                if ed.dirty() && ed.confirmation != Some(EditorConfirm::Reload) {
                    ed.confirmation = Some(EditorConfirm::Reload);
                    ed.notice =
                        "Brouillon modifié / Cliquer à nouveau sur Recharger pour l’écarter".into();
                    self.editor = Some(ed);
                    return;
                }
                let loaded = library::path(&ed.library_key)
                    .and_then(|path| library::load(&path, &ed.library_key))
                    .or_else(|error| {
                        if library::path(&ed.library_key).is_ok_and(|path| path.exists()) {
                            return Err(error);
                        }
                        self.doc
                            .device(ed.target.ok_or(error.clone())?)
                            .cloned()
                            .ok_or(error)
                    });
                match loaded {
                    Ok(model) => {
                        ed.baseline = model.clone();
                        ed.draft = model;
                        ed.color = ed.applied_color;
                        ed.reset_rows();
                        ed.notice = "Définition rechargée".into();
                    }
                    Err(error) => ed.notice = error,
                }
            }
            1 if !ed.library_key.is_empty() => {
                let saved = library::path(&ed.library_key).and_then(|path| {
                    if path.exists() {
                        library::load(&path, &ed.library_key)?;
                        library::save(&path, &ed.library_key, &ed.draft)
                    } else {
                        library::create_model(&path, &ed.library_key, &ed.draft)
                    }
                });
                match saved {
                    Ok(()) => {
                        ed.baseline = ed.draft.clone();
                        ed.notice = "Modèle enregistré / Appliquer pour modifier le studio".into();
                    }
                    Err(error) => ed.notice = error,
                }
            }
            1 | 2 => {
                ed.start(Field::LibraryKey);
                let input = if ed.library_key.is_empty() {
                    ed.draft.name.clone()
                } else {
                    format!("{} copie", ed.library_key)
                };
                ed.input = TextInput::new(input, 120, false);
            }
            3 => {
                let result = ed
                    .target
                    .ok_or_else(|| "Installer un exemplaire pour appliquer ce brouillon".to_owned())
                    .and_then(|unit| self.apply_hardware(unit, ed.draft.clone(), ed.color));
                match result {
                    Ok(()) => {
                        ed.baseline = ed.draft.clone();
                        ed.applied_color = ed.color;
                        ed.notice =
                            "Instance mise à jour / Enregistrer l’installation pour la conserver"
                                .into();
                    }
                    Err(error) => ed.notice = error,
                }
            }
            4 => {
                ed.start(Field::InstanceName);
                ed.input = TextInput::new(
                    format!("{} {}", ed.draft.name, self.doc.count() + 1),
                    120,
                    false,
                );
            }
            _ => (),
        }
        ed.confirmation = None;
        self.editor = Some(ed);
    }

    fn close_editor(&mut self) {
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        if ed.dirty() && ed.confirmation != Some(EditorConfirm::Close) {
            ed.confirmation = Some(EditorConfirm::Close);
            ed.notice = "Brouillon modifié / Fermer de nouveau pour ignorer les changements".into();
        } else {
            self.editor = None;
        }
    }

    pub fn editor_key(&mut self, chord: Chord, sym: u32) {
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        if sym != 0xff1b {
            ed.confirmation = None;
        }
        if chord.modifiers() & CTRL != 0 && chord.key() == b'z' as u32 && ed.field.is_none() {
            if let Some(routes) = &mut ed.relations {
                if let Some(previous) = routes.undo.pop() {
                    ed.draft.relations = previous;
                    routes.selected = None;
                    routes.from = None;
                    routes.to = None;
                    ed.notice = "Dernière modification du routage annulée".into();
                }
            }
            return;
        }
        if let Some(r) = ed
            .relations
            .as_mut()
            .filter(|_| sym == 0xffff && ed.field.is_none())
        {
            let _ = r.action(&mut ed.draft, 4);
        } else if ed.field == Some(Field::RenameInstance) && matches!(sym, 0xff0d | 0xff8d) {
            let unit = ed.target.unwrap();
            match self.doc.rename(unit, &ed.input.value) {
                Ok(()) => {
                    ed.field = None;
                    self.editor = None;
                    self.select_unit(unit);
                }
                Err(error) => ed.notice = error,
            }
        } else if ed.field == Some(Field::LibraryKey) && matches!(sym, 0xff0d | 0xff8d) {
            let key = ed.input.value.trim();
            let result =
                library::path(key).and_then(|path| library::create_model(&path, key, &ed.draft));
            match result {
                Ok(()) => {
                    ed.library_key = key.into();
                    ed.field = None;
                    ed.baseline = ed.draft.clone();
                    ed.notice = "Copie enregistrée".into();
                }
                Err(error) => ed.notice = error,
            }
        } else if ed.field == Some(Field::InstanceName) && matches!(sym, 0xff0d | 0xff8d) {
            match self
                .doc
                .install(&ed.library_key, ed.input.value.clone(), ed.draft.clone())
            {
                Ok(u) => {
                    if let Some(color) = ed.color {
                        self.module_colors.insert(u, color);
                    }
                    ed.field = None;
                    ed.baseline = ed.draft.clone();
                    ed.applied_color = ed.color;
                    ed.notice = "Module installé dans le studio".into();
                    self.place_unit(u);
                }
                Err(message) => ed.notice = message,
            }
        } else if !ed.key(chord, sym) && sym == 0xff1b {
            self.close_editor();
        }
    }
    pub fn open_editor(&mut self) {
        if let Selection::Unit(u) = self.sel {
            if self.doc.is_bay(u) {
                self.open_bay_dialog(Some(u));
                return;
            }
            if let Some(instance) = self.doc.instance(u).filter(|_| !self.doc.is_bay(u)) {
                let mut editor = Editor::new(
                    Some(u),
                    instance.library_key.clone(),
                    instance.definition.clone(),
                );
                editor.color = self.module_colors.get(&u).copied();
                editor.applied_color = editor.color;
                self.editor = Some(editor);
                return;
            }
        }
        self.open_catalog();
    }
    pub(crate) fn editor_preview(
        &self,
        ed: &Editor,
    ) -> (crate::layout::Block, crate::layout::Camera) {
        use crate::layout::{p, Block, Camera};
        let area = if ed.tab == EditorTab::Routing {
            crate::layout::Viewport {
                x: self.width * 38 / 100,
                y: 82,
                width: self.width * 62 / 100 - 227,
                height: self.height - 166,
            }
        } else {
            preview_bounds(self.width, self.height)
        };
        let unit = ed.target.unwrap_or(UnitId(0));
        let horizontal = ed
            .target
            .is_none_or(|id| self.layout.blocks[&id].horizontal);
        let name = ed
            .target
            .map_or(ed.draft.name.as_str(), |id| self.doc.name(id));
        let block = Block::from_definition(&ed.draft, 0, unit, name, p(0., 0.), horizontal, false);
        let mut camera = Camera::new(area);
        camera.zoom = (f64::from(area.width - 32) / block.size.x)
            .min(f64::from(area.height - 70) / block.size.y)
            .clamp(0.06, 2.);
        camera.origin = p(
            (block.size.x - f64::from(area.width) / camera.zoom) * 0.5,
            (block.size.y - f64::from(area.height + 16) / camera.zoom) * 0.5,
        );
        (block, camera)
    }

    fn editor_route_at(&self, at: crate::layout::P) -> Option<(String, Role)> {
        let ed = self.editor.as_ref()?;
        let (block, camera) = self.editor_preview(ed);
        if !camera.viewport.contains(at) {
            return None;
        }
        block
            .pins
            .iter()
            .filter_map(|pin| {
                let socket = ed
                    .draft
                    .sockets
                    .iter()
                    .find(|socket| socket.id == pin.end.socket)?;
                if !matches!(socket.role, Role::Input | Role::Output) {
                    return None;
                }
                let delta = camera.screen(pin.offset) - at;
                let distance = delta.x.hypot(delta.y);
                (distance <= 8.).then_some((socket, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(socket, _)| (socket.id.clone(), socket.role))
    }

    fn pick_editor_route(&mut self, at: crate::layout::P, release: bool) {
        let port = self.editor_route_at(at);
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        let Some(routes) = &mut ed.relations else {
            return;
        };
        if release && !std::mem::take(&mut routes.drag_from) {
            return;
        }
        if let Some((id, role)) = port {
            let before = ed.draft.relations.len();
            match routes.pick_port(&mut ed.draft, &id, role, release) {
                Ok(()) if ed.draft.relations.len() != before => {
                    ed.notice =
                        "Chemin ajouté / Appliquer au studio ou Enregistrer le modèle".into()
                }
                Ok(()) => (),
                Err(error) => ed.notice = error,
            }
        }
    }

    pub(crate) fn release_editor_route(&mut self, at: crate::layout::P) {
        if self
            .editor
            .as_ref()
            .and_then(|ed| ed.relations.as_ref())
            .is_some_and(|routes| routes.drag_from)
        {
            self.pick_editor_route(at, true);
        }
    }

    pub fn editor_press(&mut self, button: u8, x: i32, y: i32, shift: bool, ctrl: bool) {
        let at = crate::layout::p(f64::from(x), f64::from(y));
        if button == 1 {
            if let Some(area) = self
                .editor
                .as_ref()
                .filter(|ed| ed.field.is_some())
                .map(|ed| ed.field_area(self.width, self.height))
                .filter(|area| area.contains(at))
            {
                self.begin_text_selection(TextField::Editor, area, at, shift);
                return;
            }

            if y < 38 && x >= self.width - 100 {
                self.close_editor();
                return;
            }
            if let Some(index) = (0..MODEL_ACTIONS.len())
                .find(|&index| model_button(self.width, self.height, index).contains(at))
            {
                if let Some(ed) = self.editor.as_mut() {
                    ed.finish_field();
                    if ed.field.is_some() {
                        return;
                    }
                }
                self.editor_action(index);
                return;
            }
        }
        if let Some(ed) = self.editor.as_mut() {
            ed.confirmation = None;
        }
        if button == 1 && preview_bounds(self.width, self.height).contains(at) {
            if let Some(ed) = self
                .editor
                .as_ref()
                .filter(|ed| ed.tab == EditorTab::Connectors && ed.field.is_none())
            {
                let area = preview_bounds(self.width, self.height);
                if let Some(color) = (0..10).find(|&index| preview_swatch(area, index).contains(at))
                {
                    self.editor.as_mut().unwrap().color = Some(color);
                    return;
                }
                let (block, camera) = self.editor_preview(ed);
                let pick = block
                    .pins
                    .iter()
                    .enumerate()
                    .filter_map(|(i, pin)| {
                        let delta = camera.screen(pin.offset) - at;
                        let distance = delta.x.hypot(delta.y);
                        (distance <= 8.).then_some((i, distance))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((index, _)) = pick {
                    let ed = self.editor.as_mut().unwrap();
                    ed.select_ports(index, shift, ctrl);
                    ed.scroll = ed.scroll.clamp(
                        index.saturating_sub(Editor::port_rows(self.height) - 1),
                        index,
                    );
                }
                return;
            }
        }
        if button == 1
            && self.editor.as_ref().is_some_and(|ed| {
                ed.field.is_none()
                    && ed
                        .relations
                        .as_ref()
                        .is_some_and(|r| r.page == crate::relations::RelationPage::List)
                    && self.editor_preview(ed).1.viewport.contains(at)
            })
        {
            self.pick_editor_route(at, false);
            return;
        }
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
            return;
        }
        if y < LIST_Y || y >= self.height - 72 {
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
                if n == 8 {
                    let before = ed.draft.relations.clone();
                    ed.notice = r
                        .generate_defaults(&mut ed.draft)
                        .err()
                        .unwrap_or_else(|| "Routes principales ajoutées au brouillon".into());
                    r.remember(before, &ed.draft);
                } else if n == 5 {
                    ed.start(Field::Condition);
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

#[test]
fn graph_edit_applies_to_running_split_and_survives_reload() {
    use crate::{
        commands::Command,
        document::{Document, End, NormalMode},
        instance::Instrument,
    };
    use wirebay::simulation::{simulate, Terminal};

    let mut doc = Document::empty();
    let bay = doc.install_patchbay(4).unwrap();
    let model = Document::reference_hardware().remove("DL241").unwrap();
    let drawmer = doc.install("DL241", "Drawmer".into(), model).unwrap();
    let source = doc
        .install_source(Instrument::Synth, "Synth".into(), true)
        .unwrap();
    let port = |socket| End::new(bay, socket);
    let output = End::new(source, "front-user-1");
    let input = End::new(drawmer, "in1");
    let dest = port("rear-bottom-3");
    for (a, b) in [
        (output.clone(), port("front-bottom-1")),
        (port("rear-bottom-1"), input.clone()),
        (End::new(drawmer, "out1"), port("rear-top-2")),
        (port("front-top-2"), port("front-bottom-3")),
    ] {
        doc.connect(a, b).unwrap();
    }
    for pair in 1..=4 {
        doc.set_normal_mode(bay, pair, Some(NormalMode::Thru));
    }
    let mut app = App::with_document(1024, 600, doc);
    app.execute(Command::SplitSide);
    app.focus(drawmer);
    app.signal_sources.push(Terminal::jack(output));
    app.execute(Command::ToggleSignal);
    assert!(app
        .signal_at(&input)
        .is_some_and(|s| s.confirmed.contains(&0)));
    assert!(app.signal_at(&dest).is_none_or(|s| s.confirmed.is_empty()));
    app.execute(Command::EditRouting);
    let (b, c) = app.editor_preview(app.editor.as_ref().unwrap());
    let pin = |name| c.screen(b.pins.iter().find(|p| p.end.socket == name).unwrap().offset);
    let from = pin("in1");
    let to = pin("out1");
    app.editor_press(
        1,
        from.x.round() as i32,
        from.y.round() as i32,
        false,
        false,
    );
    app.release_editor_route(to);
    let camera = app.camera;
    let apply = model_button(1024, 600, 3);
    app.editor_press(1, apply.x + 5, apply.y + 5, false, false);
    assert!(app.editor.is_some());
    assert_eq!(app.camera.origin, camera.origin);
    assert_eq!(app.camera.zoom, camera.zoom);
    assert!(app
        .signal_at(&dest)
        .is_some_and(|s| s.confirmed.contains(&0)));
    let file = std::env::temp_dir().join(format!("wirebay-a05-route-{}.json", std::process::id()));
    app.project().save(&file, true).unwrap();
    let project = wirebay::document::project::Project::load(&file).unwrap();
    std::fs::remove_file(file).unwrap();
    assert_eq!(project.document.cables, app.doc.cables);
    assert!(simulate(&project.document, &project.sources)
        .at(&Terminal::jack(dest.clone()))
        .is_some_and(|s| s.confirmed.contains(&0)));
    app.editor_key(crate::commands::Chord::new(0xff1b, 0), 0xff1b);
    app.undo(false);
    assert!(app.signal_at(&dest).is_none_or(|s| s.confirmed.is_empty()));
    app.undo(true);
    assert!(app
        .signal_at(&dest)
        .is_some_and(|s| s.confirmed.contains(&0)));
}
