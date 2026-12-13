use super::{App, Drag, SplitAxis, View};
use crate::{
    commands::{config_directory, Chord, ENTER, ESC, SHIFT},
    instance::UnitId,
    layout::{p, Camera, Viewport, P},
    text_input::{TextField, TextInput},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
use wirebay::document::project::{
    CameraState, Placement, Project, ProjectFace, ProjectLayout, ProjectSplit,
};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Action {
    Open,
    SaveAs,
    CableCsv,
    PurchasesCsv(bool),
    Stikbay(UnitId),
    StikbayBatch,
}

enum Transition {
    New,
    Open(PathBuf, Box<Project>, Option<Stamp>),
    Quit,
}

enum Confirmation {
    Leave(Transition),
    Replace(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LeaveChoice {
    Save,
    Discard,
    Cancel,
}

impl LeaveChoice {
    pub(crate) const ALL: [Self; 3] = [Self::Save, Self::Discard, Self::Cancel];

    fn next(self, reverse: bool) -> Self {
        match (self, reverse) {
            (Self::Save, false) | (Self::Cancel, true) => Self::Discard,
            (Self::Discard, false) | (Self::Save, true) => Self::Cancel,
            (Self::Cancel, false) | (Self::Discard, true) => Self::Save,
        }
    }

    pub(crate) fn label(self) -> std::borrow::Cow<'static, str> {
        use crate::locale::text as tr;
        match self {
            Self::Save => tr("ui.save", "Enregistrer"),
            Self::Discard => tr("file.discard", "Ne pas enregistrer"),
            Self::Cancel => tr("ui.cancel", "Annuler"),
        }
    }

    pub(crate) fn bounds(self, dialog: Viewport) -> Viewport {
        let index = match self {
            Self::Save => 0,
            Self::Discard => 1,
            Self::Cancel => 2,
        };
        let width = (dialog.width - 34) / 3;
        Viewport {
            x: dialog.x + 9 + index * (width + 8),
            y: dialog.bottom() - 34,
            width,
            height: 24,
        }
    }
}

#[derive(PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

pub struct Browser {
    pub directory: PathBuf,
    pub entries: Vec<(PathBuf, bool)>,
    pub selected: usize,
    pub offset: usize,
    pub truncated: bool,
}

impl Browser {
    pub const ROW: i32 = 19;
    pub const ROWS: usize = 11;

    fn open(path: &Path) -> Result<Self, String> {
        let directory = fs::canonicalize(path).map_err(|error| error.to_string())?;
        let mut entries = Vec::new();
        let mut files = fs::read_dir(&directory).map_err(|error| error.to_string())?;
        for entry in files.by_ref().take(4096) {
            let path = entry.map_err(|error| error.to_string())?.path();
            let directory = path.is_dir();
            entries.push((path, directory));
        }
        entries.sort_by(|(a, ad), (b, bd)| bd.cmp(ad).then(a.cmp(b)));
        if let Some(parent) = directory.parent() {
            entries.insert(0, (parent.to_path_buf(), true));
        }
        Ok(Self {
            directory,
            entries,
            selected: 0,
            offset: 0,
            truncated: files.next().is_some(),
        })
    }

    pub fn label(&self, index: usize) -> String {
        let (path, directory) = &self.entries[index];
        if self.directory.parent() == Some(path.as_path()) {
            return "↑  Dossier parent".into();
        }
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        if *directory {
            format!("[+] {name}")
        } else {
            name.into_owned()
        }
    }

    fn select(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.entries.len().saturating_sub(1));
        self.offset = self
            .offset
            .clamp(self.selected.saturating_sub(Self::ROWS - 1), self.selected);
    }
}

#[derive(Default)]
pub struct Files {
    path: Option<PathBuf>,
    stamp: Option<Stamp>,
    baseline: Option<u64>,
    after_save: Option<Transition>,
    pub dialog: Option<FileDialog>,
    pub quit: bool,
    last_directory: [Option<PathBuf>; 5],
}

pub struct FileDialog {
    action: Action,
    confirmation: Option<Confirmation>,
    pub(crate) leave_focus: LeaveChoice,
    pub(crate) leave_hover: Option<LeaveChoice>,
    pub(crate) input: TextInput,
    pub(crate) filename: TextInput,
    pub(crate) editing_name: bool,
    pub notice: String,
    pub browser: Option<Browser>,
    pub(crate) bays: Vec<(UnitId, bool)>,
    pub(crate) bay_offset: usize,
    pub(crate) bay_focus: Option<usize>,
}

impl FileDialog {
    pub fn bounds(&self, width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 650);
        let h = if self.browser.is_some() {
            154 + Browser::ROW * Browser::ROWS as i32
        } else if self.action == Action::StikbayBatch {
            258
        } else {
            135
        };
        let h = h + if self.is_batch() || !self.captures_text() {
            0
        } else {
            28
        };
        Viewport {
            x: (width - w) / 2,
            y: (height - h) / 2,
            width: w,
            height: h,
        }
    }

    pub fn input_area(bounds: Viewport, name: bool) -> Viewport {
        Viewport {
            x: bounds.x + 74,
            y: bounds.y + if name { 61 } else { 33 },
            width: bounds.width - 194,
            height: 24,
        }
    }

    pub fn browse_button(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.right() - 112,
            y: bounds.y + 33,
            width: 102,
            height: 24,
        }
    }

    pub fn bay_rows(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.x + 9,
            y: bounds.y + 87,
            width: bounds.width - 18,
            height: 5 * Browser::ROW,
        }
    }

    pub fn is_batch(&self) -> bool {
        self.action == Action::StikbayBatch
    }

    fn select_bay(&mut self, step: isize) {
        if self.bays.is_empty() {
            return;
        }
        let next = self
            .bay_focus
            .map_or(self.bay_offset, |row| row.saturating_add_signed(step))
            .min(self.bays.len() - 1);
        self.bay_focus = Some(next);
        self.bay_offset = self.bay_offset.clamp(next.saturating_sub(4), next);
    }

    pub fn browse_rows(&self, bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.x + 9,
            y: bounds.y + if self.is_batch() { 83 } else { 111 },
            width: bounds.width - 18,
            height: Browser::ROW * Browser::ROWS as i32,
        }
    }

    pub fn close(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.right() - 69,
            y: bounds.y + 3,
            width: 65,
            height: 19,
        }
    }

    pub fn button(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.right() - 200,
            y: bounds.bottom() - 32,
            width: 190,
            height: 23,
        }
    }

    pub fn title(&self) -> std::borrow::Cow<'static, str> {
        use crate::locale::text as tr;
        match self.confirmation {
            Some(Confirmation::Leave(Transition::New)) => tr("file.new", "NOUVELLE INSTALLATION"),
            Some(Confirmation::Leave(Transition::Quit)) => tr("file.quit", "QUITTER WIREBAY"),
            _ if self.action == Action::Open => tr("file.open", "OUVRIR UNE INSTALLATION"),
            _ if matches!(self.action, Action::PurchasesCsv(_)) => {
                tr("file.purchases", "EXPORTER LA LISTE D’ACHATS")
            }
            _ if self.action == Action::CableCsv => tr("file.cables", "EXPORTER LE CÂBLAGE CSV"),
            _ if matches!(self.action, Action::Stikbay(_) | Action::StikbayBatch) => {
                tr("file.stikbay", "EXPORTER LES ÉTIQUETTES STIKBAY")
            }
            _ => tr("file.save_as", "ENREGISTRER L’INSTALLATION SOUS"),
        }
    }

    pub fn action_label(&self) -> std::borrow::Cow<'static, str> {
        use crate::locale::text as tr;
        match self.confirmation {
            Some(Confirmation::Leave(_)) => self.leave_focus.label(),
            Some(Confirmation::Replace(_)) => tr("file.replace", "Remplacer le fichier"),
            None if self.action == Action::Open => tr("ui.open", "Ouvrir"),
            None if matches!(
                self.action,
                Action::CableCsv
                    | Action::PurchasesCsv(_)
                    | Action::Stikbay(_)
                    | Action::StikbayBatch
            ) =>
            {
                tr("ui.export", "Exporter")
            }
            None => tr("ui.save", "Enregistrer"),
        }
    }

    pub(crate) fn confirms_leave(&self) -> bool {
        matches!(self.confirmation, Some(Confirmation::Leave(_)))
    }

    fn leave_at(&self, width: i32, height: i32, at: P) -> Option<LeaveChoice> {
        let dialog = self.bounds(width, height);
        LeaveChoice::ALL
            .into_iter()
            .find(|choice| choice.bounds(dialog).contains(at))
    }

    pub fn captures_text(&self) -> bool {
        self.confirmation.is_none()
    }

    pub(crate) fn active(&mut self) -> &mut TextInput {
        if self.editing_name {
            &mut self.filename
        } else {
            &mut self.input
        }
    }

    fn set_path(&mut self, path: &Path) {
        if self.is_batch() || path.is_dir() {
            self.input = path.to_string_lossy().into_owned().into();
            self.filename = "".into();
        } else {
            let directory = path
                .parent()
                .filter(|directory| !directory.as_os_str().is_empty());
            self.input = directory
                .unwrap_or(Path::new("."))
                .to_string_lossy()
                .into_owned()
                .into();
            self.filename = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
                .into();
        }
    }

    fn path(&self) -> PathBuf {
        let expand = |input: &str| {
            input
                .strip_prefix("~/")
                .and_then(|tail| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(tail))
                })
                .unwrap_or_else(|| PathBuf::from(input))
        };
        let input = expand(self.input.value.trim());
        let name = self.filename.value.trim();
        if self.is_batch() || name.is_empty() || input.is_file() {
            input
        } else {
            input.join(expand(name))
        }
    }

    fn browse_to(&mut self, path: &Path) -> bool {
        match Browser::open(path) {
            Ok(browser) => {
                self.notice.clear();
                self.browser = Some(browser);
                true
            }
            Err(error) => {
                self.notice = error;
                false
            }
        }
    }

    fn choose_browser_entry(&mut self) {
        let browser = self.browser.as_ref().unwrap();
        let Some((path, directory)) = browser.entries.get(browser.selected).cloned() else {
            return;
        };
        if directory {
            if self.browse_to(&path) {
                self.input = path.to_string_lossy().into_owned().into();
            }
        } else if !self.is_batch() {
            self.set_path(&path);
            self.editing_name = true;
            self.browser = None;
            self.notice.clear();
        }
    }
}

impl Action {
    fn slot(self) -> usize {
        match self {
            Self::Open => 0,
            Self::SaveAs => 1,
            Self::CableCsv => 2,
            Self::PurchasesCsv(_) => 3,
            Self::Stikbay(_) | Self::StikbayBatch => 4,
        }
    }
}

fn project_face(view: View) -> ProjectFace {
    match view {
        View::Rear => ProjectFace::Rear,
        View::Front => ProjectFace::Front,
    }
}

fn project_view(face: ProjectFace) -> View {
    match face {
        ProjectFace::Rear => View::Rear,
        ProjectFace::Front => View::Front,
    }
}

impl App {
    pub(crate) fn project(&self) -> Project {
        let camera = |camera: Camera| CameraState {
            origin: [camera.origin.x, camera.origin.y],
            zoom: camera.zoom,
            auto_fit: camera.auto_fit,
        };
        let split = |axis| match axis {
            SplitAxis::SideBySide => ProjectSplit::SideBySide,
            SplitAxis::Stacked => ProjectSplit::Stacked,
        };
        let mut dock = self.dock.clone();
        if let Some((field, input)) = &self.studio_edit {
            dock.studio[*field].clone_from(&input.value);
        }
        let mut project = Project {
            document: self.doc.clone(),
            sources: self.signal_sources.clone(),
            tests: self
                .paths
                .cases
                .iter()
                .map(|case| case.test.clone())
                .collect(),
            layout: ProjectLayout {
                device_palette: self.project_device_palette,
                legacy_device_palette: false,
                dock,
                frames: self.frames.clone(),
                rear: self
                    .layout
                    .blocks
                    .iter()
                    .filter(|&(&id, _)| !self.doc.front_source(id))
                    .map(|(&id, block)| {
                        (
                            id,
                            Placement {
                                position: [block.pos.x, block.pos.y],
                                horizontal: block.horizontal,
                                color: self.module_colors.get(&id).copied(),
                            },
                        )
                    })
                    .collect(),
                front: self
                    .front_layout
                    .blocks
                    .iter()
                    .filter(|&(&id, _)| self.doc.front_source(id))
                    .map(|(&id, block)| (id, [block.pos.x, block.pos.y]))
                    .collect(),
                face: match self.view {
                    View::Rear => ProjectFace::Rear,
                    View::Front => ProjectFace::Front,
                },
                pane_faces: self.split.map(|_| self.panes.map(project_face)),
                active_pane: if self.split.is_some() {
                    self.active_pane
                } else {
                    usize::from(self.view == View::Front)
                },
                split: self.split.map(split),
                last_split: split(self.last_split),
                split_ratio: self.split_ratio,
                rear_camera: Some(camera(self.camera)),
                front_camera: Some(camera(self.front_camera)),
                show_rear_links: true,
                open_relations: Default::default(),
                suspended_relations: None,
                unfolded: self.unfolded.clone(),
                show_connector_icons: self.show_connector_icons,
                routes: self
                    .routes
                    .iter()
                    .filter(|((id, ret), _)| {
                        self.doc
                            .cables
                            .get(id)
                            .is_some_and(|c| !ret || c.third_end().is_some())
                    })
                    .map(|(&key, value)| (key, value.clone()))
                    .collect(),
            },
        };
        if project.layout.device_palette.is_none() && project.has_indexed_device_colors() {
            project.layout.device_palette = Some(*self.device_palette());
        }
        project
    }

    pub(crate) fn set_file_baseline(&mut self) {
        self.files.baseline = self.project().revision().ok();
    }

    pub(super) fn project_changed(&self) -> bool {
        self.project()
            .revision()
            .map_or(true, |current| Some(current) != self.files.baseline)
    }

    pub(crate) fn from_project(width: i32, height: i32, path: PathBuf, project: Project) -> Self {
        let mut app = Self::with_document(width, height, project.document);
        let layout = project.layout;
        app.project_device_palette = layout.device_palette.or_else(|| {
            layout
                .legacy_device_palette
                .then(super::preferences::Preferences::historical_device_palette)
        });
        app.dock = layout.dock;
        app.frames = layout.frames;
        app.unfolded = layout.unfolded;
        app.routes = layout.routes;
        for (id, placement) in layout.rear {
            if app.layout.blocks[&id].horizontal != placement.horizontal {
                app.layout.rotate(&app.doc, id);
            }
            app.set_panel_position(id, p(placement.position[0], placement.position[1]));
            if let Some(color) = placement.color {
                app.module_colors.insert(id, color);
            }
        }
        for (&id, &[x, y]) in &layout.front {
            if app.doc.front_source(id) {
                app.set_panel_position(id, p(x, y));
            }
        }
        app.sync_racks();
        let front_camera = layout.front_camera.map(|mut camera| {
            if !camera.auto_fit {
                let center = p(
                    camera.origin[0]
                        + f64::from(app.front_camera.viewport.width) / camera.zoom / 2.,
                    camera.origin[1]
                        + f64::from(app.front_camera.viewport.height) / camera.zoom / 2.,
                );
                let distance = |pos: P| {
                    let delta = pos - center;
                    delta.x.hypot(delta.y)
                };
                let closest = layout
                    .front
                    .iter()
                    .map(|(&id, &[x, y])| (id, p(x, y)))
                    .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)));
                if let Some((id, old)) = closest {
                    let delta = app.layout.blocks[&id].pos - old;
                    camera.origin[0] += delta.x;
                    camera.origin[1] += delta.y;
                }
            }
            camera
        });
        let split = |axis| match axis {
            ProjectSplit::SideBySide => SplitAxis::SideBySide,
            ProjectSplit::Stacked => SplitAxis::Stacked,
        };
        let face = match layout.face {
            ProjectFace::Rear => View::Rear,
            ProjectFace::Front => View::Front,
        };
        app.split = layout.split.map(split);
        let faces = layout
            .pane_faces
            .map(|faces| faces.map(project_view))
            .unwrap_or([View::Rear, View::Front]);
        app.active_pane = if app.split.is_some() {
            if layout.pane_faces.is_some() {
                layout.active_pane.min(1)
            } else {
                usize::from(face == View::Front)
            }
        } else {
            0
        };
        app.view = if app.split.is_some() {
            faces[app.active_pane]
        } else {
            face
        };
        app.panes = if app.split.is_some() {
            faces
        } else {
            [face, face.other()]
        };
        app.pane_cursor.set(app.active_pane);
        app.last_split = app.split.unwrap_or_else(|| split(layout.last_split));
        app.split_ratio = layout.split_ratio;
        for (camera, saved) in [
            (&mut app.camera, layout.rear_camera),
            (&mut app.front_camera, front_camera),
        ] {
            if let Some(saved) = saved {
                camera.origin = p(saved.origin[0], saved.origin[1]);
                camera.zoom = saved.zoom;
                camera.auto_fit = saved.auto_fit;
            }
        }
        app.update_viewports();
        if app.camera.auto_fit {
            app.layout.fit(&mut app.camera, &app.rack_bounds);
        }
        if app.front_camera.auto_fit {
            app.front_layout
                .fit(&mut app.front_camera, &app.rack_bounds);
        }
        app.show_connector_icons = layout.show_connector_icons;
        app.signal_sources = project.sources;
        app.paths.cases = project
            .tests
            .into_iter()
            .map(|test| {
                let result = test.inactive();
                super::paths::PathCase { test, result }
            })
            .collect();
        app.files.stamp = Stamp::read(&path);
        app.status = format!("Installation ouverte / {}", path.display());
        app.files.path = Some(path);
        app.set_file_baseline();
        app
    }

    pub(super) fn new_project(&mut self) {
        self.request_transition(Transition::New);
    }

    pub(super) fn open_file_dialog(&mut self) {
        self.start_file_dialog(Action::Open);
    }

    pub(super) fn save_file_as(&mut self) {
        self.start_file_dialog(Action::SaveAs);
    }

    pub(super) fn export_csv(&mut self) {
        self.start_export(Action::CableCsv, "cablage.csv");
    }

    pub(super) fn export_purchases(&mut self, cover_presets: bool) {
        self.start_export(Action::PurchasesCsv(cover_presets), "achats.csv");
    }

    fn stikbay_filename(&self, unit: UnitId, with_id: bool) -> String {
        let alias: String = self
            .doc
            .alias(unit)
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
            .collect();
        if with_id || alias.is_empty() {
            format!("{alias}-{}.stikbay.json", unit.0)
        } else {
            format!("{alias}.stikbay.json")
        }
    }

    pub(super) fn export_stikbay(&mut self, unit: UnitId) {
        self.start_export(Action::Stikbay(unit), &self.stikbay_filename(unit, false));
    }

    pub(super) fn export_stikbay_batch(&mut self) {
        self.start_file_dialog(Action::StikbayBatch);
        self.files.dialog.as_mut().unwrap().bays = self
            .doc
            .units()
            .filter(|&unit| self.doc.is_bay(unit))
            .map(|unit| (unit, true))
            .collect();
    }

    fn stikbay_paths(&self, folder: &Path) -> Vec<(UnitId, PathBuf)> {
        self.files
            .dialog
            .as_ref()
            .unwrap()
            .bays
            .iter()
            .filter(|(_, chosen)| *chosen)
            .map(|&(unit, _)| (unit, folder.join(self.stikbay_filename(unit, true))))
            .collect()
    }

    fn start_export(&mut self, action: Action, filename: &str) {
        self.start_file_dialog(action);
        let dialog = self.files.dialog.as_mut().unwrap();
        dialog.filename = filename.into();
        dialog.filename.select_all();
    }

    fn start_file_dialog(&mut self, action: Action) {
        let mut input = self.files.path.as_ref().map_or_else(
            || {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("installation.wirebay.json")
            },
            Clone::clone,
        );
        if action == Action::StikbayBatch || action == Action::Open && self.files.path.is_none() {
            input.pop();
        }
        if let Some(directory) = &self.files.last_directory[action.slot()] {
            input = if matches!(action, Action::Open | Action::StikbayBatch) {
                directory.clone()
            } else {
                directory.join(input.file_name().unwrap_or_default())
            };
        }
        let mut dialog = FileDialog {
            action,
            input: "".into(),
            filename: "".into(),
            editing_name: !matches!(action, Action::Open | Action::StikbayBatch),
            notice: String::new(),
            confirmation: None,
            leave_focus: LeaveChoice::Cancel,
            leave_hover: None,
            browser: None,
            bays: Vec::new(),
            bay_offset: 0,
            bay_focus: None,
        };
        dialog.set_path(&input);
        if dialog.editing_name {
            dialog.filename.select_all();
        }
        self.files.dialog = Some(dialog);
    }

    pub(super) fn save_file(&mut self) {
        let Some(path) = self.files.path.clone() else {
            self.save_file_as();
            return;
        };
        if self.files.stamp != Stamp::read(&path) && path.exists() {
            self.start_file_dialog(Action::SaveAs);
            self.confirm_file(
                Confirmation::Replace(path),
                "Le fichier a changé depuis son ouverture.",
            );
        } else if let Err(error) = self.write_file(&path, true) {
            self.start_file_dialog(Action::SaveAs);
            self.file_error(error);
        }
    }

    fn write_file(&mut self, path: &Path, replace: bool) -> Result<(), String> {
        let project = self.project();
        let revision = project.revision().map_err(|error| error.to_string())?;
        project.save(path, replace)?;
        self.project_device_palette = project.layout.device_palette;
        self.remember_file_directory(Action::SaveAs, path);
        self.files.path = Some(path.to_path_buf());
        self.files.stamp = Stamp::read(path);
        self.files.baseline = Some(revision);
        self.files.dialog = None;
        self.status = format!("Installation enregistrée / {}", path.display());
        if let Some(transition) = self.files.after_save.take() {
            // Le projet ouvert peut être celui que l'on vient de sauvegarder.
            let transition = match transition {
                Transition::Open(target, _, _)
                    if fs::canonicalize(path).is_ok_and(|saved| saved == target) =>
                {
                    let stamp = Stamp::read(&target);
                    Transition::Open(target, Box::new(project), stamp)
                }
                other => other,
            };
            self.finish_transition(transition);
        }
        Ok(())
    }

    fn save_stikbay_unit(&self, unit: UnitId, path: &Path, replace: bool) -> Result<(), String> {
        self.doc.save_stikbay(
            unit,
            path,
            replace,
            |peer| {
                let index = self.module_color_index(peer);
                let palette = if self.module_colors.contains_key(&peer) {
                    self.device_palette()
                } else {
                    &self.theme.devices
                };
                Some(palette[index])
            },
            |color| match color {
                crate::document::PatchColor::Palette(n) => self
                    .preferences
                    .labels
                    .get(n as usize)
                    .copied()
                    .unwrap_or_else(|| color.rgb()),
                _ => color.rgb(),
            },
        )
    }

    fn write_dialog_file(&mut self, path: &Path, replace: bool) -> Result<(), String> {
        let action = self.files.dialog.as_ref().unwrap().action;
        let label = match action {
            Action::CableCsv => {
                self.doc
                    .save_cable_csv(path, replace)
                    .map_err(|error| error.to_string())?;
                "Câblage exporté"
            }
            Action::PurchasesCsv(cover_presets) => {
                let csv = self.doc.inventory().purchases_csv(cover_presets);
                wirebay::document::project::atomic_write(path, csv.as_bytes(), replace)
                    .map_err(|error| error.to_string())?;
                "Liste d’achats exportée"
            }
            Action::Stikbay(unit) => {
                self.save_stikbay_unit(unit, path, replace)?;
                "Étiquettes Stikbay exportées"
            }
            Action::StikbayBatch => {
                for (index, (unit, target)) in self.stikbay_paths(path).into_iter().enumerate() {
                    self.save_stikbay_unit(unit, &target, replace)
                        .map_err(|error| {
                            format!("{index} écrit(s) / {} / {error}", target.display())
                        })?;
                }
                "Étiquettes Stikbay exportées"
            }
            _ => return self.write_file(path, replace),
        };
        self.remember_file_directory(action, path);
        self.files.dialog = None;
        self.status = format!("{label} / {}", path.display());
        Ok(())
    }

    pub(crate) fn request_quit(&mut self) {
        if self.files.quit {
            return;
        }
        if self.files.after_save.is_none() {
            self.request_transition(Transition::Quit);
        }
    }

    fn request_transition(&mut self, transition: Transition) {
        if self.project_changed() {
            if self.files.dialog.is_none() {
                self.start_file_dialog(Action::Open);
            }
            self.confirm_file(
                Confirmation::Leave(transition),
                &crate::locale::text(
                    "file.dirty",
                    "L’installation contient des modifications non enregistrées.",
                ),
            );
        } else {
            self.finish_transition(transition);
        }
    }

    fn finish_transition(&mut self, transition: Transition) {
        match transition {
            Transition::New => {
                let mut next = Self::with_document(
                    self.width,
                    self.height,
                    crate::document::Document::empty(),
                );
                next.set_split(Some(SplitAxis::SideBySide));
                next.set_file_baseline();
                next.status = crate::locale::text("file.created", "Nouvelle installation").into();
                self.replace_project(next);
            }
            Transition::Open(path, project, stamp) => {
                if stamp != Stamp::read(&path) {
                    self.start_file_dialog(Action::Open);
                    self.files.dialog.as_mut().unwrap().set_path(&path);
                    self.file_error(
                        crate::locale::text(
                            "file.changed",
                            "Le fichier a changé depuis sa lecture. Ouvrez-le à nouveau.",
                        )
                        .into(),
                    );
                } else {
                    self.open_project(path, *project, stamp);
                }
            }
            Transition::Quit => {
                self.files.dialog = None;
                self.files.quit = true;
            }
        }
    }

    fn leave_choice(&mut self, choice: LeaveChoice) {
        let Some(Confirmation::Leave(transition)) = self
            .files
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.confirmation.take())
        else {
            return;
        };
        self.close_file_dialog();
        match choice {
            LeaveChoice::Save => {
                self.files.after_save = Some(transition);
                self.save_file();
            }
            LeaveChoice::Discard => self.finish_transition(transition),
            LeaveChoice::Cancel => (),
        }
    }

    pub(super) fn release_file_choice(&mut self, choice: LeaveChoice) {
        if self
            .files
            .dialog
            .as_ref()
            .is_some_and(|dialog| dialog.leave_hover == Some(choice))
        {
            self.leave_choice(choice);
        }
    }

    pub(super) fn file_motion(&mut self, point: Option<P>) -> bool {
        let Some(dialog) = &mut self.files.dialog else {
            return false;
        };
        if !dialog.confirms_leave() {
            return false;
        }
        let hover = point.and_then(|point| dialog.leave_at(self.width, self.height, point));
        std::mem::replace(&mut dialog.leave_hover, hover) != hover
    }

    fn file_error(&mut self, error: String) {
        if let Some(dialog) = &mut self.files.dialog {
            dialog.notice = error;
        }
    }

    fn confirm_file(&mut self, confirmation: Confirmation, message: &str) {
        let dialog = self.files.dialog.as_mut().unwrap();
        dialog.confirmation = Some(confirmation);
        dialog.leave_focus = LeaveChoice::Cancel;
        dialog.leave_hover = None;
        dialog.browser = None;
        dialog.notice = message.into();
    }

    fn open_project(&mut self, path: PathBuf, project: Project, stamp: Option<Stamp>) {
        self.remember_file_directory(Action::Open, &path);
        let mut next = Self::from_project(self.width, self.height, path, project);
        next.files.stamp = stamp;
        self.replace_project(next);
    }

    fn replace_project(&mut self, mut next: Self) {
        next.animate_signal = self.animate_signal;
        next.updates = std::mem::take(&mut self.updates);
        next.keymap = std::mem::take(&mut self.keymap);
        next.preferences = std::mem::take(&mut self.preferences);
        next.theme = self.theme;
        next.cable_palette = self.cable_palette;
        next.theme_issue = self.theme_issue.take();
        next.keymap_error = self.keymap_error.take();
        next.files.last_directory = std::mem::take(&mut self.files.last_directory);
        next.set_file_baseline();
        *self = next;
    }

    pub(crate) fn load_file_directories(&mut self) {
        if let Some(directories) = config_directory()
            .and_then(|directory| fs::read(directory.join("file-directories.json")).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
        {
            self.files.last_directory = directories;
        }
    }

    fn remember_file_directory(&mut self, action: Action, path: &Path) {
        if let Some(parent) = fs::canonicalize(path).ok().and_then(|p| {
            if p.is_dir() {
                Some(p)
            } else {
                p.parent().map(Path::to_path_buf)
            }
        }) {
            self.files.last_directory[action.slot()] = Some(parent);
        }
        #[cfg(not(test))]
        if let Some(directory) = config_directory() {
            if let Ok(data) = serde_json::to_vec_pretty(&self.files.last_directory) {
                let saved = fs::create_dir_all(&directory).and_then(|()| {
                    wirebay::document::project::atomic_write(
                        &directory.join("file-directories.json"),
                        &data,
                        true,
                    )
                });
                if let Err(error) = saved {
                    eprintln!("Wirebay / dossiers récents / {error}");
                }
            }
        }
    }

    fn apply_file_dialog(&mut self) {
        let Some(dialog) = &mut self.files.dialog else {
            return;
        };
        if dialog.confirms_leave() {
            let choice = dialog.leave_focus;
            self.leave_choice(choice);
            return;
        }
        if let Some(Confirmation::Replace(path)) = dialog.confirmation.take() {
            if let Err(error) = self.write_dialog_file(&path, true) {
                self.file_error(error);
            }
            return;
        }
        if dialog.input.value.trim().is_empty() && dialog.filename.value.trim().is_empty() {
            self.file_error("Indiquer un chemin de fichier".into());
            return;
        }
        let path = dialog.path();
        if dialog.is_batch() {
            let targets = self.stikbay_paths(&path);
            if !path.is_dir() {
                self.file_error("Choisir un dossier existant".into());
            } else if targets.is_empty() {
                self.file_error("Cocher au moins une patchbay".into());
            } else if targets.iter().any(|(_, file)| file.is_dir()) {
                self.file_error("Un dossier porte déjà le nom d’un export".into());
            } else if targets
                .iter()
                .any(|(_, file)| fs::symlink_metadata(file).is_ok())
            {
                self.confirm_file(
                    Confirmation::Replace(path),
                    "Des exports existent déjà. Remplacer les fichiers du lot ?",
                );
            } else if let Err(error) = self.write_dialog_file(&path, false) {
                self.file_error(error);
            }
            return;
        }
        if path.is_dir() {
            dialog.browse_to(&path);
            return;
        }
        if dialog.action == Action::Open {
            let path = fs::canonicalize(&path).unwrap_or(path);
            let stamp = Stamp::read(&path);
            match Project::load(&path) {
                Ok(project) => {
                    self.request_transition(Transition::Open(path, Box::new(project), stamp));
                }
                Err(error) => self.file_error(error),
            }
        } else if fs::symlink_metadata(&path).is_ok() {
            self.confirm_file(
                Confirmation::Replace(path),
                "Un fichier existe déjà à cet emplacement.",
            );
        } else if let Err(error) = self.write_dialog_file(&path, false) {
            self.file_error(error);
        }
    }

    fn close_file_dialog(&mut self) {
        self.files.dialog = None;
        self.files.after_save = None;
    }

    pub(super) fn file_key(&mut self, chord: Chord, sym: u32) {
        let Some(dialog) = &mut self.files.dialog else {
            return;
        };
        if let Some(browser) = &mut dialog.browser {
            match chord.key() {
                ESC | 0xff09 => dialog.browser = None,
                0xff52 => browser.select(-1),
                0xff54 => browser.select(1),
                0xff55 => browser.select(-(Browser::ROWS as isize)),
                0xff56 => browser.select(Browser::ROWS as isize),
                ENTER => dialog.choose_browser_entry(),
                _ => (),
            }
            return;
        }
        if dialog.confirms_leave() {
            match chord.key() {
                ESC => self.close_file_dialog(),
                ENTER | 0xff8d | 0x20 => self.apply_file_dialog(),
                0xff09 | 0xfe20 | 0xff51 | 0xff53 => {
                    let reverse =
                        chord.modifiers() & SHIFT != 0 || matches!(chord.key(), 0xfe20 | 0xff51);
                    dialog.leave_focus = dialog.leave_focus.next(reverse);
                }
                _ => {}
            }
            return;
        }
        match chord.key() {
            ESC => self.close_file_dialog(),
            ENTER => self.apply_file_dialog(),
            _ if !dialog.captures_text() => (),
            0xff52 | 0xff54 if dialog.is_batch() => {
                dialog.select_bay(if chord.key() == 0xff52 { -1 } else { 1 });
            }
            0x20 if dialog.bay_focus.is_some() && chord.modifiers() == 0 => {
                if let Some((_, checked)) =
                    dialog.bay_focus.and_then(|row| dialog.bays.get_mut(row))
                {
                    *checked = !*checked;
                }
            }
            0xfe20 | 0xff09 if !dialog.is_batch() && chord.modifiers() & SHIFT != 0 => {
                dialog.editing_name = !dialog.editing_name;
            }
            0xff09 => {
                let path = dialog.path();
                let directory = if path.is_dir() {
                    &path
                } else {
                    path.parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .unwrap_or(Path::new("."))
                };
                dialog.browse_to(directory);
            }
            _ => {
                dialog.bay_focus = None;
                if dialog.active().key(chord, sym) {
                    dialog.notice.clear();
                }
            }
        }
    }

    pub(super) fn file_press(&mut self, button: u8, at: P, extend: bool) {
        let Some(dialog) = &mut self.files.dialog else {
            return;
        };
        let bounds = dialog.bounds(self.width, self.height);
        if dialog.confirms_leave() {
            if button == 1 {
                if let Some(choice) = dialog.leave_at(self.width, self.height, at) {
                    dialog.leave_hover = Some(choice);
                    self.drag = Some(Drag::FileChoice(choice));
                }
            }
            return;
        }
        let list = dialog.browse_rows(bounds);
        if button == 1 && FileDialog::button(bounds).contains(at) {
            self.apply_file_dialog();
        } else if button == 1 && (FileDialog::close(bounds).contains(at) || !bounds.contains(at)) {
            self.close_file_dialog();
        } else if button == 1
            && dialog.captures_text()
            && FileDialog::browse_button(bounds).contains(at)
        {
            if dialog.browser.is_some() {
                dialog.browser = None;
            } else {
                self.file_key(Chord::new(0xff09, 0), 0);
            }
        } else if button == 1
            && dialog.captures_text()
            && [false, true].into_iter().any(|name| {
                (!name || !dialog.is_batch()) && FileDialog::input_area(bounds, name).contains(at)
            })
        {
            dialog.browser = None;
            let name = !dialog.is_batch() && FileDialog::input_area(bounds, true).contains(at);
            dialog.editing_name = name;
            dialog.bay_focus = None;
            let area = FileDialog::input_area(bounds, name);
            self.begin_text_selection(
                TextField::File(name),
                Viewport {
                    x: area.x + 6,
                    y: area.y + 6,
                    width: area.width - 12,
                    height: 14,
                },
                at,
                extend,
            );
        } else if dialog.is_batch() && dialog.captures_text() && dialog.browser.is_none() {
            let rows = FileDialog::bay_rows(bounds);
            let x = at.x as i32;
            let y = at.y as i32;
            if button == 1
                && (bounds.y + 61..rows.y).contains(&y)
                && (rows.x..rows.x + 144).contains(&x)
            {
                let chosen = x < rows.x + 72;
                for (_, checked) in &mut dialog.bays {
                    *checked = chosen;
                }
            } else if rows.contains(at) {
                match button {
                    1 => {
                        let index = dialog.bay_offset + ((y - rows.y) / Browser::ROW) as usize;
                        if let Some((_, chosen)) = dialog.bays.get_mut(index) {
                            dialog.bay_focus = Some(index);
                            *chosen = !*chosen;
                        }
                    }
                    4 | 5 => {
                        dialog.bay_offset = dialog
                            .bay_offset
                            .saturating_add_signed(if button == 4 { -3 } else { 3 })
                            .min(dialog.bays.len().saturating_sub(5));
                    }
                    _ => {}
                }
            }
        } else if let Some(browser) = &mut dialog.browser {
            if button == 1 && (bounds.y + 33..bounds.y + 57).contains(&(at.y as i32)) {
                dialog.browser = None;
                return;
            }
            if list.contains(at) {
                match button {
                    4 => browser.select(-3),
                    5 => browser.select(3),
                    1 => {
                        let index =
                            browser.offset + ((at.y as i32 - list.y) / Browser::ROW) as usize;
                        if index < browser.entries.len() {
                            browser.selected = index;
                            dialog.choose_browser_entry();
                        }
                    }
                    _ => (),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn project_palette_pins_indexed_colors_and_is_loaded_ahead_of_local_defaults() {
        let mut app = App::with_document(1024, 600, Document::empty());
        let bay = app.doc.install_patchbay(4).unwrap();
        app.place_unit(bay);
        assert_eq!(app.project().layout.device_palette, None);

        app.module_colors.insert(bay, 5);
        let project = app.project();
        assert_eq!(project.layout.device_palette, Some(*app.device_palette()));
        assert_eq!(project.layout.rear[&bay].color, Some(5));

        let mut next = App::from_project(1024, 600, PathBuf::from("palette.json"), project);
        next.preferences.devices[5] = 0x123456;
        assert_ne!(next.device_palette()[5], next.preferences.devices[5]);
        assert!(!next.project_changed());

        next.project_device_palette.as_mut().unwrap()[5] = 0x987654;
        assert_eq!(next.project().layout.device_palette.unwrap()[5], 0x987654);
        assert_eq!(next.project().layout.rear[&bay].color, Some(5));
        assert!(next.project_changed());
    }

    #[test]
    fn file_browser_keeps_save_name_and_requires_overwrite_confirmation() {
        let root = std::env::temp_dir().join(format!("wirebay-browse-{}", std::process::id()));
        let subfolder = root.join("Régie A");
        fs::create_dir_all(&subfolder).unwrap();
        let mut app = App::with_document(1024, 600, Document::empty());
        app.save_file_as();
        let dialog = app.files.dialog.as_mut().unwrap();
        dialog.set_path(&root.join("studio.wirebay.json"));
        app.file_key(Chord::new(0xff09, 0), 0);
        app.file_key(Chord::new(0xff54, 0), 0);
        app.file_key(Chord::new(ENTER, 0), 0);
        let file = subfolder.join("studio.wirebay.json");
        assert_eq!(app.files.dialog.as_ref().unwrap().path(), file);
        fs::write(&file, b"initial").unwrap();
        app.apply_file_dialog();
        assert!(matches!(
            app.files.dialog.as_ref().unwrap().confirmation,
            Some(Confirmation::Replace(_))
        ));
        assert_eq!(fs::read(&file).unwrap(), b"initial");
        app.apply_file_dialog();
        assert!(Project::load(&file).is_ok());
        app.open_file_dialog();
        app.file_key(Chord::new(0xff09, 0), 0);
        app.file_key(Chord::new(0xff54, 0), 0);
        app.file_key(Chord::new(ENTER, 0), 0);
        app.apply_file_dialog();
        assert_eq!(app.files.path.as_ref(), Some(&file));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn new_waits_for_a_successful_save_and_forgets_the_old_path() {
        let directory = std::env::temp_dir().join(format!("wirebay-new-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let saved = directory.join("atelier.wirebay.json");
        let mut app = App::with_document(1024, 600, Document::empty());
        let bay = app.doc.install_patchbay(8).unwrap();
        app.place_unit(bay);
        app.preferences.effects = false;
        app.theme.devices[0] = 0x123456;
        app.theme_issue = Some("Diagnostic".into());

        app.new_project();
        app.file_key(Chord::new(ENTER, 0), ENTER);
        assert!(app.doc.is_bay(bay), "default action cancels");

        app.new_project();
        app.leave_choice(LeaveChoice::Save);
        let invalid = directory.join("missing").join("studio.wirebay.json");
        app.files.dialog.as_mut().unwrap().set_path(&invalid);
        app.apply_file_dialog();
        assert!(!app.files.dialog.as_ref().unwrap().notice.is_empty());
        assert!(app.doc.is_bay(bay));
        assert!(app.files.after_save.is_some());
        app.file_key(Chord::new(ESC, 0), ESC);
        assert!(app.files.after_save.is_none());
        assert!(app.doc.is_bay(bay));

        app.new_project();
        app.leave_choice(LeaveChoice::Save);
        app.files.dialog.as_mut().unwrap().set_path(&saved);
        app.apply_file_dialog();
        assert_eq!(Project::load(&saved).unwrap().document.count(), 1);
        assert!(app.files.path.is_none());
        assert_eq!(app.doc.count(), 0);
        assert!(!app.project_changed());
        assert!(!app.preferences.effects);
        assert_eq!(app.theme.devices[0], 0x123456);
        assert_eq!(app.theme_issue.as_deref(), Some("Diagnostic"));
        app.save_file();
        assert!(app.files.dialog.as_ref().unwrap().captures_text());
        assert_eq!(Project::load(&saved).unwrap().document.count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn open_leaves_current_document_in_place_if_the_destination_changes() {
        let directory =
            std::env::temp_dir().join(format!("wirebay-open-race-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let destination = directory.join("atelier.wirebay.json");
        let mut app = App::with_document(1024, 600, Document::empty());
        app.project().save(&destination, false).unwrap();
        let bay = app.doc.install_patchbay(8).unwrap();
        app.place_unit(bay);
        app.open_file_dialog();
        app.files.dialog.as_mut().unwrap().set_path(&destination);
        app.apply_file_dialog();
        fs::write(&destination, b"external revision").unwrap();
        app.leave_choice(LeaveChoice::Discard);
        assert!(app.doc.is_bay(bay));
        assert!(app.files.path.is_none());
        assert!(!app.files.dialog.as_ref().unwrap().notice.is_empty());
        assert_eq!(fs::read(&destination).unwrap(), b"external revision");
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reopening_the_current_path_after_save_uses_the_new_revision() {
        let directory = std::env::temp_dir().join(format!("wirebay-reopen-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let saved = directory.join("atelier.wirebay.json");
        let mut app = App::with_document(1024, 600, Document::empty());
        app.write_file(&saved, false).unwrap();
        let bay = app.doc.install_patchbay(8).unwrap();
        app.place_unit(bay);
        app.open_file_dialog();
        app.files.dialog.as_mut().unwrap().set_path(&saved);
        app.apply_file_dialog();
        app.leave_choice(LeaveChoice::Save);
        assert!(app.doc.is_bay(bay));
        assert_eq!(app.files.path.as_ref(), Some(&saved));
        assert!(!app.project_changed());
        assert!(app.files.dialog.is_none());
        app.doc.install_patchbay(4).unwrap();
        app.request_quit();
        app.leave_choice(LeaveChoice::Cancel);
        assert!(!app.files.quit);
        app.request_quit();
        app.leave_choice(LeaveChoice::Discard);
        assert!(app.files.quit);
        assert_eq!(Project::load(&saved).unwrap().document.count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn bad_open_and_cancel_preserve_edits_until_an_explicit_replacement() {
        let directory =
            std::env::temp_dir().join(format!("wirebay-files-ui-{}", std::process::id()));
        fs::create_dir(&directory).unwrap();
        let saved = directory.join("atelier");
        let corrupt = directory.join("corrompu");
        fs::write(&corrupt, b"{").unwrap();
        let mut app = App::with_document(1024, 600, Document::empty());
        let bay = app.doc.install_patchbay(8).unwrap();
        app.place_unit(bay);
        app.set_split(Some(SplitAxis::Stacked));
        app.set_split(None);
        let initial = app.layout.blocks[&bay].pos.x;
        app.write_file(&saved, false).unwrap();
        assert!(!app.project_changed());
        app.camera.origin.x += 8.;
        assert!(!app.project_changed());
        app.layout.blocks.get_mut(&bay).unwrap().pos.x += 16.;
        assert!(app.project_changed());
        app.open_file_dialog();
        app.files.dialog.as_mut().unwrap().set_path(&corrupt);
        app.apply_file_dialog();
        assert!(!app.files.dialog.as_ref().unwrap().notice.is_empty());
        assert_eq!(app.layout.blocks[&bay].pos.x, initial + 16.);
        app.files.dialog.as_mut().unwrap().set_path(&saved);
        app.apply_file_dialog();
        assert!(matches!(
            app.files.dialog.as_ref().unwrap().confirmation,
            Some(Confirmation::Leave(Transition::Open(..)))
        ));
        app.file_key(Chord::new(ESC, 0), ESC);
        assert_eq!(app.layout.blocks[&bay].pos.x, initial + 16.);
        app.open_file_dialog();
        app.apply_file_dialog();
        app.leave_choice(LeaveChoice::Discard);
        assert_eq!(app.layout.blocks[&bay].pos.x, initial);
        assert_eq!(app.split, None);
        assert_eq!(app.last_split, SplitAxis::Stacked);
        assert!(app.files.dialog.is_none());
        assert!(!app.project_changed());
        fs::remove_dir_all(directory).unwrap();
    }
}

#[test]
fn stikbay_batch_lists_installed_bays_and_confirms_before_replacing() {
    use crate::document::Document;
    let mut app = App::with_document(1024, 600, Document::dense_console());
    let root = std::env::temp_dir().join(format!("wirebay-stikbay-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    app.export_stikbay_batch();
    app.files.dialog.as_mut().unwrap().input = root.to_string_lossy().into_owned().into();
    let targets = app.stikbay_paths(&root);
    assert_eq!(targets.len(), 3);
    fs::write(&targets[2].1, b"preserve until confirmed").unwrap();
    app.apply_file_dialog();
    assert!(matches!(
        app.files.dialog.as_ref().unwrap().confirmation,
        Some(Confirmation::Replace(_))
    ));
    assert!(!targets[0].1.exists());
    assert_eq!(
        fs::read(&targets[2].1).unwrap(),
        b"preserve until confirmed"
    );
    app.apply_file_dialog();
    for (_, path) in targets {
        let json: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["channels"].as_array().unwrap().len(), 24);
    }
    fs::remove_dir_all(root).unwrap();
}
