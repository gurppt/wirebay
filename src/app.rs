mod about;
mod command_dispatch;
pub use about::About;
mod canvas_select;
pub(crate) use canvas_select::BoxSelection;
mod connect_to;
mod cords;
pub(crate) mod dock;
pub(crate) use cords::{curve as cord_curve, on_path};
mod files;
mod frames;
mod rear_geometry;
pub(crate) use frames::ParcRow;
mod inventory;
mod matrix;
mod multipairs;
pub use files::{Browser as FileBrowser, FileDialog, LeaveChoice};
pub use inventory::{inventory_table, stock_cell, InventoryPanel, ACTIONS as INVENTORY_ACTIONS};
pub use matrix::{Grid as MatrixGrid, Matrix, MatrixRow};
pub(crate) use multipairs::Ribbon;
pub use multipairs::{MultPanel, MULTIPAIR_ACTIONS, MULTIPAIR_WIDTH};
mod patch_labels;
mod patchbay;
pub use patch_labels::{LabelPanel, LABEL_COLORS};
mod paths;
mod preferences;
mod presets;
pub use paths::{outcome_label, PathPanel};
pub use preferences::{Preferences, PreferencesDialog};
pub use presets::ACTIONS as PRESET_ACTIONS;
mod table_panel;
pub use table_panel::TablePanel;
mod rear;
pub use connect_to::ConnectTo;
pub use patchbay::{BayDialog, BayPanel, BayTab, BAY_FIELDS};
pub use rear::{DevicePair, RelationKey, RelationPicker};
#[cfg(test)]
mod instance_tests;
mod shortcuts;
mod signal;
pub use signal::SIGNAL_CHOICES;
mod split;
mod updates;
pub(crate) use command_dispatch::{MENU_PADDING, MENU_ROW};
pub use shortcuts::{ShortcutEditor, ShortcutLayout};
pub use split::SplitAxis;
pub(crate) use updates::Updates;

use crate::commands::{Command, Keymap};
use crate::instance::UnitId;
use crate::{
    document::{Document, End},
    layout::*,
};
use crate::{
    editing::History,
    selection::Rect,
    text_input::{TextField, TextInput},
};
use std::collections::BTreeSet;
use wirebay::document::{DistributionPinout, InsertTerminal};

#[derive(Clone, Copy)]
pub(crate) enum YKind {
    Insert,
    Distribution(DistributionPinout),
}

pub(crate) struct YDraft {
    kind: YKind,
    pub ends: Vec<End>,
}

pub const LIST_START: i32 = HEADER + 33;
#[derive(Clone, PartialEq)]
pub enum Selection {
    Unit(UnitId),
    Units(BTreeSet<UnitId>),
    Frame(u32),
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

impl View {
    pub fn other(self) -> Self {
        match self {
            Self::Rear => Self::Front,
            Self::Front => Self::Rear,
        }
    }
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
impl Menu {
    pub(crate) fn label(self) -> std::borrow::Cow<'static, str> {
        crate::locale::text(
            match self {
                Self::File => "menu.File",
                Self::Edit => "menu.Edit",
                Self::Module => "menu.Module",
                Self::Cable => "menu.Cable",
                Self::View => "menu.View",
                Self::Simulation => "menu.Simulation",
                Self::Inventory => "menu.Inventory",
            },
            "",
        )
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ModuleMenu {
    pub unit: UnitId,
    pub x: i32,
    pub y: i32,
}
impl ModuleMenu {
    pub(crate) const WIDTH: i32 = 282;
    pub(crate) const TOP: i32 = 38;
    pub(crate) const ROW: i32 = 20;

    pub(crate) fn height(actions: &[Command]) -> i32 {
        Self::TOP + actions.len() as i32 * Self::ROW + 10
    }
}
pub const CABLE_ACTIONS: [Command; 7] = [
    Command::CableProps,
    Command::GoCableSource,
    Command::GoCableDestination,
    Command::AssembleMultipair,
    Command::EditMultipair,
    Command::DissolveMultipair,
    Command::Delete,
];
pub const CABLE_MENU_WIDTH: i32 = 234;
pub const CABLE_MENU_TOP: i32 = 4;
#[derive(Clone, PartialEq)]
pub enum Hit {
    Pin(End),
    Unit(UnitId),
    Mode(UnitId, usize),
    Relation(rear::RelationKey),
    Cable(u32),
    Ribbon(u32),
}
pub enum Drag {
    Divider(f64),
    Dock(i32),
    CableLabel {
        key: wirebay::document::project::RouteKey,
        draft: wirebay::document::project::RouteDrawing,
    },
    Box {
        rect: Rect,
        mode: BoxSelection,
    },
    Text {
        area: Viewport,
        field: TextField,
    },
    PreferenceSlider(preferences::PreferenceSlider),
    FileChoice(LeaveChoice),
    MatrixBox {
        start: (usize, usize),
        end: (usize, usize),
        previous: Selection,
        was_picking: bool,
    },
    MatrixPatch {
        sources: Vec<End>,
        target: Option<(usize, bool)>,
    },
    Range {
        origin: P,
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
        start: P,
        origin: P,
    },
    Blocks {
        start: P,
        origins: Vec<(UnitId, P)>,
    },
    Rack {
        id: u32,
        start: P,
        origin: [i32; 2],
    },
}
pub struct ConnectionFlash {
    pub expires: std::time::Instant,
    pub ids: BTreeSet<u32>,
    pub ends: BTreeSet<End>,
}
pub struct App {
    pub(crate) updates: Updates,
    pub(crate) placement_flash: Option<(UnitId, std::time::Instant)>,
    last_canvas_pointer: Option<(View, P)>,
    pub frames: std::collections::BTreeMap<u32, wirebay::document::project::StudioFrame>,
    rack_bounds: std::collections::BTreeMap<u32, (P, P)>,
    pub frame_target: Option<u32>,
    pub(crate) frame_name: Option<(u32, TextInput)>,
    pub dock: wirebay::document::project::DockState,
    pub(crate) studio_edit: Option<(usize, crate::text_input::TextInput)>,
    pub sidebar_offset: usize,
    pub(crate) parc_filter: TextInput,
    pub parc_search: bool,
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
    pub matrix: Option<Matrix>,
    pub split: Option<SplitAxis>,
    /// Face shown by each split pane. Outside Split, `panes[active_pane]` is `view`.
    pub panes: [View; 2],
    pub active_pane: usize,
    /// Pane owning the geometry currently drawn or pointed at. It disambiguates
    /// `camera_for` when both panes show the same face; it is not document state.
    pub(crate) pane_cursor: std::cell::Cell<usize>,
    last_split: SplitAxis,
    split_ratio: f64,
    pub hover: Option<Hit>,
    pub drag: Option<Drag>,
    pub(crate) history: History,
    pub range_targets: Vec<End>,
    pub range_start: Option<End>,
    pub skip_busy: bool,
    pub(crate) y_draft: Option<YDraft>,
    pub menu: Option<Menu>,
    pub menu_row: usize,
    pub keymap: Keymap,
    keymap_error: Option<String>,
    pub shortcuts: Option<shortcuts::ShortcutEditor>,
    pub connect_to: Option<ConnectTo>,
    pub bay_dialog: Option<BayDialog>,
    port_context: Option<End>,
    last_address: String,
    pub show_connector_icons: bool,
    pub about: Option<About>,
    pub flash: Option<ConnectionFlash>,
    pub preferences: Preferences,
    pub(crate) theme: crate::theme::Theme,
    pub(crate) cable_palette: [u32; 10],
    pub(crate) theme_issue: Option<String>,
    pub(crate) project_device_palette: Option<[u32; 10]>,
    pub preferences_dialog: Option<PreferencesDialog>,
    pub source_picker: Option<usize>,
    pub signal_sources: Vec<wirebay::simulation::Terminal>,
    pub signal: Option<wirebay::simulation::Simulation>,
    pub animate_signal: bool,
    pub signal_frame: u64,
    pub paths: paths::Paths,
    pub presets: Option<presets::Presets>,
    pub inventory: Option<inventory::InventoryPanel>,
    pub multipair_panel: Option<multipairs::MultPanel>,
    pub(crate) ribbon_transition: Option<multipairs::RibbonTransition>,
    pub label_editor: Option<patch_labels::LabelEditor>,
    pub files: files::Files,
    pub relation_picker: Option<RelationPicker>,
    pub(crate) routes: std::collections::BTreeMap<
        wirebay::document::project::RouteKey,
        wirebay::document::project::RouteDrawing,
    >,
    pub(crate) rear_geometry_cache: std::cell::RefCell<Option<rear_geometry::RearProjectionCache>>,
    /// Devices whose individual rear connections are unfolded.
    pub unfolded: BTreeSet<UnitId>,
    pub rear_links: std::collections::BTreeMap<DevicePair, BTreeSet<u32>>,
    pub other_links: std::collections::BTreeMap<rear::RelationKey, BTreeSet<u32>>,
    pub context_menu: Option<ModuleMenu>,
    pub cable_context: Option<P>,
    pub module_colors: std::collections::BTreeMap<UnitId, usize>,
}
impl App {
    pub fn new(width: i32, height: i32) -> Self {
        Self::with_document(width, height, Document::demo())
    }
    pub fn with_document(width: i32, height: i32, doc: Document) -> Self {
        let layout = Layout::studio(&doc);
        let front_layout = layout.front(&doc);
        let viewport = Viewport::studio(width, height);
        let rear_links = rear::groups(&doc);
        let other_links = rear::other_groups(&doc);
        let mut a = Self {
            frames: Default::default(),
            rack_bounds: Default::default(),
            frame_target: None,
            frame_name: None,
            dock: Default::default(),
            studio_edit: None,
            updates: Updates::default(),
            placement_flash: None,
            last_canvas_pointer: None,
            editor: None,
            catalog: None,
            cable_props: None,
            sidebar_offset: 0,
            parc_filter: TextInput::new(String::new(), 48, false),
            parc_search: false,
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
            skip_busy: false,
            y_draft: None,
            menu: None,
            menu_row: 0,
            keymap: Keymap::default(),
            keymap_error: None,
            shortcuts: None,
            connect_to: None,
            bay_dialog: None,
            port_context: None,
            last_address: String::new(),
            show_connector_icons: true,
            about: None,
            flash: None,
            preferences: Preferences::default(),
            theme: Default::default(),
            cable_palette: crate::theme::DEVICE_COLORS,
            theme_issue: None,
            project_device_palette: None,
            preferences_dialog: None,
            source_picker: None,
            signal_sources: Vec::new(),
            signal: None,
            animate_signal: false,
            signal_frame: 0,
            paths: paths::Paths::default(),
            presets: None,
            inventory: None,
            multipair_panel: None,
            ribbon_transition: None,
            label_editor: None,
            files: files::Files::default(),
            rear_links,
            other_links,
            relation_picker: None,
            routes: Default::default(),
            rear_geometry_cache: Default::default(),
            unfolded: BTreeSet::new(),
            context_menu: None,
            cable_context: None,
            module_colors: std::collections::BTreeMap::new(),
            view: View::Rear,
            matrix: None,
            split: None,
            panes: [View::Rear, View::Front],
            active_pane: 0,
            pane_cursor: std::cell::Cell::new(0),
            last_split: SplitAxis::SideBySide,
            split_ratio: 0.5,
            hover: None,
        };
        a.update_viewports();
        a.overview();
        a.set_file_baseline();
        a
    }
    pub fn step(&self) -> i32 {
        ((self.sidebar_library().y - LIST_START - 6) / 16).clamp(14, 20)
    }
    pub fn toggle_menu(&mut self, menu: Menu) {
        self.menu_row = 0;
        self.context_menu = None;
        self.cable_context = None;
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
        let units = self.selected_units();
        let colors = units
            .iter()
            .map(|&unit| {
                (
                    unit,
                    Some((self.module_color_index(unit) + 1) % self.preferences.devices.len()),
                )
            })
            .collect();
        self.edit_module_colors(colors);
        self.status = format!("Couleur suivante / {} module(s)", units.len());
    }

    pub(crate) fn apply_module_color(&mut self, color: usize) {
        let units = self.selected_units();
        if !units.is_empty() {
            self.status = format!("Couleur {} / {} module(s)", color + 1, units.len());
            self.edit_module_colors(units.into_iter().map(|unit| (unit, Some(color))).collect());
        }
    }

    pub fn module_color_index(&self, unit: UnitId) -> usize {
        self.module_colors.get(&unit).copied().unwrap_or_else(|| {
            match self.doc.unit_patch_color(unit) {
                crate::document::PatchColor::Teal => 0,
                crate::document::PatchColor::Amber => 1,
                crate::document::PatchColor::Blue => 2,
                crate::document::PatchColor::Violet => 3,
                crate::document::PatchColor::Palette(n) => usize::from(n),
            }
        })
    }

    pub(crate) fn device_palette(&self) -> &[u32; 10] {
        self.project_device_palette
            .as_ref()
            .unwrap_or(&self.preferences.devices)
    }

    pub(crate) fn reload_theme(&mut self) {
        let Some(dir) = crate::commands::config_directory() else {
            return;
        };
        let theme = if self.preferences.ui_theme.is_empty() {
            dir.join("theme.json")
        } else {
            dir.join("themes")
                .join(format!("{}.json", self.preferences.ui_theme))
        };
        match crate::theme::Theme::load(&theme) {
            Ok(theme) => {
                self.theme = theme;
                self.theme_issue = None;
            }
            Err(error) => {
                self.theme = Default::default();
                self.theme_issue = Some(format!("Miami / thème externe : {error}"));
            }
        }
        self.cable_palette = crate::theme::DEVICE_COLORS;
        if !self.preferences.cable_palette.is_empty() {
            let path = dir
                .join("cables")
                .join(format!("{}.json", self.preferences.cable_palette));
            match crate::theme::load_cable_palette(&path) {
                Ok(colors) => self.cable_palette = colors,
                Err(error) => {
                    self.theme_issue = Some(format!("Palette de câbles : {error}"));
                }
            }
        }
    }

    const MODULE_ACTIONS: [Command; 8] = [
        Command::EditModule,
        Command::EditRouting,
        Command::RenameModule,
        Command::Duplicate,
        Command::SaveModel,
        Command::FoldLinks,
        Command::Delete,
        Command::ExportSingleStikbay,
    ];
    pub(crate) fn module_actions(&self, unit: UnitId) -> &'static [Command] {
        let count = Self::MODULE_ACTIONS.len() - usize::from(!self.doc.is_bay(unit));
        &Self::MODULE_ACTIONS[..count]
    }

    fn context_action(&mut self, unit: UnitId, command: Command) {
        self.context_menu = None;
        if command != Command::FoldLinks {
            self.select_unit(unit);
        }
        self.execute(command);
    }

    fn duplicate_selected_unit(&mut self) {
        let Selection::Unit(unit) = self.sel else {
            self.status = "Selectionner un module a dupliquer".into();
            return;
        };
        let Some(instance) = self.doc.instance(unit) else {
            return;
        };
        let name = format!("{} copie {}", self.doc.name(unit), self.doc.count() + 1);
        let key = instance.library_key.clone();
        let result = if let Some(mut config) = self.doc.bay_config(unit) {
            self.doc.next_bay_alias().and_then(|(_, alias)| {
                config.name = name;
                config.alias = alias;
                self.doc.install_bay_config(config)
            })
        } else if let Some(instrument) = self.doc.instrument(unit) {
            self.doc
                .install_source(instrument, name, self.doc.front_source(unit))
        } else {
            self.doc.install(&key, name, instance.definition.clone())
        };
        match result {
            Ok(copy) => {
                self.place_unit(copy);
            }
            Err(error) => self.status = error,
        }
    }

    pub(crate) fn place_unit(&mut self, unit: UnitId) {
        self.layout.append(&self.doc, unit, false);
        self.front_layout.blocks.insert(
            unit,
            crate::layout::Block::new(&self.doc, unit, self.layout.blocks[&unit].pos, true, true),
        );
        self.update_viewports();
        self.sidebar_offset = self
            .visible_units()
            .count()
            .saturating_sub(self.sidebar_rows());
        let camera = *self.active_camera();
        let area = camera.viewport;
        let wanted = self
            .last_canvas_pointer
            .filter(|&(face, point)| face == self.view && area.contains(point))
            .map_or_else(
                || {
                    p(
                        f64::from(area.x + area.width / 2),
                        f64::from(area.y + area.height / 2),
                    )
                },
                |(_, at)| at,
            );
        let free = self.layout.place_near(unit, &camera, wanted);
        self.set_panel_position(unit, self.layout.blocks[&unit].pos);
        self.select_unit(unit);
        if !free {
            self.status = format!(
                "{} placé près du pointeur / Zone encombrée",
                self.doc.name(unit)
            );
        }
        if self.preferences.effects {
            self.placement_flash = Some((
                unit,
                std::time::Instant::now() + std::time::Duration::from_millis(200),
            ));
        }
        self.record_placement(unit);
        self.refresh_signal();
    }

    pub fn sidebar_rows(&self) -> usize {
        ((self.sidebar_library().y - LIST_START - 6) / self.step()).max(0) as usize
    }
    pub fn sidebar_library(&self) -> Viewport {
        Viewport {
            x: 8,
            y: self.height - FOOT - 34,
            width: SIDEBAR - 18,
            height: 24,
        }
    }
    pub fn active_layout(&self) -> &Layout {
        self.layout_for(self.view)
    }
    pub(crate) fn set_panel_position(&mut self, unit: UnitId, pos: P) {
        self.layout.blocks.get_mut(&unit).unwrap().pos = pos;
        self.front_layout.blocks.get_mut(&unit).unwrap().pos = pos;
    }

    pub fn layout_for(&self, view: View) -> &Layout {
        match view {
            View::Rear => &self.layout,
            View::Front => &self.front_layout,
        }
    }
    pub fn active_camera(&self) -> &Camera {
        if self.split.is_some() {
            self.pane_camera(self.active_pane)
        } else {
            self.camera_for(self.view)
        }
    }
    pub(crate) fn pane_camera(&self, pane: usize) -> &Camera {
        if pane == 0 {
            &self.camera
        } else {
            &self.front_camera
        }
    }
    fn pane_camera_mut(&mut self, pane: usize) -> &mut Camera {
        if pane == 0 {
            &mut self.camera
        } else {
            &mut self.front_camera
        }
    }
    pub fn camera_for(&self, view: View) -> &Camera {
        if self.split.is_some() {
            let cursor = self.pane_cursor.get().min(1);
            if self.panes[cursor] == view {
                return self.pane_camera(cursor);
            }
            if self.panes[self.active_pane] == view {
                return self.pane_camera(self.active_pane);
            }
            if let Some(pane) = self.panes.iter().position(|&face| face == view) {
                return self.pane_camera(pane);
            }
        }
        match view {
            View::Rear => &self.camera,
            View::Front => &self.front_camera,
        }
    }
    fn active_camera_mut(&mut self) -> &mut Camera {
        let pane = if self.split.is_some() {
            self.active_pane
        } else if self.view == View::Rear {
            0
        } else {
            1
        };
        self.pane_camera_mut(pane)
    }
    pub fn visible_units(&self) -> impl DoubleEndedIterator<Item = UnitId> + '_ {
        self.active_layout().blocks.keys().copied()
    }
    fn show(&mut self, view: View) {
        self.matrix = None;
        self.set_face(view);
    }
    fn face_status(view: View) -> &'static str {
        if view == View::Rear {
            "Arriere / connexions virtuelles"
        } else {
            "Facade / relier deux prises libres"
        }
    }
    fn set_face(&mut self, view: View) {
        let changed = if self.split.is_some() {
            self.panes[self.active_pane] != view
        } else {
            self.view != view
        };
        if changed {
            self.reset_edit();
            self.sidebar_offset = 0;
            self.status = Self::face_status(view).into();
        }
        if self.split.is_some() {
            self.panes[self.active_pane] = view;
            self.pane_cursor.set(self.active_pane);
        } else {
            self.panes = [view, view.other()];
            self.active_pane = 0;
        }
        self.view = view;
        self.update_viewports();
    }
    fn activate(&mut self, view: View) {
        self.set_face(view);
    }
    fn activate_pane(&mut self, pane: usize) {
        let view = self.panes[pane];
        if self.active_pane != pane || self.view != view {
            self.reset_edit();
            self.active_pane = pane;
            self.view = view;
            self.sidebar_offset = 0;
            self.status = Self::face_status(view).into();
        }
        self.pane_cursor.set(pane);
    }
    pub fn focus(&mut self, u: UnitId) {
        if self.view == View::Rear || self.rack_for(u).is_some() {
            if let Some(id) = self.folded_owner(u) {
                let mut frame = self.frames[&id].clone();
                frame.folded = false;
                self.edit_frame(id, Some(frame));
            }
        }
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
    pub fn unit_selected(&self, unit: UnitId) -> bool {
        match &self.sel {
            Selection::Unit(selected) => *selected == unit,
            Selection::Units(units) => units.contains(&unit),
            Selection::Frame(id) => self
                .frames
                .get(id)
                .is_some_and(|f| f.members.contains(&unit)),
            _ => false,
        }
    }

    fn toggle_unit(&mut self, unit: UnitId) {
        let mut units = match std::mem::replace(&mut self.sel, Selection::None) {
            Selection::Unit(unit) => BTreeSet::from([unit]),
            Selection::Units(units) => units,
            _ => BTreeSet::new(),
        };
        if !units.insert(unit) {
            units.remove(&unit);
        }
        self.set_units(units);
    }

    pub(crate) fn select_unit(&mut self, u: UnitId) {
        self.port_context = None;
        self.sel = Selection::Unit(u);
        let Some(device) = self.doc.device(u) else {
            return;
        };
        self.status = if self.doc.is_bay(u) {
            format!(
                "{} / {} / {} paires",
                self.doc.name(u),
                device.name,
                self.doc.patch_pairs(u)
            )
        } else {
            format!(
                "{} / {} prises physiques",
                self.doc.name(u),
                device.sockets.len()
            )
        };
    }
    pub(crate) fn clipboard_input(&mut self) -> Option<(TextField, &mut TextInput)> {
        if let Some(dialog) = &mut self.files.dialog {
            if dialog.captures_text() && dialog.browser.is_none() {
                return Some((TextField::File(dialog.editing_name), dialog.active()));
            }
        } else if let Some(dialog) = &mut self.connect_to {
            return Some((TextField::Address, &mut dialog.input));
        } else if let Some(preferences) = &mut self.preferences_dialog {
            let field = preferences.field;
            return Some((
                TextField::Preference(field),
                if field == 4 {
                    &mut preferences.hex
                } else {
                    &mut preferences.lengths[field]
                },
            ));
        } else if let Some(catalog) = self.catalog.as_mut().filter(|catalog| catalog.searching) {
            return Some((TextField::Catalog, &mut catalog.query));
        } else if let Some(matrix) = self.matrix.as_mut().filter(|matrix| matrix.filtering) {
            return Some((TextField::Matrix, &mut matrix.filter));
        } else if let Some(editor) = self.shortcuts.as_mut().filter(|editor| editor.searching()) {
            return Some((TextField::Shortcut, &mut editor.filter));
        } else if let Some(input) = self
            .bay_dialog
            .as_mut()
            .and_then(|dialog| dialog.text.as_mut())
        {
            return Some((TextField::Patchbay, input));
        } else if let Some(input) = &mut self.paths.rename {
            return Some((TextField::PathName, input));
        } else if let Some(input) = self.presets.as_mut().and_then(|state| state.name.as_mut()) {
            return Some((TextField::PresetName, input));
        } else if self.parc_search {
            return Some((TextField::ParcSearch, &mut self.parc_filter));
        } else if let Some((_, input)) = &mut self.frame_name {
            return Some((TextField::FrameName, input));
        } else if let Some(ed) = self
            .multipair_panel
            .as_mut()
            .and_then(|state| state.editor.as_mut())
        {
            let field = ed.field?;
            return Some((TextField::Multipair(field), &mut ed.fields[field]));
        } else if let Some(ed) = self.editor.as_mut().filter(|ed| ed.field.is_some()) {
            return Some((TextField::Editor, &mut ed.input));
        } else if let Some(ed) = &mut self.label_editor {
            return Some((TextField::Label(ed.field), &mut ed.values[ed.field]));
        } else if let Some(stock) = self
            .inventory
            .as_mut()
            .and_then(|state| state.stock.as_mut())
        {
            return Some((TextField::Stock(stock.field), stock.active()));
        } else if let Some(editor) = &mut self.cable_props {
            return Some((TextField::Cable(editor.field), editor.active()));
        } else if let Some((field, input)) = &mut self.studio_edit {
            return Some((TextField::Studio(*field), input));
        }
        None
    }

    pub(crate) fn clipboard_edited(&mut self, field: TextField) {
        match field {
            TextField::Catalog => self.catalog.as_mut().unwrap().filter(),
            TextField::Matrix => self.matrix.as_mut().unwrap().reset_rows(&self.doc),
            TextField::Shortcut => self.shortcuts.as_mut().unwrap().offset = 0,
            TextField::Cable(_) => self.cable_props.as_mut().unwrap().edited(),
            TextField::Stock(_) => self.inventory.as_mut().unwrap().notice.clear(),
            TextField::ParcSearch => self.sidebar_offset = 0,
            TextField::Patchbay => self.refresh_bay_text(),
            _ => {}
        }
    }

    pub(crate) fn begin_text_selection(
        &mut self,
        field: TextField,
        area: Viewport,
        point: P,
        extend: bool,
    ) {
        if self.select_text_at(field, area, point, extend) {
            self.drag = Some(Drag::Text { area, field });
        }
    }

    fn select_text_at(&mut self, field: TextField, area: Viewport, point: P, extend: bool) -> bool {
        use crate::text_input::{CELL, LINE};
        let Some((_, input)) = self.clipboard_input().filter(|(id, _)| *id == field) else {
            return false;
        };
        input.click(
            (area.width / CELL).max(1) as usize,
            (area.height / LINE).max(1) as usize,
            ((point.y as i32 - area.y) / LINE).max(0) as usize,
            ((point.x as i32 - area.x + CELL / 2) / CELL).max(0) as usize,
            extend,
        );
        true
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        if self.width == w && self.height == h {
            return;
        }
        self.width = w;
        self.height = h;
        self.sidebar_offset = self
            .sidebar_offset
            .min(self.parc_rows().len().saturating_sub(self.sidebar_rows()));
        self.update_viewports();
        self.hover = None;
    }
    pub fn overview(&mut self) {
        self.reset_edit();
        if self.split.is_some() {
            for pane in 0..2 {
                let face = self.panes[pane];
                let bounds = self.rack_bounds.clone();
                match face {
                    View::Rear => self.layout.fit(&mut self.camera, &bounds),
                    View::Front => self.front_layout.fit(&mut self.front_camera, &bounds),
                }
            }
        } else {
            match self.view {
                View::Rear => self.layout.fit(&mut self.camera, &self.rack_bounds),
                View::Front => self
                    .front_layout
                    .fit(&mut self.front_camera, &self.rack_bounds),
            }
        }
        self.status = if self.layout.blocks.is_empty() {
            "Ajouter un module ou une patchbay pour commencer"
        } else if self.view == View::Rear {
            "Survol : identifier le cable / Rectangle : selection / Maj : prises / Milieu : pan"
        } else {
            "Relier deux prises libres / Milieu : pan"
        }
        .into();
    }
    pub(crate) fn reset_edit(&mut self) {
        self.pending = None;
        self.range_start = None;
        self.range_targets.clear();
        self.drag = None;
        self.hover = None;
        self.y_draft = None;
        self.port_context = None;
        self.sel = Selection::None;
    }
    pub(crate) fn in_canvas(&self, s: P) -> bool {
        if self.split.is_some() {
            (0..2).any(|pane| self.pane_camera(pane).viewport.contains(s))
        } else {
            self.active_camera().viewport.contains(s)
        }
    }
    fn block_move_delta(&self, start: P, at: P) -> P {
        let delta = at - start;
        if delta.x.hypot(delta.y) * self.active_camera().zoom >= 4. {
            delta
        } else {
            p(0., 0.)
        }
    }

    pub fn abort_pointer_gesture(&mut self) {
        if let Some(editor) = &mut self.editor {
            if let Some(routes) = &mut editor.relations {
                routes.drag_from = false;
            }
        }
        let Some(drag) = self.drag.take() else {
            return;
        };
        match drag {
            Drag::Block { unit, origin, .. } => {
                let layout = match self.view {
                    View::Rear => &mut self.layout,
                    View::Front => &mut self.front_layout,
                };
                let _ = layout;
                self.set_panel_position(unit, origin);
            }
            Drag::Blocks { origins, .. } => {
                for (unit, origin) in origins {
                    self.set_panel_position(unit, origin);
                }
            }
            Drag::Rack { id, origin, .. } => self.preview_rack_move(id, origin),
            Drag::Divider(ratio) => {
                self.split_ratio = ratio;
                self.update_viewports();
            }
            Drag::Dock(width) => {
                self.dock.width = width;
                self.update_viewports();
            }
            Drag::Range { .. } => {
                self.range_start = None;
                self.range_targets.clear();
            }
            Drag::MatrixBox {
                previous,
                was_picking,
                ..
            } => {
                self.sel = previous;
                if let Some(matrix) = &mut self.matrix {
                    matrix.picking_cables = was_picking;
                }
            }
            Drag::Pan { origin, .. } => self.active_camera_mut().origin = origin,
            _ => (),
        }
        self.hover = None;
        self.status = "Geste annulé".into();
    }

    pub fn cancel(&mut self) {
        if self.drag.is_some() {
            self.abort_pointer_gesture();
        } else {
            self.reset_edit();
            self.status = "Sélection annulée".into();
        }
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
            Some(Hit::Cable(id)) => Some(*id),
            _ => None,
        }
    }
    pub fn cable_label(&self, id: u32) -> String {
        let c = &self.doc.cables[&id];
        let label = |e: &End| {
            format!(
                "{} / {}",
                self.doc.alias(e.unit),
                self.doc.socket(e).unwrap().label
            )
        };
        let warning = if self.doc.jack_warning(id) {
            "   /   TS dans TRS : signal a verifier"
        } else {
            ""
        };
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
                "C{id:03}   INSERT Y{warning}   /   {}   /   {}",
                leg(paths[0]),
                leg(paths[1])
            );
        }
        if let Some(y) = &c.distribution_y {
            let pinout = match y.pinout {
                DistributionPinout::BalancedMono => "symétrique mono",
                DistributionPinout::Unknown => "brochage indéterminé",
            };
            return format!(
                "C{id:03}   Distribution Y ({pinout}) / {} / {} + {}",
                label(&c.a),
                label(&c.b),
                label(&y.branch)
            );
        }
        format!(
            "C{id:03}   {}   <>   {}   [{}]{warning}",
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
    pub(crate) fn update_rear_links(&mut self) {
        self.invalidate_rear_paths();
        self.rear_links = rear::groups(&self.doc);
        self.other_links = rear::other_groups(&self.doc);
        self.unfolded
            .retain(|unit| self.doc.instance(*unit).is_some());
        self.refresh_signal();
        if matches!(self.hover, Some(Hit::Relation(pair)) if self.relation_ids(pair).is_none()) {
            self.hover = None;
        }
    }
    fn select_cable(&mut self, id: u32) {
        self.sel = Selection::Cable(id);
        self.status = format!("{}   |   Suppr : retirer", self.cable_label(id));
    }
    fn pin(&mut self, e: End) {
        self.port_context = Some(e.clone());
        if self.y_draft.is_some() {
            self.y_draft_pin(e);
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
                self.doc.alias(e.unit),
                s.label,
                s.connector
            );
            self.sel = Selection::None;
            self.pending = Some(e);
        }
    }
    pub fn toggle_insert_y(&mut self) {
        self.start_y(YKind::Insert);
    }

    pub(crate) fn start_y(&mut self, kind: YKind) {
        if self.view != View::Rear {
            self.status = "Les câbles Y se branchent à l’arrière".into();
            return;
        }
        self.reset_edit();
        self.y_draft = Some(YDraft {
            kind,
            ends: Vec::new(),
        });
        self.y_prompt();
    }

    fn y_prompt(&mut self) {
        let draft = self.y_draft.as_ref().unwrap();
        let names = match draft.kind {
            YKind::Insert => [
                "Insert TRS",
                "entrée du processeur (Send)",
                "sortie du processeur (Return)",
            ],
            YKind::Distribution(_) => ["fiche commune", "première branche", "seconde branche"],
        };
        let name = match draft.kind {
            YKind::Insert => "Insert Y",
            YKind::Distribution(DistributionPinout::BalancedMono) => {
                "Distribution Y symétrique mono"
            }
            YKind::Distribution(DistributionPinout::Unknown) => "Distribution Y, brochage inconnu",
        };
        self.status = format!(
            "{name} / Choisir {} / Échap : annuler",
            names[draft.ends.len()]
        );
    }

    pub(crate) fn validate_draft_end(&self, end: &End) -> Result<(), &'static str> {
        let Some(draft) = &self.y_draft else {
            return Err("Aucun Y en cours");
        };
        if self.doc.occupied(end) || draft.ends.contains(end) {
            return Err("Prise occupée ou déjà choisie");
        }
        match draft.kind {
            YKind::Insert => {
                let position = [
                    InsertTerminal::Insert,
                    InsertTerminal::Send,
                    InsertTerminal::Return,
                ];
                self.doc
                    .validate_insert_terminal(end, position[draft.ends.len()])
            }
            YKind::Distribution(pinout) => self
                .doc
                .validate_distribution_terminal(end, pinout)
                .map(drop),
        }
    }

    fn y_draft_pin(&mut self, end: End) {
        if let Err(error) = self.validate_draft_end(&end) {
            self.y_prompt();
            self.status = format!("{error} / {}", self.status);
            return;
        }
        let draft = self.y_draft.as_mut().unwrap();
        if let [a, b] = draft.ends.as_slice() {
            let result = match draft.kind {
                YKind::Insert => self.doc.connect_insert_y(a.clone(), b.clone(), end),
                YKind::Distribution(pinout) => self
                    .doc
                    .connect_distribution_y([a.clone(), b.clone(), end], pinout),
            };
            match result {
                Ok(id) => {
                    self.y_draft = None;
                    self.created(&[id]);
                    self.select_cable(id);
                }
                Err(error) => {
                    self.y_prompt();
                    self.status = format!("{error} / {}", self.status);
                }
            }
        } else {
            draft.ends.push(end);
            self.y_prompt();
        }
    }
    pub fn press(&mut self, button: u8, s: P, shift: bool, ctrl: bool) {
        if self.updates.open {
            if button == 1 {
                let area = Updates::bounds(self.width, self.height);
                if !area.contains(s)
                    || s.y < f64::from(area.y + 24) && s.x > f64::from(area.right() - 70)
                {
                    self.update_key(crate::commands::Chord::new(crate::commands::ESC, 0));
                } else if s.y > f64::from(area.bottom() - 33) && s.x > f64::from(area.right() - 206)
                {
                    self.update_key(crate::commands::Chord::new(crate::commands::ENTER, 0));
                }
            }
            return;
        }
        if self.relation_picker.is_some() {
            self.relation_picker_press(button, s);
            return;
        }
        if self.preferences_dialog.is_some() {
            self.preferences_press(button, s);
            return;
        }
        if self.source_picker.is_some() {
            self.source_press(button, s);
            return;
        }
        if self.files.dialog.is_some() {
            self.file_press(button, s, shift);
            return;
        }
        if self.paths.open {
            self.path_press(button, s, shift);
            return;
        }
        if self.label_editor.is_some() {
            if button == 1 {
                self.label_press(s, shift);
            }
            return;
        }
        if self.multipair_panel.is_some() {
            self.multipair_press(button, s, shift);
            return;
        }
        if self.inventory.is_some() {
            self.inventory_press(button, s, shift);
            return;
        }
        if self.presets.is_some() {
            self.preset_press(button, s, shift);
            return;
        }
        if self.about.is_some() {
            let bounds = About::bounds(self.width, self.height);
            if button == 1 && (About::close_button(bounds).contains(s) || !bounds.contains(s)) {
                self.about = None;
            }
            return;
        }
        if self.bay_dialog.is_some() {
            self.bay_press(button, s, shift, ctrl);
            return;
        }
        if self.connect_to.is_some() {
            self.connect_press(button, s, shift);
            return;
        }
        if self.shortcuts.is_some() {
            self.shortcuts_press(button, s);
            return;
        }
        if self.cable_props.is_some() {
            if button == 1 {
                self.cable_props_press(s, shift);
            }
            return;
        }
        if self.catalog.is_some() {
            self.catalog_press(button, s.x as i32, s.y as i32, shift);
            return;
        }
        if self.editor.is_some() {
            self.editor_press(button, s.x as i32, s.y as i32, shift, ctrl);
            return;
        }
        if let Some(origin) = self.cable_context.take() {
            let at = s - origin;
            if button == 1 && (0.0..f64::from(CABLE_MENU_WIDTH)).contains(&at.x) {
                let row = at.y - f64::from(CABLE_MENU_TOP);
                if row >= 0. {
                    let row = (row / f64::from(MENU_ROW)) as usize;
                    let lengths = self.cable_lengths();
                    if let Some(&mm) = lengths.get(row) {
                        self.set_selected_length(mm);
                        return;
                    }
                    let action = self.cable_menu_actions().nth(row - lengths.len());
                    if let Some(command) = action {
                        self.execute(command);
                        return;
                    }
                }
            }
        }
        if let Some(context) = self.context_menu {
            if button == 1 {
                let x = s.x as i32 - context.x;
                let y = s.y as i32 - context.y;
                if (8..228).contains(&x) && (8..31).contains(&y) {
                    let color = ((x - 8) / 22).clamp(0, 9) as usize;
                    self.apply_module_color(color);
                    self.context_menu = None;
                    return;
                }
                if y >= ModuleMenu::TOP && (0..ModuleMenu::WIDTH).contains(&x) {
                    let row = ((y - ModuleMenu::TOP) / ModuleMenu::ROW) as usize;
                    if let Some(&command) = self.module_actions(context.unit).get(row) {
                        self.context_action(context.unit, command);
                        return;
                    }
                }
            }
            self.context_menu = None;
        }
        if let Some(menu) = self.menu {
            let area = self.menu_bounds(menu);
            if button == 1 && area.contains(s) {
                let Some(index) = self.menu_at(menu, s) else {
                    return;
                };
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
                self.commit_studio();
                if s.y < f64::from(MENU_BAR) {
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
                    self.execute(Command::Catalog);
                    return;
                }
                if (90.0..154.0).contains(&s.x) {
                    self.execute(Command::NewPatchbay);
                    return;
                }
                if (160.0..232.0).contains(&s.x) {
                    self.execute(Command::Rear);
                } else if (238.0..310.0).contains(&s.x) {
                    self.execute(Command::Front);
                } else if (316.0..388.0).contains(&s.x) {
                    self.execute(Command::Split);
                } else if (394.0..480.0).contains(&s.x) {
                    self.execute(Command::Matrix);
                } else if s.x >= f64::from(self.width - 52) {
                    self.execute(Command::Overview);
                }
            }
            return;
        }
        if s.y >= f64::from(self.height - FOOT) {
            return;
        }
        if let Some(area) = self
            .frame_field_area()
            .filter(|area| area.contains(s))
            .filter(|_| self.frame_name.is_some() && button == 1)
        {
            self.begin_text_selection(TextField::FrameName, area, s, shift);
            return;
        }
        if button == 1 {
            self.commit_frame_name();
        }
        self.parc_search = false;
        if self.dock_press(button, s, shift) {
            return;
        }
        if button == 1 {
            self.commit_studio();
        }
        if s.x < f64::from(self.left_width()) {
            if !self.dock.left
                || (button == 1 && s.x >= f64::from(SIDEBAR - 22) && s.y < f64::from(LIST_START))
            {
                if button == 1 {
                    self.execute(Command::ToggleParc);
                }
                return;
            }
            if button == 1 && s.y < f64::from(LIST_START) {
                self.parc_search = true;
                self.begin_text_selection(TextField::ParcSearch, self.parc_search_area(), s, shift);
                return;
            }
            if button == 1 && self.sidebar_library().contains(s) {
                self.open_catalog();
                return;
            }
            let y = s.y as i32 - LIST_START;
            if matches!(button, 4 | 5) {
                self.sidebar_offset = if button == 4 {
                    self.sidebar_offset.saturating_sub(3)
                } else {
                    (self.sidebar_offset + 3)
                        .min(self.parc_rows().len().saturating_sub(self.sidebar_rows()))
                };
                return;
            }
            if button == 1 && (0..self.sidebar_rows() as i32 * self.step()).contains(&y) {
                let at = self.sidebar_offset + (y / self.step()) as usize;
                match self.parc_rows().get(at).copied() {
                    Some(ParcRow::Unit(u)) if ctrl || shift => self.toggle_unit(u),
                    Some(ParcRow::Unit(u)) => self.focus(u),
                    Some(ParcRow::Frame(id)) => self.select_frame_membership(id),
                    _ => (),
                }
            }
            return;
        }
        if self.matrix.is_some() {
            if ctrl && matches!(button, 4 | 5) {
                self.change_matrix_density(if button == 4 { 1 } else { -1 }, false, shift);
            } else {
                self.matrix_press(button, s, shift, ctrl);
            }
            return;
        }
        if button == 1 && self.press_divider(s) {
            return;
        }
        let Some(pane) = self.pane_at(s) else {
            return;
        };
        let pending = self.pending.clone();
        self.activate_pane(pane);
        if button == 1 && pending.is_some() && self.pick_pin(s, None).ok().flatten().is_some() {
            self.pending = pending;
        }
        if button == 1 && self.paths.draft.is_some() {
            if !matches!(self.pick_pin(s, None), Ok(None)) {
                self.capture_path(s, shift);
                return;
            }
            self.cancel_path_draft();
        }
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
                if self.y_draft.is_none() {
                    if let Ok(Some(end)) = self.pick_pin(s, None) {
                        self.port_context = Some(end);
                        self.execute(Command::ConnectTo);
                        return;
                    }
                }
                let hit = self.hit(s);
                match hit {
                    Some(Hit::Cable(id)) if !self.selected_ids().contains(&id) => {
                        self.select_cable(id)
                    }
                    Some(Hit::Ribbon(id)) => self.focus_multipair(id),
                    Some(Hit::Relation(pair)) if self.selected_ids().is_empty() => {
                        self.set_cables(
                            self.relation_ids(pair).cloned().unwrap_or_default(),
                            false,
                        );
                    }
                    _ => (),
                }
                if !self.selected_ids().is_empty()
                    && matches!(
                        hit,
                        Some(Hit::Cable(_) | Hit::Ribbon(_) | Hit::Relation(_)) | None
                    )
                {
                    let height = CABLE_MENU_TOP
                        + (self.cable_menu_actions().count() + self.cable_lengths().len()) as i32
                            * MENU_ROW
                        + 4;
                    self.cable_context = Some(p(
                        s.x.min(f64::from(self.width - CABLE_MENU_WIDTH))
                            .max(f64::from(SIDEBAR)),
                        s.y.min(f64::from(self.height - FOOT - height))
                            .max(f64::from(HEADER)),
                    ));
                    return;
                }
                let unit = match (self.view == View::Rear).then(|| self.hit(s)).flatten() {
                    Some(Hit::Unit(unit)) => Some(unit),
                    Some(Hit::Pin(end)) => Some(end.unit),
                    _ => None,
                };
                if let Some(unit) = unit {
                    if !self.unit_selected(unit) {
                        self.select_unit(unit);
                    }
                    let height = ModuleMenu::height(self.module_actions(unit));
                    self.context_menu = Some(ModuleMenu {
                        unit,
                        x: (s.x as i32)
                            .min(self.width - ModuleMenu::WIDTH - 4)
                            .max(SIDEBAR + 4),
                        y: (s.y as i32)
                            .min(self.height - FOOT - height - 2)
                            .max(HEADER + 4),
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
        let hit = self.hit(s);
        if !matches!(&hit, Some(Hit::Pin(_))) && !ctrl && self.gesture_on_drawing(s, shift) {
            return;
        }
        if shift || ctrl {
            match hit {
                Some(Hit::Unit(unit)) => self.toggle_unit(unit),
                Some(Hit::Pin(end)) => self.toggle_port(end),
                Some(Hit::Cable(id)) => self.set_cables(BTreeSet::from([id]), true),
                Some(Hit::Relation(pair)) => {
                    self.set_cables(self.relation_ids(pair).cloned().unwrap_or_default(), true)
                }
                _ => {
                    self.drag = Some(Drag::Box {
                        rect: Rect { a: s, b: s },
                        mode: if ctrl {
                            BoxSelection::Toggle
                        } else {
                            BoxSelection::Extend
                        },
                    })
                }
            }
            return;
        }
        if matches!(hit, None | Some(Hit::Cable(_))) {
            if let Some(id) = self.frame_at(s) {
                if self
                    .frame_bounds(id, self.view)
                    .is_some_and(|b| s.x < f64::from(b.x + 17))
                {
                    self.frame_target = Some(id);
                    self.change_frame(Command::FoldFrame);
                } else {
                    self.select_frame(id, w);
                }
                return;
            }
        }
        if self.pick_pin(s, None).is_err() {
            self.status = "Prises trop proches : zoomer".into();
            return;
        }
        match hit {
            Some(Hit::Pin(e)) => {
                if self.view == View::Rear
                    && matches!(&self.sel, Selection::Ports(ends) if ends.contains(&e))
                {
                    self.drag = Some(Drag::Range { origin: s });
                } else if matches!(self.sel, Selection::Ports(_)) && self.doc.is_bay(e.unit) {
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
                if self.view == View::Rear
                    && matches!(self.sel, Selection::Units(_) | Selection::Frame(_))
                    && self.unit_selected(unit)
                    && self.rack_for(unit).is_none()
                {
                    let units = self.selected_units();
                    if units
                        .iter()
                        .any(|&u| self.move_locked(u) || self.rack_for(u).is_some())
                    {
                        return;
                    }
                    let origins = units
                        .iter()
                        .map(|&u| (u, self.layout.blocks[&u].pos))
                        .collect();
                    self.drag = Some(Drag::Blocks { start: w, origins });
                    return;
                }
                self.select_unit(unit);
                if !self.move_locked(unit) {
                    self.drag = Some(Drag::Block {
                        unit,
                        start: w,
                        origin: self.active_layout().blocks[&unit].pos,
                    });
                }
            }
            Some(Hit::Mode(unit, pair)) => self.cycle_normal_mode(unit, pair),
            Some(Hit::Relation(pair)) => self.click_relation(s, pair),
            Some(Hit::Cable(id)) => {
                let id = self.cycle_cable_at(s, self.view_at(s).unwrap_or(self.view), id);
                self.select_cable(id);
            }
            Some(Hit::Ribbon(id)) => self.focus_multipair(id),
            None => {
                self.drag = Some(Drag::Box {
                    rect: Rect { a: s, b: s },
                    mode: BoxSelection::Replace,
                })
            }
        }
    }
    fn hit(&self, s: P) -> Option<Hit> {
        self.hit_at(s, self.view_at(s).unwrap_or(self.view))
    }
    fn hit_at(&self, s: P, face: View) -> Option<Hit> {
        if !self.in_canvas(s) {
            return None;
        }
        let camera = self.camera_at(s, face);
        if face == View::Front {
            for (&unit, block) in self.front_layout.blocks.iter().rev() {
                if self.doc.has_normalisation(unit) && !self.hidden_in(unit, face) {
                    if let Some(pair) = block.mode_at(camera, s) {
                        return Some(Hit::Mode(unit, pair));
                    }
                }
            }
        }
        if let Ok(Some(end)) = self.pick_pin_in(face, s, None) {
            return Some(Hit::Pin(end));
        }
        if face == View::Rear {
            if let Some(hit) = self.multipair_hit(s, camera) {
                return Some(hit);
            }
        }
        if let Some(pair) = self.relation_hit_in(s, face) {
            return Some(Hit::Relation(pair));
        }
        if let Some(id) = self.cable_hit_in(s, face) {
            return Some(Hit::Cable(id));
        }
        self.layout_for(face)
            .blocks
            .iter()
            .rev()
            .find(|(&unit, b)| {
                !self.hidden_in(unit, face) && camera.pixel_rect(b.pos, b.size).contains(s)
            })
            .map(|(&unit, _)| Hit::Unit(unit))
    }
    pub fn clear_hover(&mut self) -> bool {
        let matrix = self
            .matrix
            .as_mut()
            .is_some_and(|state| state.hover.take().is_some());
        self.hover.take().is_some() | self.file_motion(None) | matrix
    }
    pub fn motion(&mut self, s: P) -> bool {
        if let Some(Drag::Text { area, field }) = self.drag {
            return self.select_text_at(field, area, s, true);
        }
        if let Some(Drag::PreferenceSlider(slider)) = self.drag {
            return self.preference_slider_motion(slider, s);
        }
        if let Some(previous) = self.source_picker {
            if let Some(row) = self.source_at(s).filter(|&row| row != previous) {
                self.source_picker = Some(row);
                return true;
            }
            return false;
        }
        if self.files.dialog.is_some() {
            return self.file_motion(Some(s));
        }
        if self.updates.open
            || self.relation_picker.is_some()
            || self.paths.open
            || self.presets.is_some()
            || self.inventory.is_some()
            || self.multipair_panel.is_some()
            || self.label_editor.is_some()
            || self.about.is_some()
            || self.bay_dialog.is_some()
            || self.connect_to.is_some()
            || self.shortcuts.is_some()
            || self.editor.is_some()
            || self.catalog.is_some()
            || self.cable_props.is_some()
            || self.preferences_dialog.is_some()
        {
            return false;
        }
        if let Some(pane) = self.pane_at(s) {
            self.pane_cursor.set(pane);
            self.last_canvas_pointer = Some((self.panes[pane], s));
        }
        if let Some(menu) = self.menu {
            if let Some(row) = self.menu_at(menu, s).filter(|&row| row != self.menu_row) {
                self.menu_row = row;
                return true;
            }
            return false;
        }
        if self.matrix.is_some() {
            return self.matrix_hover(s);
        }
        let w = self.active_camera().world(s);
        if let Some(Drag::Plug {
            from, start, moved, ..
        }) = &self.drag
        {
            let moved = *moved || (s.x - start.x).hypot(s.y - start.y) >= 4.;
            let pick = if moved {
                self.view_at(s)
                    .map_or(Ok(None), |face| self.pick_pin_in(face, s, Some(from)))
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
            Some(
                Drag::Plug { .. }
                | Drag::Text { .. }
                | Drag::PreferenceSlider(_)
                | Drag::FileChoice(_),
            ) => {
                unreachable!()
            }
            Some(Drag::MatrixBox { .. } | Drag::MatrixPatch { .. }) => unreachable!(),
            Some(Drag::CableLabel { key, .. }) => {
                let value = self
                    .rear_geometry_for_active_pane()
                    .paths
                    .iter()
                    .find(|path| path.key() == key)
                    .map(|path| rear_geometry::path_fraction(&path.points, s));
                if let Some(Drag::CableLabel { draft, .. }) = &mut self.drag {
                    if draft.label == value {
                        return false;
                    }
                    draft.label = value;
                }
            }
            Some(Drag::Dock(_)) => {
                self.dock.width = (self.width - dock::RAIL - s.x as i32).clamp(138, 340);
                self.update_viewports();
            }
            Some(Drag::Divider(_)) => self.move_divider(s),
            Some(Drag::Range { origin }) => {
                let delta = s - origin;
                let target = if delta.x.hypot(delta.y) >= 5. {
                    self.pick_pin(s, None)
                        .ok()
                        .flatten()
                        .filter(|end| self.doc.is_bay(end.unit))
                } else {
                    None
                };
                if self.range_start == target {
                    return false;
                }
                self.range_start = target;
                self.range_preview();
            }
            Some(Drag::Box { ref mut rect, .. }) => {
                rect.b = p(
                    s.x.clamp(viewport.x as f64, viewport.right() as f64),
                    s.y.clamp(viewport.y as f64, viewport.bottom() as f64),
                );
            }
            None => {
                let hit = match self.view_at(s) {
                    Some(view) if view != self.view => {
                        self.pick_pin_in(view, s, None).ok().flatten().map(Hit::Pin)
                    }
                    _ => self.hit(s),
                };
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
            Some(Drag::Block {
                unit,
                start,
                origin,
            }) => {
                let delta = self.block_move_delta(start, w);
                let pos = if delta != p(0., 0.) {
                    (origin + delta).snap()
                } else {
                    origin
                };
                if self.layout.blocks[&unit].pos != pos {
                    self.active_camera_mut().auto_fit = false;
                    self.set_panel_position(unit, pos);
                }
            }
            Some(Drag::Blocks { start, ref origins }) => {
                let delta = self.block_move_delta(start, w).snap();
                let mut moved = false;
                for &(unit, origin) in origins {
                    if self.layout.blocks[&unit].pos != origin + delta {
                        moved = true;
                        for layout in [&mut self.layout, &mut self.front_layout] {
                            layout.blocks.get_mut(&unit).unwrap().pos = origin + delta;
                        }
                    }
                }
                if moved {
                    self.active_camera_mut().auto_fit = false;
                }
            }
            Some(Drag::Rack { id, start, origin }) => {
                let delta = self.block_move_delta(start, w).snap();
                self.preview_rack_move(
                    id,
                    [
                        origin[0]
                            .saturating_add(delta.x as i32)
                            .clamp(-500_000_000, 500_000_000),
                        origin[1]
                            .saturating_add(delta.y as i32)
                            .clamp(-500_000_000, 500_000_000),
                    ],
                );
            }
        }
        true
    }
    pub(crate) fn flash_connections(&mut self, ids: &[u32]) {
        if cfg!(unix) && self.preferences.effects {
            let ends = ids
                .iter()
                .flat_map(|id| self.doc.cables[id].ends())
                .cloned()
                .collect();
            self.flash = Some(ConnectionFlash {
                expires: std::time::Instant::now() + std::time::Duration::from_millis(190),
                ids: ids.iter().copied().collect(),
                ends,
            });
        }
    }

    fn commit_drop(&mut self, from: &End, to: End) -> Result<(), &'static str> {
        let old = self.snapshot(self.doc.attached(from));
        let id = self.doc.drop_end(from, to.clone())?;
        if old.is_empty() {
            self.created(&[id]);
        } else {
            self.record(old);
            self.flash_connections(&[id]);
        }
        self.pending = None;
        self.port_context = Some(to);
        self.select_cable(id);
        Ok(())
    }

    pub(crate) fn unplug_at(&self, from: &End, cursor: P) -> Option<u32> {
        let id = self.doc.attached(from)?;
        let face = if from.is_front() {
            View::Front
        } else {
            View::Rear
        };
        if self.view_at(cursor) != Some(face) || self.frame_at(cursor).is_some() {
            return None;
        }
        match self.hit(cursor) {
            None => Some(id),
            Some(Hit::Cable(under_pointer)) if under_pointer == id => Some(id),
            _ => None,
        }
    }

    pub fn release(&mut self) {
        match self.drag.take() {
            Some(Drag::FileChoice(choice)) => self.release_file_choice(choice),
            Some(Drag::CableLabel { key, draft }) => {
                let value = (draft != Default::default()).then_some(draft);
                self.edit_drawing(key, value);
                self.status = "Tracé graphique modifié / Ctrl+Z : annuler".into();
            }
            Some(Drag::Block { unit, origin, .. }) => {
                let block = &self.active_layout().blocks[&unit];
                if block.pos != origin {
                    let at = self
                        .last_canvas_pointer
                        .filter(|&(face, _)| face == self.view)
                        .map_or_else(
                            || block.pos + block.size * 0.5,
                            |(_, screen)| self.active_camera().world(screen),
                        );
                    if self.drop_rack_module(unit, origin, at) {
                        return;
                    }
                    self.record_positions(vec![(unit, origin)]);
                    self.status = "Module placé".into();
                }
            }
            Some(Drag::Rack { id, origin, .. }) => {
                let frame = self.frames[&id].clone();
                self.preview_rack_move(id, origin);
                self.edit_frame(id, Some(frame));
            }
            Some(Drag::Blocks { origins, .. }) => {
                let count = origins.len();
                if self.record_positions(origins) {
                    self.status = format!("{count} modules / Ctrl+Z : annuler le déplacement");
                }
            }
            Some(Drag::Box { rect, mode }) => self.finish_canvas_box(rect, mode),
            Some(Drag::MatrixBox { start, end, .. }) if start != end => {
                self.finish_matrix_box(start, end);
            }
            Some(Drag::MatrixPatch {
                sources,
                target: Some((column, true)),
            }) => {
                self.connect_matrix_ports(sources, column);
            }
            Some(Drag::Range { .. }) if !self.range_targets.is_empty() => self.commit_range(),
            Some(Drag::Range { .. }) => {
                self.range_start = None;
                self.range_targets.clear();
            }
            Some(Drag::Plug {
                from, moved: false, ..
            }) => self.pin(from),
            Some(Drag::Plug {
                from,
                target: Some(to),
                error: None,
                ..
            }) => {
                if let Err(error) = self.commit_drop(&from, to) {
                    self.status = error.into();
                }
            }
            Some(Drag::Plug {
                from,
                cursor,
                target: None,
                error: None,
                ..
            }) => {
                if let Some(id) = self.unplug_at(&from, cursor) {
                    self.sel = Selection::Cable(id);
                    self.delete();
                    self.status = format!("C{id:03} débranché / Ctrl+Z : rebrancher");
                } else {
                    self.status = "Dépôt annulé".into();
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
    use crate::commands::{Chord, Command, CTRL, ENTER, ESC, SHIFT};

    #[test]
    fn split_drag_patches_and_repatches_one_physical_cord_across_faces() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let rear = End::new(bay, "rear-top-2");
        let front = End::new(bay, "front-bottom-2");
        let alternate = End::new(bay, "front-top-3");
        let mut app = App::with_document(1024, 600, doc);
        app.execute(Command::SplitSide);
        let screen = |app: &App, face, end| {
            app.camera_for(face)
                .screen(app.layout_for(face).anchor(end))
        };
        let drag = |app: &mut App, from, to| {
            app.press(1, from, false, false);
            app.motion(to);
            app.release();
        };
        let (a, b) = (
            screen(&app, View::Rear, &rear),
            screen(&app, View::Front, &front),
        );
        drag(&mut app, a, b);
        let id = app.doc.attached(&rear).unwrap();
        assert_eq!(app.doc.attached(&front), Some(id));
        assert!(app.doc.cables[&id].is_cross_face());
        assert_eq!(
            app.cross_paths(View::Rear).count(),
            0,
            "relation initially folded"
        );
        app.unfolded.insert(bay);
        assert_eq!(app.cross_paths(View::Rear).count(), 1);
        assert_eq!(app.cross_paths(View::Front).count(), 1);

        let area = app.front_camera.viewport;
        drag(&mut app, a, p(f64::from(area.x + 2), f64::from(area.y + 2)));
        assert_eq!(
            app.doc.attached(&rear),
            Some(id),
            "empty other pane cancels"
        );
        let c = screen(&app, View::Front, &alternate);
        drag(&mut app, a, c);
        assert_eq!(app.doc.attached(&alternate), Some(id));
        assert_eq!(app.doc.attached(&rear), None);
        app.undo(false);
        assert_eq!(app.doc.attached(&rear), Some(id));
        assert_eq!(app.doc.attached(&front), Some(id));
        app.undo(false);
        assert!(app.doc.cables.is_empty());
    }

    #[test]
    fn dropping_a_plug_in_empty_space_unplugs_and_is_undoable() {
        for face in [View::Rear, View::Front] {
            let mut doc = Document::empty();
            let bay = doc.install_patchbay(4).unwrap();
            let other = doc.install_patchbay(4).unwrap();
            let row = if face == View::Front { "front" } else { "rear" };
            let from = End::new(bay, format!("{row}-top-1"));
            let id = doc
                .connect(from.clone(), End::new(other, format!("{row}-bottom-1")))
                .unwrap();
            let mut a = App::with_document(1024, 600, doc);
            a.activate(face);
            a.focus(bay);
            let from_on_canvas = a.active_camera().screen(a.active_layout().anchor(&from));
            let empty = (60..510)
                .step_by(12)
                .map(|y| p(988., f64::from(y)))
                .find(|&at| a.in_canvas(at) && a.hit(at).is_none())
                .unwrap();
            a.press(1, from_on_canvas, false, false);
            a.motion(empty);
            a.release();
            assert!(!a.doc.cables.contains_key(&id));
            a.undo(false);
            assert_eq!(a.doc.attached(&from), Some(id));
            a.undo(true);
            assert!(a.doc.attached(&from).is_none());
        }
    }

    #[test]
    fn connector_icons_toggle_and_rollover_tracks_the_other_split_pane() {
        let mut a = App::new(1024, 600);
        assert!(a.show_connector_icons);
        a.execute(Command::ToggleConnectorIcons);
        assert!(!a.show_connector_icons);
        a.execute(Command::ToggleConnectorIcons);
        assert!(a.show_connector_icons);

        a.execute(Command::SplitSide);
        let end = End::new(crate::document::reference_unit("PB-01"), "front-top-1");
        let at = a.front_camera.screen(a.front_layout.anchor(&end));
        a.front_camera.scale(at, 1.);
        let half = f64::from(CONNECTOR_RADIUS);
        let edge = p(at.x.round() + half - 1., at.y.round() + half - 1.);
        assert!(a.motion(edge));
        assert_eq!(a.view, View::Rear);
        assert!(a.hover == Some(Hit::Pin(end)));
        a.execute(Command::ToggleConnectorIcons);
        if (edge - at).x.hypot((edge - at).y) > 8. {
            assert!(a.motion(edge));
            assert!(a.hover.is_none());
        }
    }

    #[test]
    fn about_dismisses_without_changing_the_canvas_or_running_shortcuts() {
        let mut a = App::new(1024, 600);
        a.execute(Command::About);
        assert!(a.about.is_some());
        let overview = Command::Overview.default_chord().unwrap();
        a.focus(crate::document::reference_unit("DL241"));
        let zoom = a.camera.zoom;
        a.dispatch_key(overview, overview.key());
        assert_eq!(a.camera.zoom, zoom);
        a.dispatch_key(Chord::new(ESC, 0), ESC);
        assert!(a.about.is_none());
    }

    #[test]
    fn shortcut_capture_stages_conflicts_and_escape_discards_the_draft() {
        let mut a = App::new(1024, 600);
        let undo = Command::Undo.default_chord().unwrap();
        let catalog = Command::Catalog.default_chord();
        let shortcuts = Chord::new(b'k' as u32, CTRL);
        a.dispatch_key(shortcuts, shortcuts.key());
        let selected = a.shortcuts.as_ref().unwrap().selected;
        assert_eq!(selected, Command::Catalog);
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        a.dispatch_key(undo, undo.key());
        let draft = &a.shortcuts.as_ref().unwrap().draft;
        assert_eq!(draft.lookup(undo, |_| true), Some(Command::Undo));
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        let draft = &a.shortcuts.as_ref().unwrap().draft;
        assert_eq!(draft.lookup(undo, |_| true), Some(Command::Catalog));
        assert!(draft.chord(Command::Undo).is_none());
        a.dispatch_key(Chord::new(ESC, 0), ESC);
        assert!(a.shortcuts.is_none());
        assert_eq!(a.keymap.chord(Command::Catalog), catalog);
        assert_eq!(a.keymap.lookup(undo, |_| true), Some(Command::Undo));
    }

    #[test]
    fn connect_by_address_repatches_in_one_undo_and_reuses_the_input() {
        let mut a = App::new(1024, 600);
        let from = End::new(crate::document::reference_unit("PB-01"), "rear-top-1");
        let to = End::new(crate::document::reference_unit("PB-01"), "rear-top-17");
        let id = a.doc.attached(&from).unwrap();
        a.port_context = Some(from.clone());
        a.execute(Command::ConnectTo);
        for key in b"PB01T17" {
            a.dispatch_key(Chord::new(u32::from(*key), 0), u32::from(*key));
        }
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        assert!(a.connect_to.is_none(), "adresse de repatch non validée");
        assert_eq!(a.doc.attached(&to), Some(id));
        assert_eq!(a.doc.attached(&from), None);
        a.undo(false);
        assert_eq!(a.doc.attached(&from), Some(id));
        assert_eq!(a.doc.attached(&to), None);
        a.port_context = Some(from);
        a.execute(Command::ConnectTo);
        assert_eq!(a.connect_to.as_ref().unwrap().input.value, "PB01T17");
    }

    #[test]
    fn aggregate_counts_follow_the_dense_studio_and_cable_history() {
        let mut a = App::with_document(1024, 600, Document::dense_console());
        let total: usize = a.rear_links.values().map(BTreeSet::len).sum();
        assert_eq!(total, 116);
        let (&pair, ids) = a.rear_links.first_key_value().unwrap();
        a.sel = Selection::Group(ids.clone());
        a.hover = Some(Hit::Relation(RelationKey::Rear(pair)));
        a.delete();
        assert!(!a.rear_links.contains_key(&pair));
        assert!(a.hover.is_none());
        a.undo(false);
        assert_eq!(
            a.rear_links.values().map(BTreeSet::len).sum::<usize>(),
            total
        );
    }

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
        assert!(matches!(a.drag, Some(Drag::Divider(_))));
        a.motion(press + p(90., 0.));
        a.release();
        assert!(a.front_camera.viewport.x > front.x);
        assert_eq!(a.front_camera.zoom, front_zoom);
        assert_eq!(a.front_camera.origin, front_origin);

        let split_row = crate::commands::menu_entries(Menu::View)
            .iter()
            .position(|&entry| entry == Command::SplitStack)
            .unwrap();
        a.menu_action(Menu::View, split_row);
        assert_eq!(a.split, Some(SplitAxis::Stacked));
        assert!(a.camera.viewport.bottom() < a.front_camera.viewport.y);
        a.press(1, p(195., 44.), false, false);
        assert_eq!(a.split, Some(SplitAxis::Stacked));
        assert_eq!(a.panes[a.active_pane], View::Rear);
        a.press(1, p(350., 44.), false, false);
        assert_eq!(a.split, None);
        assert_eq!(a.view, View::Rear);
        assert_eq!(a.camera.viewport.right(), a.canvas_area().right());
        assert_eq!(a.camera.viewport.bottom(), a.height - FOOT);
        a.press(1, p(350., 44.), false, false);
        assert_eq!(a.split, Some(SplitAxis::Stacked));
        assert_eq!(a.panes, [View::Rear, View::Front]);
        assert_eq!(a.active_pane, 0);
    }

    #[test]
    fn split_pane_faces_survive_a_project_roundtrip() {
        let directory = std::env::temp_dir().join(format!("wirebay-split-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("split.wirebay.json");
        let mut a = App::new(1024, 600);
        a.press(1, p(350., 44.), false, false);
        a.release();
        a.press(1, p(300., 300.), false, false);
        a.release();
        a.execute(Command::Front);
        let right = a.pane_camera(1).viewport;
        a.press(
            1,
            p(f64::from(right.x + 20), f64::from(right.y + 40)),
            false,
            false,
        );
        a.release();
        a.execute(Command::Rear);
        assert_eq!(a.panes, [View::Front, View::Rear]);
        a.camera.zoom = 0.6;
        a.camera.auto_fit = false;
        a.front_camera.zoom = 0.4;
        a.front_camera.auto_fit = false;
        a.project().save(&path, false).unwrap();
        let loaded = App::from_project(
            1024,
            600,
            path.clone(),
            crate::document::project::Project::load(&path).unwrap(),
        );
        assert_eq!(loaded.split, Some(SplitAxis::SideBySide));
        assert_eq!(loaded.panes, [View::Front, View::Rear]);
        assert_eq!(loaded.active_pane, 1);
        assert_eq!(loaded.view, View::Rear);
        assert_eq!(loaded.camera.zoom, 0.6);
        assert_eq!(loaded.front_camera.zoom, 0.4);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn identical_faces_patch_across_both_split_panes() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let from = End::new(bay, "front-top-1");
        let to = End::new(bay, "front-bottom-2");
        let mut a = App::with_document(1024, 600, doc);
        a.press(1, p(350., 44.), false, false);
        a.release();
        a.execute(Command::Front);
        a.execute(Command::Front);
        assert_eq!(a.panes, [View::Front, View::Front]);
        // Keep the two panes on distinct cameras so the gesture really crosses them.
        a.pane_cursor.set(0);
        let origin = a.pane_camera(0).screen(a.front_layout.anchor(&from));
        a.pane_cursor.set(1);
        let target = a.pane_camera(1).screen(a.front_layout.anchor(&to));
        a.press(1, origin, false, false);
        a.motion(target);
        a.release();
        assert!(a.doc.attached(&from).is_some());
        assert_eq!(a.doc.attached(&from), a.doc.attached(&to));
        a.undo(false);
        assert!(!a.doc.occupied(&from));
    }

    #[test]
    fn connection_fold_acts_on_the_selected_devices() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        let c = doc.install_patchbay(4).unwrap();
        doc.connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
            .unwrap();
        doc.connect(End::new(b, "rear-top-1"), End::new(c, "rear-bottom-1"))
            .unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.activate(View::Rear);
        assert_eq!(app.rear_badges().len(), 2);
        assert!(app.rear_geometry().paths.is_empty());

        app.set_units(BTreeSet::from([a, c]));
        app.toggle_connection_fold();
        assert_eq!(app.unfolded, BTreeSet::from([a, c]));
        let ids: BTreeSet<_> = app
            .rear_geometry()
            .paths
            .iter()
            .map(|path| path.id)
            .collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(app.rear_geometry().paths.len(), 2);
        assert!(app.rear_badges().is_empty());

        app.set_units(BTreeSet::from([a, c]));
        app.toggle_connection_fold();
        assert!(app.unfolded.is_empty());
        assert_eq!(app.rear_badges().len(), 2);
        assert!(app.rear_geometry().paths.is_empty());
    }

    #[test]
    fn connection_fold_unfolds_a_partly_folded_selection() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        doc.connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
            .unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.activate(View::Rear);
        app.unfolded.insert(a);
        app.set_units(BTreeSet::from([a, b]));
        let context = ModuleMenu {
            unit: b,
            x: 200,
            y: 200,
        };
        let row = app
            .module_actions(b)
            .iter()
            .position(|&cmd| cmd == Command::FoldLinks)
            .unwrap();
        app.context_menu = Some(context);
        app.press(
            1,
            p(
                f64::from(context.x + 10),
                f64::from(context.y + ModuleMenu::TOP + row as i32 * ModuleMenu::ROW + 10),
            ),
            false,
            false,
        );
        assert_eq!(app.unfolded, BTreeSet::from([a, b]));
        assert!(app.sel == Selection::Units(BTreeSet::from([a, b])));
        app.set_units(BTreeSet::from([b]));
        app.toggle_connection_fold();
        assert_eq!(app.unfolded, BTreeSet::from([a]));
    }

    #[test]
    fn connection_fold_shortcut_and_persistence_roundtrip() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        doc.connect(End::new(a, "rear-top-1"), End::new(b, "rear-bottom-1"))
            .unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.activate(View::Rear);
        app.set_units(BTreeSet::from([a]));
        app.dispatch_key(Chord::new(u32::from(b'f'), SHIFT), u32::from(b'f'));
        assert_eq!(app.unfolded, BTreeSet::from([a]));
        app.sel = Selection::None;
        assert_eq!(app.rear_geometry().paths.len(), 1);
        let directory = std::env::temp_dir().join(format!("wirebay-fold-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("fold.wirebay.json");
        app.project().save(&path, false).unwrap();
        let loaded = App::from_project(
            1024,
            600,
            path.clone(),
            crate::document::project::Project::load(&path).unwrap(),
        );
        assert_eq!(loaded.unfolded, BTreeSet::from([a]));
        let mut legacy: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        legacy["schema_version"] = 11.into();
        let layout = legacy["layout"].as_object_mut().unwrap();
        layout.remove("unfolded");
        layout.insert("show_rear_links".into(), false.into());
        layout.insert("open_relations".into(), serde_json::json!([[a, b]]));
        std::fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let migrated = crate::document::project::Project::load(&path).unwrap();
        assert_eq!(migrated.layout.unfolded, BTreeSet::from([a, b]));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn hover_uses_the_face_of_the_pane_under_the_pointer() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let end = End::new(bay, "front-top-1");
        let mut a = App::with_document(1024, 600, doc);
        a.press(1, p(350., 44.), false, false);
        a.release();
        assert_eq!(a.panes, [View::Rear, View::Front]);
        assert_eq!(a.active_pane, 0);
        a.front_camera.zoom = 1.;
        a.front_camera.origin = p(-10., -10.);
        a.front_camera.auto_fit = false;
        let at = a.pane_camera(1).screen(a.front_layout.anchor(&end));
        assert!(matches!(a.hit(at), Some(Hit::Pin(pin)) if pin == end));
        assert_eq!(a.active_pane, 0);
    }

    #[test]
    fn split_panes_choose_their_faces_and_keep_their_cameras() {
        let mut a = App::new(1024, 600);
        a.press(1, p(350., 44.), false, false);
        assert_eq!(a.split, Some(SplitAxis::SideBySide));
        let left = a.pane_camera(0).viewport;
        let right = a.pane_camera(1).viewport;
        let left_at = p(f64::from(left.x + 20), f64::from(left.y + 40));
        let right_at = p(f64::from(right.x + 20), f64::from(right.y + 40));

        a.press(1, left_at, false, false);
        a.release();
        assert_eq!(a.active_pane, 0);
        a.execute(Command::Front);
        assert_eq!(a.panes, [View::Front, View::Front]);
        let untouched = *a.pane_camera(1);
        a.press(4, left_at, false, false);
        assert_ne!(a.pane_camera(0).zoom, untouched.zoom);
        assert_eq!(*a.pane_camera(1), untouched);

        a.press(1, right_at, false, false);
        a.release();
        assert_eq!(a.active_pane, 1);
        a.execute(Command::Rear);
        assert_eq!(a.panes, [View::Front, View::Rear]);
        assert_eq!(a.view, View::Rear);
        assert_eq!(a.active_camera().viewport, right);
        a.execute(Command::Front);
        assert_eq!(a.panes, [View::Front, View::Front]);
        assert_eq!(a.panes[a.active_pane], View::Front);
    }
    #[test]
    fn front_pair_switch_can_be_undone_and_redone() {
        let mut a = App::new(1024, 600);
        let unit = crate::document::reference_unit("PB-01");
        a.press(1, p(265., 44.), false, false);
        a.focus(unit);
        let block = &a.front_layout.blocks[&unit];
        let (left, right) = block.pair_span(4);
        let world = block.pos
            + p(
                (left + right) / 2.,
                (FRONT_MODES_TOP + FRONT_MODES_BOTTOM) / 2.,
            );
        let at = a.front_camera.screen(world);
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
        a.front_camera.scale(at, 0.14);
        assert!(!matches!(
            a.hit(a.front_camera.screen(world)),
            Some(Hit::Mode(..))
        ));
    }
    #[test]
    fn visible_front_mode_takes_precedence_over_nearby_pin_tolerance() {
        let mut doc = Document::empty();
        let unit = doc.install_patchbay(24).unwrap();
        let mut a = App::with_document(1024, 600, doc);
        a.activate(View::Front);
        let pos = a.front_layout.blocks[&unit].pos;
        a.front_camera.origin = pos;
        a.front_camera.zoom = 0.25;
        let block = &a.front_layout.blocks[&unit];
        let cell = block.mode_cell(&a.front_camera, 1);
        let at = p(f64::from(cell.x + cell.width / 2), f64::from(cell.y));
        assert!(a.pick_pin_in(View::Front, at, None).unwrap().is_some());
        assert!(a.hit(at) == Some(Hit::Mode(unit, 1)));
    }

    #[test]
    fn rear_identifies_ends_without_changing_cables() {
        let mut a = App::new(1024, 600);
        a.focus(crate::document::reference_unit("PB-01"));
        let end = End::new(crate::document::reference_unit("PB-01"), "rear-top-1");
        let id = a.doc.attached(&end).unwrap();
        let at = a.camera.screen(a.layout.anchor(&end));
        a.motion(at);
        assert_eq!(a.trace(), Some(id));
        a.press(1, at, false, false);
        a.release();
        assert_eq!(a.selected_ids(), [id].into_iter().collect());
        let cables = a.doc.cables.clone();
        a.focus(crate::document::reference_unit("PB-01"));
        let front_anchor = a.front_layout.anchor(&End::new(
            crate::document::reference_unit("PB-01"),
            "front-top-1",
        ));
        assert!(!a.available(Command::Rotate));
        assert_eq!(
            a.front_layout.anchor(&End::new(
                crate::document::reference_unit("PB-01"),
                "front-top-1"
            )),
            front_anchor
        );
        assert_eq!(a.doc.cables, cables);
    }

    #[test]
    fn front_patches_share_labels_and_history_but_keep_their_own_camera() {
        let mut a = App::new(1024, 600);
        let rear = End::new(crate::document::reference_unit("PB-01"), "rear-top-1");
        let top = End::new(crate::document::reference_unit("PB-01"), "front-top-1");
        let bottom = End::new(crate::document::reference_unit("PB-02"), "front-bottom-1");
        let moved_to = End::new(crate::document::reference_unit("PB-02"), "front-bottom-2");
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
            .drop_end(
                &top,
                End::new(crate::document::reference_unit("PB-03"), "rear-top-17")
            )
            .is_err());
        assert!(a
            .doc
            .connect(
                End::new(crate::document::reference_unit("PB-03"), "front-top-17"),
                End::new(crate::document::reference_unit("PB-03"), "rear-top-17")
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
        a.focus(crate::document::reference_unit("DL241"));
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
        let unit = crate::document::reference_unit("DL241");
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
        a.context_action(unit, Command::RenameModule);
        a.editor.as_mut().unwrap().input = "Drawmer dynamique".into();
        a.editor_key(crate::commands::Chord::new(0xff0d, 0), 0xff0d);
        assert_eq!(a.doc.name(unit), "Drawmer dynamique");
    }

    #[test]
    fn one_undo_restores_each_module_color_after_a_collective_change() {
        let mut a = App::with_document(1024, 600, Document::dense_console());
        let first = crate::document::reference_unit("DL241");
        let second = crate::document::reference_unit("CR1604");
        let initial = [a.module_color_index(first), a.module_color_index(second)];
        let area = a.camera.viewport;
        let original = a.doc.cables.clone();
        a.set_units(BTreeSet::from([first, second]));
        a.execute(Command::CycleColor);
        assert_eq!(a.module_color_index(first), (initial[0] + 1) % 10);
        assert_eq!(a.module_color_index(second), (initial[1] + 1) % 10);
        a.undo(false);
        assert_eq!(
            [a.module_color_index(first), a.module_color_index(second)],
            initial
        );
        assert_eq!(a.doc.cables, original);
        assert!(a.camera.viewport == area);
    }

    #[test]
    fn insert_y_gesture_commits_three_ports_and_one_selectable_cable() {
        let mut a = App::with_document(1200, 700, Document::studio());
        let insert = End::new(crate::document::reference_unit("CR1604"), "busL");
        let send = End::new(crate::document::reference_unit("MICROVERB"), "in1");
        let return_end = End::new(crate::document::reference_unit("MICROVERB"), "out1");
        a.toggle_insert_y();
        for end in [&insert, &send, &return_end] {
            a.pin(end.clone());
        }
        let Selection::Cable(id) = a.sel else {
            panic!("insert Y should be selected")
        };
        assert!(a.y_draft.is_none());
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

    #[test]
    fn a_cord_crossing_a_panel_stays_the_click_target() {
        let mut a = App::with_document(1024, 600, Document::dense_console());
        a.activate(View::Rear);
        let camera = *a.camera_for(View::Rear);
        let pairs: Vec<_> = a.rear_links.keys().copied().collect();
        let mut found = false;
        for pair in pairs {
            a.unfolded = BTreeSet::from([pair.0, pair.1]);
            a.invalidate_rear_paths();
            let geometry = a.rear_geometry();
            found = geometry
                .paths
                .iter()
                .flat_map(|path| path.points)
                .any(|at| {
                    let over_panel = a.layout.blocks.iter().any(|(&unit, block)| {
                        !a.hidden_in(unit, View::Rear)
                            && (Rect {
                                a: camera.screen(block.pos),
                                b: camera.screen(block.pos + block.size),
                            })
                            .contains(at)
                    });
                    over_panel && matches!(a.hit(at), Some(Hit::Cable(_)))
                });
            if found {
                break;
            }
        }
        assert!(
            found,
            "un cordon visible au-dessus d'un panneau doit rester ciblable"
        );
    }

    #[test]
    fn a_legacy_front_camera_follows_the_shared_placement() {
        let mut a = App::with_document(1024, 600, Document::empty());
        let bay = a.doc.install_patchbay(8).unwrap();
        a.place_unit(bay);
        let mut project = a.project();
        let placed = project.layout.rear[&bay].position;
        let old = [placed[0] + 640., placed[1] + 360.];
        let area = a.front_camera.viewport;
        project.layout.front.insert(bay, old);
        project.layout.front_camera = Some(crate::document::project::CameraState {
            origin: [
                old[0] - f64::from(area.width) / 2.,
                old[1] - f64::from(area.height) / 2.,
            ],
            zoom: 1.,
            auto_fit: false,
        });
        let loaded = App::from_project(1024, 600, "ancien.wirebay.json".into(), project);
        let camera = loaded.front_camera;
        let center = p(
            camera.origin.x + f64::from(camera.viewport.width) / camera.zoom / 2.,
            camera.origin.y + f64::from(camera.viewport.height) / camera.zoom / 2.,
        );
        let panel = loaded.layout.blocks[&bay].pos;
        assert!(
            (center - panel).x.abs() < 1. && (center - panel).y.abs() < 1.,
            "la caméra Front héritée doit suivre le panneau, pas rester sur l'ancien emplacement"
        );
    }
}
