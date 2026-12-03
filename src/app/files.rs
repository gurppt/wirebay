use super::{App, SplitAxis, View};
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    layout::{p, Camera, Viewport, P},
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
    Stikbay(crate::instance::UnitId),
}

enum Confirmation {
    Open(PathBuf, Box<Project>),
    Replace(PathBuf),
    Quit,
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

#[derive(Default)]
pub struct Files {
    path: Option<PathBuf>,
    stamp: Option<Stamp>,
    baseline: Option<u64>,
    pub dialog: Option<FileDialog>,
    pub quit: bool,
}

pub struct FileDialog {
    action: Action,
    confirmation: Option<Confirmation>,
    pub input: String,
    pub notice: String,
    pub replace_text: bool,
}

impl FileDialog {
    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 650);
        Viewport {
            x: (width - w) / 2,
            y: (height - 135) / 2,
            width: w,
            height: 135,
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

    pub fn title(&self) -> &'static str {
        match self.confirmation {
            Some(Confirmation::Quit) => "QUITTER WIREBAY",
            _ if self.action == Action::Open => "OUVRIR UNE INSTALLATION",
            _ if self.action == Action::CableCsv => "EXPORTER LE CÂBLAGE CSV",
            _ if matches!(self.action, Action::Stikbay(_)) => "EXPORTER LES ÉTIQUETTES STIKBAY",
            _ => "ENREGISTRER L’INSTALLATION SOUS",
        }
    }

    pub fn action_label(&self) -> &'static str {
        match self.confirmation {
            Some(Confirmation::Open(..)) => "Ouvrir sans enregistrer",
            Some(Confirmation::Replace(_)) => "Remplacer le fichier",
            Some(Confirmation::Quit) => "Quitter sans enregistrer",
            None if self.action == Action::Open => "Ouvrir",
            None if matches!(self.action, Action::CableCsv | Action::Stikbay(_)) => "Exporter",
            None => "Enregistrer",
        }
    }

    pub fn captures_text(&self) -> bool {
        self.confirmation.is_none()
    }
}

impl App {
    fn project(&self) -> Project {
        let camera = |camera: Camera| CameraState {
            origin: [camera.origin.x, camera.origin.y],
            zoom: camera.zoom,
            auto_fit: camera.auto_fit,
        };
        let split = |axis| match axis {
            SplitAxis::SideBySide => ProjectSplit::SideBySide,
            SplitAxis::Stacked => ProjectSplit::Stacked,
        };
        Project {
            document: self.doc.clone(),
            sources: self.signal_sources.clone(),
            tests: self
                .paths
                .cases
                .iter()
                .map(|case| case.test.clone())
                .collect(),
            layout: ProjectLayout {
                rear: self
                    .layout
                    .blocks
                    .iter()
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
                    .map(|(&id, block)| (id, [block.pos.x, block.pos.y]))
                    .collect(),
                face: match self.view {
                    View::Rear => ProjectFace::Rear,
                    View::Front => ProjectFace::Front,
                },
                split: self.split.map(split),
                last_split: split(self.last_split),
                split_ratio: self.split_ratio,
                rear_camera: Some(camera(self.camera)),
                front_camera: Some(camera(self.front_camera)),
                show_rear_links: self.show_rear_links,
                show_connector_icons: self.show_connector_icons,
            },
        }
    }

    pub(super) fn set_file_baseline(&mut self) {
        self.files.baseline = self.project().revision().ok();
    }

    fn project_changed(&self) -> bool {
        self.project()
            .revision()
            .map_or(true, |current| Some(current) != self.files.baseline)
    }

    pub(crate) fn from_project(width: i32, height: i32, path: PathBuf, project: Project) -> Self {
        let mut app = Self::with_document(width, height, project.document);
        let layout = project.layout;
        for (id, placement) in layout.rear {
            if app.layout.blocks[&id].horizontal != placement.horizontal {
                app.layout.rotate(&app.doc, id);
            }
            app.layout.blocks.get_mut(&id).unwrap().pos =
                p(placement.position[0], placement.position[1]);
            if let Some(color) = placement.color {
                app.module_colors.insert(id, color);
            }
        }
        for (id, [x, y]) in layout.front {
            app.front_layout.blocks.get_mut(&id).unwrap().pos = p(x, y);
        }
        app.view = match layout.face {
            ProjectFace::Rear => View::Rear,
            ProjectFace::Front => View::Front,
        };
        let split = |axis| match axis {
            ProjectSplit::SideBySide => SplitAxis::SideBySide,
            ProjectSplit::Stacked => SplitAxis::Stacked,
        };
        app.split = layout.split.map(split);
        app.last_split = app.split.unwrap_or_else(|| split(layout.last_split));
        app.split_ratio = layout.split_ratio;
        for (camera, saved) in [
            (&mut app.camera, layout.rear_camera),
            (&mut app.front_camera, layout.front_camera),
        ] {
            if let Some(saved) = saved {
                camera.origin = p(saved.origin[0], saved.origin[1]);
                camera.zoom = saved.zoom;
                camera.auto_fit = saved.auto_fit;
            }
        }
        app.update_viewports();
        app.show_rear_links = layout.show_rear_links;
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

    pub(super) fn open_file_dialog(&mut self) {
        self.start_file_dialog(Action::Open);
    }

    pub(super) fn save_file_as(&mut self) {
        self.start_file_dialog(Action::SaveAs);
    }

    pub(super) fn export_csv(&mut self) {
        self.start_export(Action::CableCsv, "cablage.csv");
    }

    pub(super) fn export_stikbay(&mut self, unit: crate::instance::UnitId) {
        self.start_export(
            Action::Stikbay(unit),
            &format!("{}.stikbay.json", self.doc.alias(unit)),
        );
    }

    fn start_export(&mut self, action: Action, filename: &str) {
        self.start_file_dialog(action);
        let dialog = self.files.dialog.as_mut().unwrap();
        dialog.input = Path::new(&dialog.input)
            .with_file_name(filename)
            .to_string_lossy()
            .into_owned();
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
        if action == Action::Open && self.files.path.is_none() {
            input.pop();
        }
        self.files.dialog = Some(FileDialog {
            action,
            input: input.to_string_lossy().into_owned(),
            replace_text: false,
            notice: String::new(),
            confirmation: None,
        });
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
        self.files.path = Some(path.to_path_buf());
        self.files.stamp = Stamp::read(path);
        self.files.baseline = Some(revision);
        self.files.dialog = None;
        self.status = format!("Installation enregistrée / {}", path.display());
        Ok(())
    }

    fn write_dialog_file(&mut self, path: &Path, replace: bool) -> Result<(), String> {
        let label = match self.files.dialog.as_ref().unwrap().action {
            Action::CableCsv => {
                self.doc
                    .save_cable_csv(path, replace)
                    .map_err(|error| error.to_string())?;
                "Câblage exporté"
            }
            Action::Stikbay(unit) => {
                self.doc.save_stikbay(
                    unit,
                    path,
                    replace,
                    |peer| Some(self.preferences.devices[self.module_color_index(peer)]),
                    |color| match color {
                        crate::document::PatchColor::Palette(n) => self
                            .preferences
                            .labels
                            .get(n as usize)
                            .copied()
                            .unwrap_or_else(|| color.rgb()),
                        _ => color.rgb(),
                    },
                )?;
                "Étiquettes Stikbay exportées"
            }
            _ => return self.write_file(path, replace),
        };
        self.files.dialog = None;
        self.status = format!("{label} / {}", path.display());
        Ok(())
    }

    pub(crate) fn request_quit(&mut self) {
        if self.files.quit {
            return;
        }
        if self.project_changed() {
            self.start_file_dialog(Action::Open);
            self.files.dialog.as_mut().unwrap().input.clear();
            self.confirm_file(
                Confirmation::Quit,
                "L’installation contient des modifications non enregistrées.",
            );
        } else {
            self.files.quit = true;
        }
    }

    fn file_error(&mut self, error: String) {
        if let Some(dialog) = &mut self.files.dialog {
            dialog.notice = error;
        }
    }

    fn confirm_file(&mut self, confirmation: Confirmation, message: &str) {
        let dialog = self.files.dialog.as_mut().unwrap();
        dialog.confirmation = Some(confirmation);
        dialog.notice = message.into();
    }

    fn open_project(&mut self, path: PathBuf, project: Project) {
        let mut next = Self::from_project(self.width, self.height, path, project);
        next.animate_signal = self.animate_signal;
        next.keymap = std::mem::take(&mut self.keymap);
        next.preferences = std::mem::take(&mut self.preferences);
        next.keymap_error = self.keymap_error.take();
        *self = next;
    }

    fn apply_file_dialog(&mut self) {
        let Some(dialog) = &mut self.files.dialog else {
            return;
        };
        if let Some(confirmation) = dialog.confirmation.take() {
            match confirmation {
                Confirmation::Open(path, project) => self.open_project(path, *project),
                Confirmation::Replace(path) => {
                    if let Err(error) = self.write_dialog_file(&path, true) {
                        self.file_error(error);
                    }
                }
                Confirmation::Quit => self.files.quit = true,
            }
            return;
        }
        let input = dialog.input.trim();
        if input.is_empty() {
            self.file_error("Indiquer un chemin de fichier".into());
            return;
        }
        let path = input
            .strip_prefix("~/")
            .and_then(|tail| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(tail)))
            .unwrap_or_else(|| PathBuf::from(input));
        if dialog.action == Action::Open {
            match Project::load(&path) {
                Ok(project) => {
                    let path = fs::canonicalize(&path).unwrap_or(path);
                    if self.project_changed() {
                        self.confirm_file(
                            Confirmation::Open(path, Box::new(project)),
                            "L’installation courante contient des modifications non enregistrées.",
                        );
                    } else {
                        self.open_project(path, project);
                    }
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
    }

    pub(super) fn file_key(&mut self, chord: Chord, sym: u32) {
        let Some(dialog) = &mut self.files.dialog else {
            return;
        };
        match chord.key() {
            ESC => self.close_file_dialog(),
            ENTER => self.apply_file_dialog(),
            _ if !dialog.captures_text() => (),
            0xff08 => {
                if std::mem::take(&mut dialog.replace_text) {
                    dialog.input.clear();
                } else {
                    dialog.input.pop();
                }
                dialog.notice.clear();
            }
            0x61 if chord.modifiers() == CTRL => dialog.replace_text = true,
            _ if chord.modifiers() & !SHIFT == 0 => {
                if let Some(ch) = character(sym) {
                    if std::mem::take(&mut dialog.replace_text) {
                        dialog.input.clear();
                    }
                    dialog.input.push(ch);
                    dialog.notice.clear();
                }
            }
            _ => (),
        }
    }

    pub(super) fn file_press(&mut self, button: u8, at: P) {
        if button != 1 {
            return;
        }
        let bounds = FileDialog::bounds(self.width, self.height);
        if FileDialog::button(bounds).contains(at) {
            self.apply_file_dialog();
        } else if FileDialog::close(bounds).contains(at) || !bounds.contains(at) {
            self.close_file_dialog();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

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
        app.write_file(&saved, false).unwrap();
        assert!(!app.project_changed());
        app.camera.origin.x += 8.;
        assert!(!app.project_changed());
        app.layout.blocks.get_mut(&bay).unwrap().pos.x += 16.;
        assert!(app.project_changed());
        app.open_file_dialog();
        app.files.dialog.as_mut().unwrap().input = corrupt.to_string_lossy().into();
        app.apply_file_dialog();
        assert!(!app.files.dialog.as_ref().unwrap().notice.is_empty());
        assert_eq!(app.layout.blocks[&bay].pos.x, 16.);
        app.files.dialog.as_mut().unwrap().input = saved.to_string_lossy().into();
        app.apply_file_dialog();
        assert!(matches!(
            app.files.dialog.as_ref().unwrap().confirmation,
            Some(Confirmation::Open(..))
        ));
        app.file_key(Chord::new(ESC, 0), ESC);
        assert_eq!(app.layout.blocks[&bay].pos.x, 16.);
        app.open_file_dialog();
        app.apply_file_dialog();
        app.apply_file_dialog();
        assert_eq!(app.layout.blocks[&bay].pos.x, 0.);
        assert_eq!(app.split, None);
        assert_eq!(app.last_split, SplitAxis::Stacked);
        assert!(app.files.dialog.is_none());
        assert!(!app.project_changed());
        fs::remove_dir_all(directory).unwrap();
    }
}
