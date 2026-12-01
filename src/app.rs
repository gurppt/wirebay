use crate::instance::UnitId;
use crate::{
    document::{Document, End},
    layout::*,
};
use crate::{editing::History, paths::distance_sq, selection::Rect};
use std::collections::BTreeSet;
pub const LIST_START: i32 = 104;
#[derive(Clone, PartialEq)]
pub enum Selection {
    Unit(UnitId),
    Cable(u32),
    Group(BTreeSet<u32>),
    Ports(Vec<End>),
    None,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Bundles,
    Virtual,
    All,
    Pair(Pair),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    File,
    Edit,
    Module,
    Cable,
    View,
    Simulation,
    Inventory,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ModuleMenu {
    pub unit: UnitId,
    pub x: i32,
    pub y: i32,
}
#[derive(Clone, PartialEq)]
pub enum Hit {
    Pin(End),
    Unit(UnitId),
    Cable(u32),
    Bundle(Pair),
    Waypoint(u32, RouteLeg, usize),
    CorridorHandle(u32),
}
pub enum Drag {
    Box {
        rect: Rect,
        ports: bool,
        toggle: bool,
    },
    Plug {
        from: End,
        start: P,
        cursor: P,
        moved: bool,
        target: Option<End>,
        error: Option<&'static str>,
    },
    Pan {
        start: P,
        origin: P,
    },
    Block {
        unit: UnitId,
        offset: P,
    },
    Lane {
        start: P,
        initial: Vec<(u32, f64, Option<f64>)>,
    },
    Waypoint {
        id: u32,
        leg: RouteLeg,
        index: usize,
        original: Waypoints,
    },
}
pub struct App {
    pub sidebar_offset: usize,
    pub cable_props: Option<crate::cable_props::CableProps>,
    pub catalog: Option<crate::catalog::Catalog>,
    pub editor: Option<crate::editor::Editor>,
    pub doc: Document,
    pub layout: Layout,
    pub camera: Camera,
    pub sel: Selection,
    pub pending: Option<End>,
    pub status: String,
    pub width: i32,
    pub height: i32,
    pub view: View,
    pub hover: Option<Hit>,
    auto_fit: bool,
    pub drag: Option<Drag>,
    pub(crate) history: History,
    pub range_targets: Vec<End>,
    pub range_start: Option<End>,
    pub skip_busy: bool,
    pub selected_waypoint: Option<(u32, RouteLeg, usize)>,
    pub insert_y: Option<Vec<End>>,
    pub expanded_pairs: BTreeSet<Pair>,
    pub menu: Option<Menu>,
    pub context_menu: Option<ModuleMenu>,
    pub module_colors: std::collections::BTreeMap<UnitId, usize>,
}
impl App {
    pub fn new(width: i32, height: i32) -> Self {
        Self::with_document(width, height, Document::demo())
    }
    pub fn with_document(width: i32, height: i32, doc: Document) -> Self {
        let layout = Layout::studio(&doc);
        let mut a = Self {
            editor: None,
            catalog: None,
            cable_props: None,
            sidebar_offset: 0,
            doc,
            layout,
            camera: Camera {
                origin: P::default(),
                zoom: 1.,
            },
            sel: Selection::None,
            pending: None,
            status: String::new(),
            width,
            height,
            drag: None,
            history: History::default(),
            range_start: None,
            range_targets: vec![],
            skip_busy: true,
            selected_waypoint: None,
            insert_y: None,
            expanded_pairs: BTreeSet::new(),
            menu: None,
            context_menu: None,
            module_colors: std::collections::BTreeMap::new(),
            view: View::Bundles,
            hover: None,
            auto_fit: true,
        };
        a.overview();
        a
    }
    pub fn step(&self) -> i32 {
        ((self.height - LIST_START - FOOT - 12) / 16).clamp(13, 23)
    }
    pub fn toggle_menu(&mut self, menu: Menu) {
        self.menu = if self.menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
    }

    pub fn menu_x(&self, menu: Menu) -> i32 {
        let preferred = match menu {
            Menu::File => 104,
            Menu::Edit => 160,
            Menu::Module => 216,
            Menu::Cable => 270,
            Menu::View => 330,
            Menu::Simulation => 372,
            Menu::Inventory => 456,
        };
        preferred.min(self.width - 242).max(0)
    }

    pub fn cycle_module_color(&mut self) {
        let Selection::Unit(unit) = self.sel else {
            self.status = "Selectionner un module pour changer sa couleur".into();
            return;
        };
        let next = (self.module_color_index(unit) + 1) % 10;
        self.module_colors.insert(unit, next);
        self.status = format!("{} / couleur {} sur 10", self.doc.name(unit), next + 1);
    }

    pub fn module_color_index(&self, unit: UnitId) -> usize {
        self.module_colors.get(&unit).copied().unwrap_or_else(|| {
            match crate::document::Document::unit_patch_color(unit) {
                crate::document::PatchColor::Teal => 0,
                crate::document::PatchColor::Amber => 1,
                crate::document::PatchColor::Blue => 2,
                crate::document::PatchColor::Violet => 3,
            }
        })
    }

    fn context_action(&mut self, unit: UnitId, index: usize) {
        self.context_menu = None;
        self.focus(unit);
        match index {
            0 => self.open_editor(),
            1 => {
                self.open_editor();
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Routing;
                    editor.relations = Some(Default::default());
                }
            }
            2 => {
                self.open_editor();
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Definition;
                    editor.start(crate::editor::Field::RenameInstance);
                    editor.input = self.doc.name(unit).into();
                    editor.notice = "Nom de l'instance, puis Entree pour valider".into();
                }
            }
            3 => self.rotate(),
            4 => self.duplicate_selected_unit(),
            5 => {
                self.open_editor();
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Definition;
                    editor.start(crate::editor::Field::LibraryKey);
                }
            }
            _ => (),
        }
    }

    fn menu_action(&mut self, menu: Menu, index: usize) {
        self.menu = None;
        let enabled = match menu {
            Menu::File => index == 0,
            Menu::Simulation => false,
            Menu::Inventory => index == 0,
            _ => true,
        };
        if !enabled {
            return;
        }
        match menu {
            Menu::Module => self.module_menu_action(index),
            Menu::File => {
                if index == 0 {
                    self.open_catalog()
                }
            }
            Menu::Edit => match index {
                0 => self.undo(false),
                1 => self.undo(true),
                2 => self.delete(),
                3 => self.open_cable_props(),
                _ => (),
            },
            Menu::Cable => match index {
                0 => self.open_cable_props(),
                1 => self.toggle_insert_y(),
                2 => {
                    self.view = if self.view == View::Bundles {
                        View::All
                    } else {
                        View::Bundles
                    };
                    self.auto_fit = false;
                }
                _ => (),
            },
            Menu::View => match index {
                0 => self.overview(),
                1 => {
                    self.view = View::Bundles;
                    self.auto_fit = false;
                }
                2 => {
                    self.view = View::Virtual;
                    self.auto_fit = false;
                }
                3 => {
                    self.view = View::All;
                    self.auto_fit = false;
                }
                4 => self.rotate(),
                _ => (),
            },
            Menu::Simulation => (),
            Menu::Inventory => {
                if index == 0 {
                    self.open_cable_props()
                }
            }
        }
    }

    fn duplicate_selected_unit(&mut self) {
        let Selection::Unit(unit) = self.sel else {
            self.status = "Selectionner un module a dupliquer".into();
            return;
        };
        if unit.is_bay() {
            self.status = "La duplication de patchbay appartient a l'editeur Front M4".into();
            return;
        }
        let definition = self.doc.device(unit).clone();
        let name = format!("{} copie {}", self.doc.name(unit), self.doc.count() + 1);
        match self.doc.install(unit, name, definition) {
            Ok(copy) => {
                self.layout.append_hardware(&self.doc, copy);
                self.sidebar_offset = self.doc.count().saturating_sub(self.sidebar_rows());
                self.focus(copy);
            }
            Err(error) => self.status = error,
        }
    }

    fn module_menu_action(&mut self, index: usize) {
        self.menu = None;
        match index {
            0 | 6 => self.open_catalog(),
            1 => {
                self.editor = Some(crate::editor::Editor::new(
                    None,
                    String::new(),
                    crate::document::Definition::new("Nouveau modele"),
                ));
            }
            2 => {
                self.open_catalog();
                if let Some(catalog) = &mut self.catalog {
                    catalog.notice =
                        "Choisir un modele de patchbay ; editeur specialise prevu en M4".into();
                }
            }
            3 => self.open_editor(),
            4 => self.duplicate_selected_unit(),
            5 => {
                self.open_editor();
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Definition;
                    editor.start(crate::editor::Field::LibraryKey);
                }
            }
            _ => (),
        }
    }
    pub fn sidebar_rows(&self) -> usize {
        ((self.height - FOOT - LIST_START) / self.step()).max(1) as usize
    }
    pub fn focus(&mut self, u: impl Into<UnitId>) {
        let u = u.into();
        let b = &self.layout.blocks[&u];
        self.auto_fit = false;
        self.hover = None;
        self.view = View::Bundles;
        self.camera.zoom = (((self.width - SIDEBAR - 36) as f64 / b.size.x)
            .min((self.height - HEADER - FOOT - 28) as f64 / b.size.y))
        .clamp(0.06, 1.5);
        self.camera.origin = p(
            b.pos.x + (b.size.x - (self.width - SIDEBAR) as f64 / self.camera.zoom) / 2.,
            b.pos.y + (b.size.y - (self.height - HEADER - FOOT) as f64 / self.camera.zoom) / 2.,
        );
        if matches!(self.sel, Selection::Ports(_)) {
            self.range_preview()
        } else {
            self.select_unit(u);
        }
    }
    fn select_unit(&mut self, u: UnitId) {
        self.selected_waypoint = None;
        self.sel = Selection::Unit(u);
        self.status = format!(
            "{}  /  {} prises physiques  /  {}",
            self.doc.name(u),
            self.doc.device(u).sockets.len(),
            if self.doc.overrides.contains_key(&u) {
                "Definition personnelle"
            } else if u.model == "CR1604" {
                "Manuel CR1604 originale"
            } else if u.is_bay() {
                "24 paires"
            } else {
                "Donnees du tableur a verifier"
            }
        );
    }
    pub fn resize(&mut self, w: i32, h: i32) {
        if self.width == w && self.height == h {
            return;
        }
        self.width = w;
        self.height = h;
        self.sidebar_offset = self
            .sidebar_offset
            .min(self.doc.count().saturating_sub(self.sidebar_rows()));
        if self.auto_fit {
            self.overview()
        } else {
            self.hover = None
        }
    }
    pub fn overview(&mut self) {
        self.reset_edit();
        self.auto_fit = true;
        self.view = View::Bundles;
        self.sel = Selection::None;
        self.hover = None;
        self.pending = None;
        self.layout
            .fit(&self.doc, &mut self.camera, self.width, self.height);
        self.status="Clic : deplier   /   Glisser le fond : selection   /   Maj : prises   /   Milieu : pan".into();
    }
    pub fn rotate(&mut self) {
        if let Selection::Unit(u) = self.sel {
            self.layout.rotate(&self.doc, u);
            self.status = format!("{u}  /  Orientation modifiee");
        }
    }
    pub(crate) fn reset_edit(&mut self) {
        self.pending = None;
        self.range_start = None;
        self.range_targets.clear();
        self.drag = None;
        self.hover = None;
        self.selected_waypoint = None;
        self.insert_y = None;
        self.sel = Selection::None;
    }
    pub(crate) fn in_canvas(&self, s: P) -> bool {
        s.x >= SIDEBAR as f64
            && s.x < self.width as f64
            && s.y >= HEADER as f64
            && s.y < (self.height - FOOT) as f64
    }
    pub fn cancel(&mut self) {
        let was_dragging = self.drag.is_some();
        match self.drag.take() {
            Some(Drag::Lane { initial, .. }) => {
                for (id, _, old) in initial {
                    if let Some(x) = old {
                        self.layout.lanes.insert(id, x);
                    } else {
                        self.layout.lanes.remove(&id);
                    }
                    self.layout.refresh_route(&self.doc, id);
                }
            }
            Some(Drag::Waypoint {
                id, leg, original, ..
            }) => {
                self.layout.waypoints.insert(id, original);
                self.layout.refresh_waypoints(&self.doc, id, leg);
            }
            _ => (),
        }
        if !was_dragging
            && matches!(self.view, View::Pair(_))
            && self.sel == Selection::None
            && self.pending.is_none()
        {
            self.overview();
            return;
        }
        self.reset_edit();
        self.status = "Selection annulee".into();
    }
    pub fn visible(&self, id: u32) -> bool {
        match self.view {
            View::Pair(key) => pair(&self.doc.cables[&id]) == key,
            View::All => true,
            View::Virtual => false,
            View::Bundles => self.pair_deployed(pair(&self.doc.cables[&id])),
        }
    }

    pub fn pair_deployed(&self, key: Pair) -> bool {
        self.expanded_pairs.contains(&key)
            || matches!(self.sel, Selection::Unit(unit) if key.0 == unit || key.1 == unit)
    }

    fn toggle_bundle(&mut self, key: Pair) {
        if !self.expanded_pairs.insert(key) {
            self.expanded_pairs.remove(&key);
            self.status = format!("{} <> {} / faisceau replie", key.0, key.1);
        } else {
            self.status = format!("{} <> {} / faisceau deplie", key.0, key.1);
        }
        self.auto_fit = false;
        self.selected_waypoint = None;
        self.sel = Selection::None;
        self.hover = None;
    }
    pub fn trace(&self) -> Option<u32> {
        if matches!(self.sel, Selection::Group(_) | Selection::Ports(_)) {
            return None;
        }
        if let Selection::Cable(id) = self.sel {
            return Some(id);
        }
        match &self.hover {
            Some(Hit::Cable(id)) => Some(*id),
            Some(Hit::Pin(e)) => self
                .doc
                .cables
                .iter()
                .find(|(_, c)| c.ends().any(|end| end == e))
                .map(|(id, _)| *id),
            _ => None,
        }
    }
    pub fn cable_label(&self, id: u32) -> String {
        let c = &self.doc.cables[&id];
        let label = |e: &End| format!("{} / {}", e.unit, self.doc.socket(e).unwrap().label);
        if let Some(paths) = c.insert_paths() {
            let leg = |path: crate::document::LogicalPath<'_>| {
                format!(
                    "{} {} > {}",
                    match path.conductor {
                        crate::document::InsertConductor::TipSend => "TIP SEND",
                        crate::document::InsertConductor::RingReturn => "RING RETURN",
                    },
                    label(path.from),
                    label(path.to)
                )
            };
            return format!(
                "C{id:03}   INSERT Y   {}   /   {}",
                leg(paths[0]),
                leg(paths[1])
            );
        }
        format!(
            "C{id:03}   {}   <>   {}   [{}]{}",
            label(&c.a),
            label(&c.b),
            match c.origin {
                crate::document::Origin::Studio => "Tableur",
                crate::document::Origin::Demo => "Demo",
                crate::document::Origin::Stress => "Essai dense",
                crate::document::Origin::Session => "Session",
            },
            if self.layout.conflicts.contains(&id) {
                "   ! Trace sur un module"
            } else {
                ""
            }
        )
    }
    fn select_cable(&mut self, id: u32) {
        if !self.visible(id) {
            self.view = View::All;
        }
        self.auto_fit = false;
        self.selected_waypoint = None;
        self.sel = Selection::Cable(id);
        self.status = format!(
            "{}   |   Glisser : voie   Suppr : retirer",
            self.cable_label(id)
        );
    }
    fn pin(&mut self, e: End) {
        if self.insert_y.is_some() {
            self.insert_y_pin(e);
            return;
        }
        if let Some(a) = self.pending.take() {
            match self.doc.connect(a.clone(), e) {
                Ok(id) => {
                    self.created(&[id]);
                    self.select_cable(id)
                }
                Err(msg) => {
                    self.pending = Some(a);
                    self.status = format!("{msg}  /  Echap : annuler");
                }
            }
        } else if let Some(id) = self.doc.attached(&e) {
            self.select_cable(id);
        } else {
            let s = self.doc.socket(&e).unwrap();
            self.status = format!(
                "{} / {}  {}  >  Choisir une prise libre  /  Echap : annuler",
                e.unit, s.label, s.connector
            );
            self.view = View::All;
            self.auto_fit = false;
            self.sel = Selection::None;
            self.pending = Some(e);
        }
    }
    pub fn toggle_insert_y(&mut self) {
        self.reset_edit();
        self.view = View::All;
        self.auto_fit = false;
        self.insert_y = Some(Vec::new());
        self.status = "INSERT Y / 1: choisir la prise Insert TRS / Echap : annuler".into();
    }
    fn insert_y_pin(&mut self, end: End) {
        let selected = self.insert_y.as_ref().unwrap();
        let socket = self.doc.socket(&end).unwrap();
        let valid = !self.doc.occupied(&end)
            && !selected.contains(&end)
            && match selected.len() {
                0 => {
                    socket.role == crate::document::Role::Insert
                        && socket.connector_kind() == crate::document::ConnectorKind::Trs
                }
                1 => {
                    socket.role == crate::document::Role::Input
                        && socket.connector_kind() == crate::document::ConnectorKind::Ts
                }
                2 => {
                    socket.role == crate::document::Role::Output
                        && socket.connector_kind() == crate::document::ConnectorKind::Ts
                }
                _ => false,
            };
        if !valid {
            self.status = match selected.len() {
                0 => "Insert Y : choisir une prise Insert TRS libre",
                1 => "Insert Y : choisir une entree TS libre pour Send",
                _ => "Insert Y : choisir une sortie TS libre pour Return",
            }
            .into();
            return;
        }
        self.insert_y.as_mut().unwrap().push(end);
        match self.insert_y.as_ref().unwrap().as_slice() {
            [_] => self.status = "INSERT Y / 2: choisir l'entree TS du processeur (Send)".into(),
            [_, _] => {
                self.status = "INSERT Y / 3: choisir la sortie TS du processeur (Return)".into()
            }
            [insert, send, return_end] => {
                let ends = [insert.clone(), send.clone(), return_end.clone()];
                match self
                    .doc
                    .connect_insert_y(ends[0].clone(), ends[1].clone(), ends[2].clone())
                {
                    Ok(id) => {
                        self.insert_y = None;
                        self.created(&[id]);
                        self.select_cable(id);
                    }
                    Err(error) => {
                        self.insert_y.as_mut().unwrap().pop();
                        self.status = format!("{error} / choisir une autre sortie Return");
                    }
                }
            }
            _ => (),
        }
    }
    #[cfg(test)]
    pub fn press(&mut self, button: u8, s: P, shift: bool, ctrl: bool) {
        self.press_with_alt(button, s, shift, ctrl, false)
    }

    pub fn press_with_alt(&mut self, button: u8, s: P, shift: bool, ctrl: bool, alt: bool) {
        if self.cable_props.is_some() {
            if button == 1 {
                self.cable_props_press(s.x as i32, s.y as i32);
            }
            return;
        }
        if self.catalog.is_some() {
            self.catalog_press(button, s.x as i32, s.y as i32);
            return;
        }
        if self.editor.is_some() {
            self.editor_press(button, s.x as i32, s.y as i32, shift, ctrl);
            return;
        }
        if let Some(context) = self.context_menu {
            if button == 1 {
                let x = s.x as i32 - context.x;
                let y = s.y as i32 - context.y;
                if (8..228).contains(&x) && (8..31).contains(&y) {
                    let color = ((x - 8) / 22).clamp(0, 9) as usize;
                    self.module_colors.insert(context.unit, color);
                    self.status = format!(
                        "{} / couleur {} sur 10",
                        self.doc.name(context.unit),
                        color + 1
                    );
                    self.context_menu = None;
                    return;
                }
                if (38..178).contains(&y) && (0..282).contains(&x) {
                    self.context_action(context.unit, ((y - 38) / 20) as usize);
                    return;
                }
            }
            self.context_menu = None;
        }
        if let Some(menu) = self.menu {
            let menu_x = f64::from(self.menu_x(menu));
            if button == 1 && (menu_x..menu_x + 240.).contains(&s.x) && (28.0..174.0).contains(&s.y)
            {
                let index = ((s.y as i32 - 34).max(0) / 20) as usize;
                self.menu_action(menu, index);
                return;
            }
            self.menu = None;
        }
        if self.drag.is_some() {
            return;
        }
        self.hover = None;
        if s.y < f64::from(HEADER) {
            if button == 1 {
                if s.y < 28. {
                    let menu = if (104.0..160.0).contains(&s.x) {
                        Some(Menu::File)
                    } else if (160.0..216.0).contains(&s.x) {
                        Some(Menu::Edit)
                    } else if (216.0..270.0).contains(&s.x) {
                        Some(Menu::Module)
                    } else if (270.0..330.0).contains(&s.x) {
                        Some(Menu::Cable)
                    } else if (330.0..372.0).contains(&s.x) {
                        Some(Menu::View)
                    } else if (372.0..456.0).contains(&s.x) {
                        Some(Menu::Simulation)
                    } else if (456.0..540.0).contains(&s.x) {
                        Some(Menu::Inventory)
                    } else {
                        None
                    };
                    if let Some(menu) = menu {
                        self.toggle_menu(menu);
                    }
                    return;
                }
                if (8.0..84.0).contains(&s.x) {
                    self.open_catalog();
                    return;
                }
                if (90.0..154.0).contains(&s.x) {
                    self.open_catalog();
                    if let Some(catalog) = &mut self.catalog {
                        catalog.notice =
                            "Ajouter une patchbay : choisir son modele physique".into();
                    }
                    return;
                }
                if !self.selected_ids().is_empty() && (318.0..406.0).contains(&s.x) {
                    self.paint((s.x as usize - 318) / 22);
                    return;
                }
                if s.x >= f64::from(self.width - 116) {
                    self.overview()
                } else if s.x >= f64::from(self.width - 350) && s.x < f64::from(self.width - 202) {
                    self.view = if self.view == View::Bundles {
                        View::All
                    } else {
                        View::Bundles
                    };
                    self.auto_fit = false;
                    self.pending = None;
                    self.status = if self.view == View::Bundles {
                        "Cliquer un faisceau pour le deplier"
                    } else {
                        "Survol : suivre un cable   /   Clic : fixer"
                    }
                    .into();
                }
            }
            return;
        }
        if s.y >= f64::from(self.height - FOOT) {
            return;
        }
        if s.x < f64::from(SIDEBAR) {
            if button == 1
                && s.x >= 8.
                && s.x < f64::from(SIDEBAR - 10)
                && s.y >= f64::from(self.height - FOOT - 36)
                && s.y < f64::from(self.height - FOOT - 10)
            {
                self.open_catalog();
                return;
            }
            let y = s.y as i32 - LIST_START;
            if matches!(button, 4 | 5) {
                self.sidebar_offset = if button == 4 {
                    self.sidebar_offset.saturating_sub(3)
                } else {
                    (self.sidebar_offset + 3)
                        .min(self.doc.count().saturating_sub(self.sidebar_rows()))
                };
                return;
            }
            if button == 1 && y >= 0 {
                let picked = self
                    .doc
                    .units()
                    .nth(self.sidebar_offset + (y / self.step()) as usize);
                if let Some(u) = picked {
                    self.focus(u);
                }
            }
            return;
        }
        let w = self.camera.world(s);
        match button {
            4 | 5 => {
                self.auto_fit = false;
                self.camera.scale(
                    s,
                    self.camera.zoom * if button == 4 { 1.2 } else { 1. / 1.2 },
                );
                return;
            }
            2 => {
                self.drag = Some(Drag::Pan {
                    start: s,
                    origin: self.camera.origin,
                });
                return;
            }
            3 => {
                let unit = match self.hit(s) {
                    Some(Hit::Unit(unit)) => Some(unit),
                    Some(Hit::Pin(end)) => Some(end.unit),
                    _ => None,
                };
                if let Some(unit) = unit {
                    self.select_unit(unit);
                    self.context_menu = Some(ModuleMenu {
                        unit,
                        x: (s.x as i32).min(self.width - 286).max(SIDEBAR + 4),
                        y: (s.y as i32).min(self.height - FOOT - 190).max(HEADER + 4),
                    });
                } else {
                    self.drag = Some(Drag::Pan {
                        start: s,
                        origin: self.camera.origin,
                    });
                }
                return;
            }
            1 => (),
            _ => return,
        }
        let rectangle = |ports| Drag::Box {
            rect: Rect { a: s, b: s },
            ports,
            toggle: ctrl,
        };
        if shift || ctrl {
            self.drag = Some(rectangle(shift));
            return;
        }
        if self.pick_pin(s, None).is_err() {
            self.status = "Prises trop proches : zoomer".into();
            return;
        }
        match self.hit(s) {
            Some(Hit::Pin(e)) => {
                if matches!(self.sel, Selection::Ports(_)) && e.unit.is_bay() {
                    self.range_start = Some(e);
                    self.range_preview();
                } else {
                    self.drag = Some(Drag::Plug {
                        from: e,
                        start: s,
                        cursor: s,
                        moved: false,
                        target: None,
                        error: None,
                    });
                }
            }
            Some(Hit::Unit(unit)) => {
                let offset = w - self.layout.blocks[&unit].pos;
                self.select_unit(unit);
                self.drag = Some(Drag::Block { unit, offset });
            }
            Some(Hit::Bundle(key)) => {
                if shift {
                    self.open_pair(key)
                } else {
                    self.toggle_bundle(key)
                }
            }
            Some(Hit::Waypoint(id, leg, index)) => {
                self.sel = Selection::Cable(id);
                self.selected_waypoint = Some((id, leg, index));
                self.drag = Some(Drag::Waypoint {
                    id,
                    leg,
                    index,
                    original: self.layout.waypoints[&id].clone(),
                });
                self.status = "Point manuel / glisser pour deplacer / Suppr pour retirer".into();
            }
            Some(Hit::CorridorHandle(id)) => {
                self.sel = Selection::Cable(id);
                self.selected_waypoint = None;
                let initial = self
                    .layout
                    .corridor_ids(&self.doc, id)
                    .into_iter()
                    .map(|id| {
                        (
                            id,
                            self.layout.lane(&self.doc, id),
                            self.layout.lanes.get(&id).copied(),
                        )
                    })
                    .collect();
                self.drag = Some(Drag::Lane { start: w, initial });
                self.status = "Corridor complet / glisser pour deplacer / Ctrl+Z : annuler".into();
            }
            Some(Hit::Cable(id)) => {
                if alt {
                    self.add_waypoint(id, w);
                    return;
                }
                self.selected_waypoint = None;
                let mut ids = self.selected_ids();
                if !ids.contains(&id) {
                    self.select_cable(id);
                    ids.clear();
                    ids.insert(id);
                }
                let initial = ids
                    .into_iter()
                    .map(|id| {
                        (
                            id,
                            self.layout.lane(&self.doc, id),
                            self.layout.lanes.get(&id).copied(),
                        )
                    })
                    .collect();
                self.drag = Some(Drag::Lane { start: w, initial });
            }
            None => {
                self.drag = Some(rectangle(false));
            }
        }
    }
    pub fn open_pair(&mut self, key: Pair) {
        self.view = View::Pair(key);
        self.auto_fit = false;
        self.selected_waypoint = None;
        self.sel = Selection::None;
        self.hover = None;
        let mut lo = p(f64::INFINITY, f64::INFINITY);
        let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (&id, c) in &self.doc.cables {
            if pair(c) == key {
                for pt in &self.layout.routes[&id] {
                    lo = p(lo.x.min(pt.x), lo.y.min(pt.y));
                    hi = p(hi.x.max(pt.x), hi.y.max(pt.y));
                }
            }
        }
        let (w, h) = (
            f64::from((self.width - SIDEBAR - 60).max(1)),
            f64::from((self.height - HEADER - FOOT - 80).max(1)),
        );
        self.camera.zoom = (w / (hi.x - lo.x).max(1.))
            .min(h / (hi.y - lo.y).max(1.))
            .clamp(0.06, 1.5);
        self.camera.origin = p(
            (hi.x + lo.x - (w + 60.) / self.camera.zoom) / 2.,
            (hi.y + lo.y - (h + 80.) / self.camera.zoom) / 2.,
        );
        self.status = format!(
            "{} <> {}   /   Survol : suivre un cable   /   Clic : fixer   /   F : vue globale",
            key.0, key.1
        );
    }

    fn add_waypoint(&mut self, id: u32, at: P) {
        let before = self.snapshot([id]);
        let (leg, route) = self
            .layout
            .cable_paths(id)
            .min_by(|(_, a), (_, b)| distance_sq(a, at).total_cmp(&distance_sq(b, at)))
            .unwrap();
        let (point, progress) = crate::paths::closest_with_progress(route, at);
        let points = self
            .layout
            .waypoints
            .get(&id)
            .map_or(&[][..], |points| points.points(leg));
        let insert = points
            .iter()
            .position(|waypoint| crate::paths::closest_with_progress(route, *waypoint).1 > progress)
            .unwrap_or(points.len());
        self.layout
            .waypoints
            .entry(id)
            .or_default()
            .points_mut(leg)
            .insert(insert, point.snap());
        self.layout.refresh_waypoints(&self.doc, id, leg);
        self.history.push(before);
        self.sel = Selection::Cable(id);
        self.selected_waypoint = Some((id, leg, insert));
        self.status = "Point manuel ajoute / glisser pour deplacer / Suppr pour retirer".into();
    }
    fn hit(&self, s: P) -> Option<Hit> {
        if s.x < SIDEBAR as f64 || s.y < HEADER as f64 || s.y >= (self.height - FOOT) as f64 {
            return None;
        }
        let w = self.camera.world(s);
        let tol = 5. / self.camera.zoom;
        for id in self.selected_ids() {
            if let Some(points) = self.layout.waypoints.get(&id) {
                if let Some((leg, index, _)) = points
                    .handles()
                    .map(|(leg, index, point)| {
                        let point = self.camera.screen(point);
                        (leg, index, (point.x - s.x).hypot(point.y - s.y))
                    })
                    .filter(|&(_, _, distance)| distance <= 8.)
                    .min_by(|a, b| a.2.total_cmp(&b.2))
                {
                    return Some(Hit::Waypoint(id, leg, index));
                }
            }
            let handle = self
                .camera
                .screen(self.layout.corridor_handle(&self.doc, id));
            if (handle.x - s.x).hypot(handle.y - s.y) <= 9. {
                return Some(Hit::CorridorHandle(id));
            }
        }
        if let Ok(Some(e)) = self.pick_pin(s, None) {
            return Some(Hit::Pin(e));
        }
        for u in self.doc.units().rev() {
            let b = &self.layout.blocks[&u];
            let q = w - b.pos;
            if q.x < -tol || q.y < -tol || q.x > b.size.x + tol || q.y > b.size.y + tol {
                continue;
            }
            if q.x >= 0. && q.y >= 0. && q.x <= b.size.x && q.y <= b.size.y {
                return Some(Hit::Unit(u));
            }
        }
        fn nearest(hits: impl Iterator<Item = (Hit, f64)>, tol: f64) -> Option<Hit> {
            hits.filter(|(_, d)| *d <= tol * tol)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(hit, _)| hit)
        }
        let cables = self
            .doc
            .cables
            .keys()
            .copied()
            .filter(|&id| self.visible(id) || self.sel == Selection::Cable(id))
            .map(|id| {
                let distance = self
                    .layout
                    .cable_paths(id)
                    .map(|(_, path)| distance_sq(path, w))
                    .fold(f64::INFINITY, f64::min);
                (Hit::Cable(id), distance)
            });
        match self.view {
            View::Bundles => nearest(
                cables.chain(
                    self.layout
                        .bundles
                        .iter()
                        .filter(|b| !self.pair_deployed(b.key))
                        .map(|b| {
                            let tag = self.camera.screen(b.caption());
                            let side = (b.count.to_string().len() + 1) * 3 + 3;
                            let on_tag =
                                (s.x - tag.x).abs() <= side as f64 && (s.y - tag.y).abs() <= 7.;
                            (
                                Hit::Bundle(b.key),
                                if on_tag { 0. } else { distance_sq(&b.path, w) },
                            )
                        }),
                ),
                tol,
            ),
            _ => nearest(cables, tol),
        }
    }
    pub fn clear_hover(&mut self) -> bool {
        self.hover.take().is_some()
    }
    pub fn motion(&mut self, s: P) -> bool {
        if self.editor.is_some() || self.catalog.is_some() || self.cable_props.is_some() {
            return false;
        }
        let w = self.camera.world(s);
        if let Some(Drag::Plug {
            from, start, moved, ..
        }) = &self.drag
        {
            let moved = *moved || (s.x - start.x).hypot(s.y - start.y) >= 4.;
            let pick = if moved {
                self.pick_pin(s, Some(from))
            } else {
                Ok(None)
            };
            let target = pick.as_ref().ok().and_then(|e| e.clone());
            let error = pick.err().or_else(|| {
                target
                    .as_ref()
                    .and_then(|e| self.doc.validate_drop(from, e).err())
            });
            if let Some(Drag::Plug {
                cursor,
                moved: m,
                target: t,
                error: err,
                ..
            }) = &mut self.drag
            {
                *cursor = s;
                *m = moved;
                *t = target;
                *err = error;
            }
            return true;
        }
        match self.drag {
            Some(Drag::Plug { .. }) => unreachable!(),
            Some(Drag::Box { ref mut rect, .. }) => {
                rect.b = p(
                    s.x.clamp(SIDEBAR as f64, self.width.max(SIDEBAR) as f64),
                    s.y.clamp(HEADER as f64, (self.height - FOOT).max(HEADER) as f64),
                );
            }
            None => {
                let hit = self.hit(s);
                if hit == self.hover {
                    return false;
                }
                self.hover = hit;
                return true;
            }
            Some(Drag::Pan { start, origin }) => {
                if start != s {
                    self.auto_fit = false;
                }
                self.camera.origin = origin
                    + p(
                        (start.x - s.x) / self.camera.zoom,
                        (start.y - s.y) / self.camera.zoom,
                    );
            }
            Some(Drag::Block { unit, offset }) => {
                let pos = (w - offset).snap();
                if self.layout.blocks[&unit].pos != pos {
                    self.layout.blocks.get_mut(&unit).unwrap().pos = pos;
                    self.layout.refresh_unit(&self.doc, unit);
                }
            }
            Some(Drag::Lane { start, ref initial }) => {
                let dx = (w.x - start.x) / 8.;
                for &(id, x, old) in initial {
                    let next = if dx.round() == 0. {
                        old
                    } else {
                        Some(p(x + w.x - start.x, 0.).snap().x)
                    };
                    if self.layout.lanes.get(&id).copied() == next {
                        continue;
                    }
                    if let Some(x) = next {
                        self.layout.lanes.insert(id, x);
                    } else {
                        self.layout.lanes.remove(&id);
                    }
                    self.layout.refresh_route(&self.doc, id);
                }
            }
            Some(Drag::Waypoint { id, leg, index, .. }) => {
                if let Some(point) = self
                    .layout
                    .waypoints
                    .get_mut(&id)
                    .and_then(|points| points.points_mut(leg).get_mut(index))
                {
                    let next = w.snap();
                    if *point != next {
                        *point = next;
                        self.layout.refresh_waypoints(&self.doc, id, leg);
                    }
                }
            }
        }
        true
    }
    pub fn release(&mut self) {
        match self.drag.take() {
            Some(Drag::Block { .. }) => {
                let ids: Vec<_> = self.doc.cables.keys().copied().collect();
                self.layout.refresh(&self.doc, ids);
                if self.layout.conflicts.is_empty() {
                    self.status = "Module place / detours locaux actualises".into();
                } else {
                    self.status = format!(
                        "Module place / {} routes restent en conflit",
                        self.layout.conflicts.len()
                    );
                }
            }
            Some(Drag::Lane { initial, .. }) => {
                let entry = initial
                    .into_iter()
                    .filter(|(id, _, old)| self.layout.lanes.get(id).copied() != *old)
                    .map(|(id, _, old)| {
                        (
                            id,
                            self.doc.cables.get(&id).cloned(),
                            old,
                            self.layout.waypoints.get(&id).cloned(),
                        )
                    })
                    .collect();
                self.history.push(entry);
            }
            Some(Drag::Waypoint {
                id,
                leg,
                index,
                original,
            }) => {
                if self.layout.waypoints.get(&id) != Some(&original) {
                    self.history.push(vec![(
                        id,
                        self.doc.cables.get(&id).cloned(),
                        self.layout.lanes.get(&id).copied(),
                        Some(original),
                    )]);
                }
                self.selected_waypoint = Some((id, leg, index));
            }
            Some(Drag::Box {
                rect,
                ports,
                toggle,
            }) => self.finish_box(rect, ports, toggle),
            Some(Drag::Plug {
                from, moved: false, ..
            }) => self.pin(from),
            Some(Drag::Plug {
                from,
                target: Some(to),
                error: None,
                ..
            }) => {
                let old = self.snapshot(self.doc.attached(&from));
                match self.doc.drop_end(&from, to) {
                    Ok(id) => {
                        if old.is_empty() {
                            self.created(&[id]);
                        } else {
                            self.record(old);
                        }
                        self.pending = None;
                        self.select_cable(id)
                    }
                    Err(e) => self.status = e.into(),
                }
            }
            Some(Drag::Plug { error, .. }) => self.status = error.unwrap_or("Depot annule").into(),
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overview_expands_one_bundle_and_hover_follows_pin() {
        let mut a = App::new(1000, 532);
        a.resize(1920, 1080);
        let bundles = &a.layout.bundles;
        assert_eq!(bundles.len(), 13);
        assert_eq!(bundles.iter().map(|b| b.count).sum::<usize>(), 102);
        let key = pair(&a.doc.cables[&1]);
        let bundle = bundles.iter().find(|b| b.key == key).unwrap();
        assert_eq!(bundle.count, 24);
        let mid = a.camera.screen(bundle.path[16]);
        assert!(a.motion(mid));
        assert!(a.hover == Some(Hit::Bundle(key)));
        a.press(1, mid, false, false);
        a.release();
        assert_eq!(a.view, View::Bundles);
        assert!(a.expanded_pairs.contains(&key));
        assert_eq!(a.doc.cables.keys().filter(|id| a.visible(**id)).count(), 24);
        let endpoint = a.camera.screen(a.layout.anchor(&a.doc.cables[&1].b));
        a.motion(endpoint);
        assert_eq!(a.trace(), Some(1));
        a.press(1, endpoint, false, false);
        a.release();
        a.clear_hover();
        assert_eq!(a.trace(), Some(1));
        a.overview();
        assert_eq!(a.trace(), None);
    }

    #[test]
    fn module_menu_opens_and_duplicate_is_a_real_action() {
        let mut a = App::new(1000, 532);
        a.focus("DL241");
        let before = a.doc.count();
        a.press(1, p(238., 15.), false, false);
        assert_eq!(a.menu, Some(Menu::Module));
        a.press(1, p(230., 114.), false, false);
        assert_eq!(a.doc.count(), before + 1);
        assert!(a.menu.is_none());
    }

    #[test]
    fn module_context_palette_and_cycle_are_instance_local() {
        let mut a = App::new(1000, 532);
        let unit: UnitId = "DL241".into();
        a.focus(unit);
        a.cycle_module_color();
        assert_eq!(a.module_colors[&unit], 2);
        let block = &a.layout.blocks[&unit];
        let center = a
            .camera
            .screen(block.pos + p(block.size.x / 2., block.size.y / 2.));
        a.press(3, center, false, false);
        let menu = a.context_menu.expect("menu contextuel module");
        a.press(
            1,
            p(f64::from(menu.x + 8 + 5 * 22 + 4), f64::from(menu.y + 14)),
            false,
            false,
        );
        assert_eq!(a.module_colors[&unit], 5);
        assert!(a.context_menu.is_none());
        a.context_action(unit, 2);
        a.editor.as_mut().unwrap().input = "Drawmer dynamique".into();
        a.editor_key(0xff0d, false);
        assert_eq!(a.doc.name(unit), "Drawmer dynamique");
    }

    #[test]
    fn semantic_virtual_and_exhaustive_views_share_one_document() {
        let mut a = App::new(1000, 532);
        let total = a.doc.cables.len();
        let bay: UnitId = "PB-01".into();
        a.focus(bay);
        let contextual = a.doc.cables.keys().filter(|id| a.visible(**id)).count();
        assert!(contextual > 0 && contextual < total);
        assert!(
            a.doc
                .cables
                .values()
                .filter(|c| c.ends().any(|e| e.unit == bay))
                .count()
                == contextual
        );
        a.view = View::Virtual;
        assert_eq!(a.doc.cables.keys().filter(|id| a.visible(**id)).count(), 0);
        let end = a
            .doc
            .cables
            .values()
            .find_map(|c| c.ends().find(|e| e.unit == bay))
            .unwrap()
            .clone();
        a.hover = Some(Hit::Pin(end.clone()));
        assert_eq!(a.trace(), a.doc.attached(&end));
        a.view = View::All;
        assert_eq!(
            a.doc.cables.keys().filter(|id| a.visible(**id)).count(),
            total
        );
    }
    #[test]
    fn patch_select_drag_disconnect() {
        let mut a = App::new(1000, 532);
        a.focus("CR1604");
        let source = End::new("CR1604", "return1L");
        let dest = End::new("CR1604", "busL");
        for e in [&source, &dest] {
            a.press(1, a.camera.screen(a.layout.anchor(e)), false, false);
            a.release();
        }
        let Selection::Cable(id) = a.sel else {
            panic!("new cable should be selected")
        };
        assert_eq!(a.doc.cables[&id].a, source);
        let key = pair(&a.doc.cables[&1]);
        a.open_pair(key);
        let path = &a.layout.routes[&1];
        let trunk = a.camera.screen(path[path.len() / 2]);
        a.press(1, trunk, false, false);
        let Selection::Cable(picked) = a.sel else {
            panic!("cable not picked")
        };
        let initial = a.layout.lane(&a.doc, picked);
        a.motion(trunk + p(16., 0.));
        a.release();
        assert_eq!(
            a.layout.lanes[&picked],
            p(initial + 16. / a.camera.zoom, 0.).snap().x
        );
        a.focus("CR1604");
        a.press(1, a.camera.screen(a.layout.anchor(&dest)), false, false);
        a.release();
        a.delete();
        assert!(!a.doc.occupied(&source));
        assert_eq!(a.doc.cables.len(), 102);
    }

    #[test]
    fn manual_waypoint_moves_deletes_and_undoes() {
        let mut a = App::new(1000, 532);
        let id = 1;
        a.open_pair(pair(&a.doc.cables[&id]));
        let route = &a.layout.routes[&id];
        let at = a.camera.screen(route[route.len() / 2]);
        a.press_with_alt(1, at, false, false, true);
        a.release();
        assert_eq!(a.layout.waypoints[&id].main.len(), 1);
        let original = a.layout.waypoints[&id].main[0];
        let handle = a.camera.screen(original);
        a.press(1, handle, false, false);
        a.motion(handle + p(32., 16.));
        a.release();
        assert_ne!(a.layout.waypoints[&id].main[0], original);
        a.undo(false);
        assert_eq!(a.layout.waypoints[&id].main[0], original);
        a.selected_waypoint = Some((id, RouteLeg::Main, 0));
        a.delete();
        assert!(!a.layout.waypoints.contains_key(&id));
        a.undo(false);
        assert_eq!(a.layout.waypoints[&id].main[0], original);
        a.undo(false);
        assert!(!a.layout.waypoints.contains_key(&id));
    }

    #[test]
    fn corridor_handle_moves_the_whole_device_pair_in_one_edit() {
        let mut a = App::new(1200, 700);
        let id = 1;
        let ids = a.layout.corridor_ids(&a.doc, id);
        assert!(ids.len() > 1);
        a.open_pair(pair(&a.doc.cables[&id]));
        a.sel = Selection::Cable(id);
        let before: Vec<_> = ids.iter().map(|id| a.layout.lane(&a.doc, *id)).collect();
        let handle = a.camera.screen(a.layout.corridor_handle(&a.doc, id));
        a.press(1, handle, false, false);
        a.motion(handle + p(24., 0.));
        a.release();
        for (id, old) in ids.iter().zip(&before) {
            assert_ne!(a.layout.lane(&a.doc, *id), *old);
        }
        a.undo(false);
        for (id, old) in ids.iter().zip(before) {
            assert_eq!(a.layout.lane(&a.doc, *id), old);
        }
    }

    #[test]
    fn insert_y_gesture_commits_three_ports_and_one_selectable_cable() {
        let mut a = App::with_document(1200, 700, Document::studio());
        let insert = End::new("CR1604", "busL");
        let send = End::new("MICROVERB", "in1");
        let return_end = End::new("MICROVERB", "out1");
        a.toggle_insert_y();
        for end in [&insert, &send, &return_end] {
            a.pin(end.clone());
        }
        let Selection::Cable(id) = a.sel else {
            panic!("insert Y should be selected")
        };
        assert!(a.insert_y.is_none());
        assert!(a.doc.cables[&id].insert_y.is_some());
        assert!(a.layout.branches.contains_key(&id));
        assert_eq!(a.doc.attached(&insert), Some(id));
        assert_eq!(a.doc.attached(&send), Some(id));
        assert_eq!(a.doc.attached(&return_end), Some(id));
        a.undo(false);
        assert!(!a.doc.cables.contains_key(&id));
        assert!(!a.layout.branches.contains_key(&id));
        assert!(!a.doc.occupied(&insert));
        assert!(!a.doc.occupied(&send));
        assert!(!a.doc.occupied(&return_end));
    }

    #[test]
    fn return_waypoint_edits_only_its_leg_and_undo_keeps_one_cable() {
        let mut a = App::with_document(1200, 700, Document::studio());
        let insert = End::new("CR1604", "busL");
        let send = End::new("MICROVERB", "in1");
        let ret = End::new("MICROVERB", "out1");
        let id = a.doc.connect_insert_y(insert, send, ret).unwrap();
        a.created(&[id]);
        let cable_count = a.doc.cables.len();
        let key = pair(&a.doc.cables[&id]);
        a.open_pair(key);
        a.view = View::Bundles;
        a.expanded_pairs.insert(key);
        let send_path = a.layout.routes[&id].clone();
        let return_path = a.layout.branches[&id].clone();
        let point = return_path
            .windows(2)
            .map(|w| p((w[0].x + w[1].x) / 2., (w[0].y + w[1].y) / 2.))
            .filter(|&p| distance_sq(&send_path, p) > (10. / a.camera.zoom).powi(2))
            .map(|p| a.camera.screen(p))
            .find(|&p| a.hit(p) == Some(Hit::Cable(id)))
            .expect("an exposed portion of the Return leg");
        a.press_with_alt(1, point, false, false, true);
        a.release();
        assert_eq!(a.selected_waypoint, Some((id, RouteLeg::Return, 0)));
        assert!(a.layout.waypoints[&id].main.is_empty());
        assert_eq!(a.layout.routes[&id], send_path);

        let original = a.layout.waypoints[&id].return_leg[0];
        let handle = a.camera.screen(original);
        a.press(1, handle, false, false);
        a.motion(handle + p(24., 16.));
        a.cancel();
        assert_eq!(a.layout.waypoints[&id].return_leg, [original]);
        assert_eq!(a.layout.routes[&id], send_path);

        a.sel = Selection::Cable(id);
        a.press(1, handle, false, false);
        a.motion(handle + p(24., 16.));
        a.release();
        assert_ne!(a.layout.waypoints[&id].return_leg, [original]);
        assert_eq!(a.layout.routes[&id], send_path);
        a.delete();
        assert!(!a.layout.waypoints.contains_key(&id));
        assert_eq!(a.layout.branches[&id], return_path);
        a.undo(false);
        assert_eq!(a.layout.waypoints[&id].return_leg.len(), 1);
        a.undo(true);
        assert!(!a.layout.waypoints.contains_key(&id));
        assert_eq!(a.doc.cables.len(), cable_count);
        assert_eq!(a.doc.cables[&id].ends().count(), 3);
    }
}
