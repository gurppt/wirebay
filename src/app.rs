mod split;
pub use split::SplitAxis;

use crate::instance::UnitId;
use crate::{
    document::{Document, End},
    layout::*,
};
use crate::{editing::History, selection::Rect};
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
    Rear,
    Front,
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
    Mode(UnitId, usize),
}
pub enum Drag {
    Divider,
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
}
pub struct App {
    pub sidebar_offset: usize,
    pub cable_props: Option<crate::cable_props::CableProps>,
    pub catalog: Option<crate::catalog::Catalog>,
    pub editor: Option<crate::editor::Editor>,
    pub doc: Document,
    pub layout: Layout,
    pub front_layout: Layout,
    pub front_camera: Camera,
    pub camera: Camera,
    pub sel: Selection,
    pub pending: Option<End>,
    pub status: String,
    pub width: i32,
    pub height: i32,
    pub view: View,
    pub split: Option<SplitAxis>,
    last_split: SplitAxis,
    split_ratio: f64,
    pub hover: Option<Hit>,
    pub drag: Option<Drag>,
    pub(crate) history: History,
    pub range_targets: Vec<End>,
    pub range_start: Option<End>,
    pub skip_busy: bool,
    pub insert_y: Option<Vec<End>>,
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
        let front_layout = Layout::front(&doc);
        let viewport = Viewport::studio(width, height);
        let mut a = Self {
            editor: None,
            catalog: None,
            cable_props: None,
            sidebar_offset: 0,
            doc,
            layout,
            front_layout,
            front_camera: Camera::new(viewport),
            camera: Camera::new(viewport),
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
            insert_y: None,
            menu: None,
            context_menu: None,
            module_colors: std::collections::BTreeMap::new(),
            view: View::Rear,
            split: None,
            last_split: SplitAxis::SideBySide,
            split_ratio: 0.5,
            hover: None,
        };
        a.update_viewports();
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
                _ => (),
            },
            Menu::View => match index {
                0 => self.overview(),
                1 => self.show(View::Rear),
                2 => self.show(View::Front),
                3 => self.rotate(),
                4 => self.set_split(Some(SplitAxis::SideBySide)),
                5 => self.set_split(Some(SplitAxis::Stacked)),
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
                self.sidebar_offset = self
                    .visible_units()
                    .count()
                    .saturating_sub(self.sidebar_rows());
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
    pub fn active_layout(&self) -> &Layout {
        self.layout_for(self.view)
    }
    pub fn layout_for(&self, view: View) -> &Layout {
        match view {
            View::Rear => &self.layout,
            View::Front => &self.front_layout,
        }
    }
    pub fn active_camera(&self) -> &Camera {
        self.camera_for(self.view)
    }
    pub fn camera_for(&self, view: View) -> &Camera {
        match view {
            View::Rear => &self.camera,
            View::Front => &self.front_camera,
        }
    }
    fn active_camera_mut(&mut self) -> &mut Camera {
        match self.view {
            View::Rear => &mut self.camera,
            View::Front => &mut self.front_camera,
        }
    }
    pub fn visible_units(&self) -> impl DoubleEndedIterator<Item = UnitId> + '_ {
        self.doc
            .units()
            .filter(|u| self.view == View::Rear || u.is_bay())
    }
    fn show(&mut self, view: View) {
        if self.split.is_some() {
            self.set_split(None);
            self.status = if view == View::Rear {
                "Arriere / connexions virtuelles"
            } else {
                "Facade / relier deux prises libres"
            }
            .into();
        }
        self.activate(view);
    }
    fn activate(&mut self, view: View) {
        if self.view != view {
            self.reset_edit();
            self.view = view;
            self.sidebar_offset = 0;
            self.status = if view == View::Rear {
                "Arriere / connexions virtuelles"
            } else {
                "Facade / relier deux prises libres"
            }
            .into();
        }
    }
    pub fn focus(&mut self, u: impl Into<UnitId>) {
        let u = u.into();
        let Some(b) = self.active_layout().blocks.get(&u) else {
            return;
        };
        let viewport = self.active_camera().viewport;
        let zoom = (((viewport.width - 36) as f64 / b.size.x)
            .min((viewport.height - 28) as f64 / b.size.y))
        .clamp(0.06, 1.5);
        let origin = p(
            b.pos.x + (b.size.x - viewport.width as f64 / zoom) / 2.,
            b.pos.y + (b.size.y - viewport.height as f64 / zoom) / 2.,
        );
        *self.active_camera_mut() = Camera {
            origin,
            zoom,
            viewport,
            auto_fit: false,
        };
        self.hover = None;
        if matches!(self.sel, Selection::Ports(_)) {
            self.range_preview()
        } else {
            self.select_unit(u);
        }
    }
    fn select_unit(&mut self, u: UnitId) {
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
        self.update_viewports();
        self.hover = None;
    }
    pub fn overview(&mut self) {
        self.reset_edit();
        match self.view {
            View::Rear => self.layout.fit(&mut self.camera),
            View::Front => self.front_layout.fit(&mut self.front_camera),
        }
        self.status = if self.view == View::Rear {
            "Survol : identifier le cable / Rectangle : selection / Maj : prises / Milieu : pan"
        } else {
            "Relier deux prises libres / Milieu : pan"
        }
        .into();
    }
    pub fn rotate(&mut self) {
        if self.view != View::Rear {
            return;
        }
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
        self.insert_y = None;
        self.sel = Selection::None;
    }
    pub(crate) fn in_canvas(&self, s: P) -> bool {
        self.active_camera().viewport.contains(s)
    }
    pub fn cancel(&mut self) {
        self.reset_edit();
        self.status = "Selection annulee".into();
    }
    pub fn trace(&self) -> Option<u32> {
        if let Some(Drag::Plug { from, .. }) = &self.drag {
            return self.doc.attached(from);
        }
        if matches!(self.sel, Selection::Group(_) | Selection::Ports(_)) {
            return None;
        }
        if let Selection::Cable(id) = self.sel {
            return Some(id);
        }
        match &self.hover {
            Some(Hit::Pin(e)) => self.doc.attached(e),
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
            "C{id:03}   {}   <>   {}   [{}]",
            label(&c.a),
            label(&c.b),
            match c.origin {
                crate::document::Origin::Studio => "Tableur",
                crate::document::Origin::Demo => "Demo",
                crate::document::Origin::Stress => "Essai dense",
                crate::document::Origin::Session => "Session",
            },
        )
    }
    fn select_cable(&mut self, id: u32) {
        self.sel = Selection::Cable(id);
        self.status = format!("{}   |   Suppr : retirer", self.cable_label(id));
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
            self.sel = Selection::None;
            self.pending = Some(e);
        }
    }
    pub fn toggle_insert_y(&mut self) {
        if self.view == View::Front {
            return;
        }
        self.reset_edit();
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
    pub fn press(&mut self, button: u8, s: P, shift: bool, ctrl: bool) {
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
                if (160.0..232.0).contains(&s.x) {
                    self.show(View::Rear);
                } else if (238.0..310.0).contains(&s.x) {
                    self.show(View::Front);
                } else if (316.0..388.0).contains(&s.x) {
                    if self.split.is_some() {
                        self.show(self.view);
                    } else {
                        self.set_split(Some(self.last_split));
                    }
                } else if s.x >= f64::from(self.width - 52) {
                    self.overview();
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
                    .visible_units()
                    .nth(self.sidebar_offset + (y / self.step()) as usize);
                if let Some(u) = picked {
                    self.focus(u);
                }
            }
            return;
        }
        if button == 1 && self.press_divider(s) {
            return;
        }
        let Some(view) = self.view_at(s) else {
            return;
        };
        self.activate(view);
        let w = self.active_camera().world(s);
        match button {
            4 | 5 => {
                let camera = self.active_camera_mut();
                camera.auto_fit = false;
                camera.scale(s, camera.zoom * if button == 4 { 1.2 } else { 1. / 1.2 });
                return;
            }
            2 => {
                self.drag = Some(Drag::Pan {
                    start: s,
                    origin: self.active_camera().origin,
                });
                return;
            }
            3 => {
                let unit = match (self.view == View::Rear).then(|| self.hit(s)).flatten() {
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
                        origin: self.active_camera().origin,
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
        if (shift && self.view == View::Rear) || ctrl {
            self.drag = Some(rectangle(shift && self.view == View::Rear));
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
                self.select_unit(unit);
                if self.view == View::Rear {
                    let offset = w - self.layout.blocks[&unit].pos;
                    self.drag = Some(Drag::Block { unit, offset });
                }
            }
            Some(Hit::Mode(unit, pair)) => self.cycle_normal_mode(unit, pair),
            None => {
                self.drag = Some(rectangle(false));
            }
        }
    }
    fn hit(&self, s: P) -> Option<Hit> {
        if !self.in_canvas(s) {
            return None;
        }
        if let Ok(Some(end)) = self.pick_pin(s, None) {
            return Some(Hit::Pin(end));
        }
        let world = self.active_camera().world(s);
        if self.view == View::Front {
            for (&unit, block) in &self.front_layout.blocks {
                if let Some(pair) = block.mode_at(world) {
                    return Some(Hit::Mode(unit, pair));
                }
            }
        }
        self.visible_units()
            .rev()
            .find(|unit| {
                let b = &self.active_layout().blocks[unit];
                (Rect {
                    a: b.pos,
                    b: b.pos + b.size,
                })
                .contains(world)
            })
            .map(Hit::Unit)
    }
    pub fn clear_hover(&mut self) -> bool {
        self.hover.take().is_some()
    }
    pub fn motion(&mut self, s: P) -> bool {
        if self.editor.is_some() || self.catalog.is_some() || self.cable_props.is_some() {
            return false;
        }
        let w = self.active_camera().world(s);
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
        let viewport = self.active_camera().viewport;
        match self.drag {
            Some(Drag::Plug { .. }) => unreachable!(),
            Some(Drag::Divider) => self.move_divider(s),
            Some(Drag::Box { ref mut rect, .. }) => {
                rect.b = p(
                    s.x.clamp(viewport.x as f64, viewport.right() as f64),
                    s.y.clamp(viewport.y as f64, viewport.bottom() as f64),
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
                let camera = self.active_camera_mut();
                if start != s {
                    camera.auto_fit = false;
                }
                camera.origin =
                    origin + p((start.x - s.x) / camera.zoom, (start.y - s.y) / camera.zoom);
            }
            Some(Drag::Block { unit, offset }) => {
                let pos = (w - offset).snap();
                if self.layout.blocks[&unit].pos != pos {
                    self.camera.auto_fit = false;
                    self.layout.blocks.get_mut(&unit).unwrap().pos = pos;
                }
            }
        }
        true
    }
    pub fn release(&mut self) {
        match self.drag.take() {
            Some(Drag::Block { .. }) => self.status = "Module place".into(),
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
    fn split_resizes_and_routes_gestures_to_each_independent_pane() {
        let mut a = App::new(1024, 600);
        a.press(1, p(350., 44.), false, false);
        assert_eq!(a.split, Some(SplitAxis::SideBySide));
        let front = a.front_camera.viewport;
        let rear_origin = a.camera.origin;
        let rear_zoom = a.camera.zoom;
        let zoom_at = p((front.x + 10) as f64, (front.y + 10) as f64);
        a.press(4, zoom_at, false, false);
        assert_eq!(a.view, View::Front);
        assert_eq!(a.camera.origin, rear_origin);
        assert_eq!(a.camera.zoom, rear_zoom);
        let front_origin = a.front_camera.origin;
        let front_zoom = a.front_camera.zoom;

        let bar = a.divider().unwrap();
        let press = p((bar.x + 2) as f64, (bar.y + 20) as f64);
        a.press(1, press, false, false);
        assert!(matches!(a.drag, Some(Drag::Divider)));
        a.motion(press + p(90., 0.));
        a.release();
        assert!(a.front_camera.viewport.x > front.x);
        assert_eq!(a.front_camera.zoom, front_zoom);
        assert_eq!(a.front_camera.origin, front_origin);

        a.menu_action(Menu::View, 5);
        assert_eq!(a.split, Some(SplitAxis::Stacked));
        assert!(a.camera.viewport.bottom() < a.front_camera.viewport.y);
        a.press(1, p(195., 44.), false, false);
        assert_eq!(a.split, None);
        assert_eq!(a.view, View::Rear);
        assert_eq!(a.camera.viewport.right(), a.width);
        assert_eq!(a.camera.viewport.bottom(), a.height - FOOT);
        a.press(1, p(350., 44.), false, false);
        assert_eq!(a.split, Some(SplitAxis::Stacked));
        assert_eq!(a.front_camera.zoom, front_zoom);
        assert_eq!(a.front_camera.origin, front_origin);
    }
    #[test]
    fn front_pair_switch_can_be_undone_and_redone() {
        let mut a = App::new(1024, 600);
        let unit = UnitId::from("PB-01");
        a.press(1, p(265., 44.), false, false);
        let block = &a.front_layout.blocks[&unit];
        let (left, right) = block.pair_span(4);
        let at = a
            .front_camera
            .screen(block.pos + p((left + right) / 2., 94.));
        a.press(1, at, false, false);
        assert_eq!(
            a.doc.normal_mode(unit, 4),
            Some(crate::document::NormalMode::Thru)
        );
        a.press(1, at, false, false);
        assert_eq!(
            a.doc.normal_mode(unit, 4),
            Some(crate::document::NormalMode::HalfNormal)
        );
        a.undo(false);
        assert_eq!(
            a.doc.normal_mode(unit, 4),
            Some(crate::document::NormalMode::Thru)
        );
        a.undo(false);
        assert_eq!(a.doc.normal_mode(unit, 4), None);
        a.undo(true);
        assert_eq!(
            a.doc.normal_mode(unit, 4),
            Some(crate::document::NormalMode::Thru)
        );
    }
    #[test]
    fn rear_identifies_ends_and_rotates_without_changing_cables() {
        let mut a = App::new(1024, 600);
        a.focus("PB-01");
        let end = End::new("PB-01", "rear-top-1");
        let id = a.doc.attached(&end).unwrap();
        let at = a.camera.screen(a.layout.anchor(&end));
        a.motion(at);
        assert_eq!(a.trace(), Some(id));
        a.press(1, at, false, false);
        a.release();
        assert_eq!(a.selected_ids(), [id].into_iter().collect());
        let cables = a.doc.cables.clone();
        a.focus("PB-01");
        let front_anchor = a.front_layout.anchor(&End::new("PB-01", "front-top-1"));
        a.rotate();
        assert!(!a.layout.blocks[&"PB-01".into()].horizontal);
        assert_eq!(
            a.front_layout.anchor(&End::new("PB-01", "front-top-1")),
            front_anchor
        );
        assert_eq!(a.doc.cables, cables);
    }

    #[test]
    fn front_patches_share_labels_and_history_but_keep_their_own_camera() {
        let mut a = App::new(1024, 600);
        let rear = End::new("PB-01", "rear-top-1");
        let top = End::new("PB-01", "front-top-1");
        let bottom = End::new("PB-02", "front-bottom-1");
        let moved_to = End::new("PB-02", "front-bottom-2");
        let label = a.doc.patch_label(&rear).unwrap().label;
        let initial = a.doc.cables.clone();
        let rear_origin = a.camera.origin;
        let rear_zoom = a.camera.zoom;
        a.press(1, p(265., 44.), false, false);
        assert_eq!(a.view, View::Front);
        assert_eq!(a.doc.patch_label(&top).unwrap().label, label);
        for end in [&top, &bottom] {
            let screen = a.front_camera.screen(a.front_layout.anchor(end));
            a.press(1, screen, false, false);
            a.release();
        }
        let id = a.doc.attached(&top).unwrap();
        assert!(a.doc.cables[&id].is_front());
        assert_eq!(a.doc.attached(&bottom), Some(id));
        assert!(a
            .doc
            .drop_end(&top, End::new("PB-03", "rear-top-17"))
            .is_err());
        assert!(a
            .doc
            .connect(
                End::new("PB-03", "front-top-17"),
                End::new("PB-03", "rear-top-17")
            )
            .is_err());

        let from = a.front_camera.screen(a.front_layout.anchor(&bottom));
        let to = a.front_camera.screen(a.front_layout.anchor(&moved_to));
        a.press(1, from, false, false);
        a.motion(to);
        a.release();
        assert_eq!(a.doc.attached(&moved_to), Some(id));
        a.undo(false);
        assert_eq!(a.doc.attached(&bottom), Some(id));
        a.undo(false);
        assert_eq!(a.doc.cables, initial);

        a.press(4, from, false, false);
        let front_zoom = a.front_camera.zoom;
        a.press(1, p(195., 44.), false, false);
        assert_eq!(a.view, View::Rear);
        assert_eq!(a.camera.origin, rear_origin);
        assert_eq!(a.camera.zoom, rear_zoom);
        a.press(1, p(265., 44.), false, false);
        assert_eq!(a.front_camera.zoom, front_zoom);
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
        assert_eq!(a.doc.attached(&insert), Some(id));
        assert_eq!(a.doc.attached(&send), Some(id));
        assert_eq!(a.doc.attached(&return_end), Some(id));
        a.undo(false);
        assert!(!a.doc.cables.contains_key(&id));
        assert!(!a.doc.occupied(&insert));
        assert!(!a.doc.occupied(&send));
        assert!(!a.doc.occupied(&return_end));
    }
}
