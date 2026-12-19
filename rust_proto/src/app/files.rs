use super::*;
use std::path::Path;
use wirebay::file_browser::Stamp;

mod dialog;
use dialog::{Dialog, Intent};

struct CheckedPath {
    path: PathBuf,
    stamp: Option<Stamp>,
}

impl CheckedPath {
    fn existing(path: &Path) -> Result<Self, String> {
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        let stamp = Some(Stamp::read(&path).ok_or("Cannot read file metadata")?);
        Ok(Self { path, stamp })
    }

    fn load(path: &Path) -> Result<(Self, Project), String> {
        let file = Self::existing(path)?;
        let project = Project::load(&file.path)?;
        file.check()?;
        Ok((file, project))
    }

    fn check(&self) -> Result<(), String> {
        if self.stamp == Stamp::read(&self.path) {
            Ok(())
        } else {
            Err("File changed outside Wirebay".into())
        }
    }

    fn write(&mut self, project: &Project) -> Result<(), String> {
        self.check()?;
        project.save(&self.path, self.stamp.is_some())?;
        self.stamp = Some(Stamp::read(&self.path).ok_or("Saved, but cannot read file metadata")?);
        Ok(())
    }
}

enum Transition {
    New,
    Open(CheckedPath, Box<Project>),
    Quit,
}

#[derive(Default)]
pub(super) struct Files {
    dialog: Option<Dialog>,
    active: Option<CheckedPath>,
    copy: Option<CheckedPath>,
    pending: Option<Transition>,
    pub quit: bool,
}

impl Files {
    pub fn new(copy: Option<PathBuf>) -> Self {
        Self {
            copy: copy.map(|path| CheckedPath { path, stamp: None }),
            ..Self::default()
        }
    }

    pub fn is_modal(&self) -> bool {
        self.dialog.is_some()
    }
}

impl State {
    pub(super) fn open_at_start(
        &mut self,
        path: &Path,
        size: (i32, i32),
        copy: Option<PathBuf>,
    ) -> Result<(), String> {
        let (file, project) = CheckedPath::load(path)?;
        self.replace_document(project, Some(file), size)?;
        self.files.copy = Files::new(copy).copy;
        Ok(())
    }

    pub(super) fn file_dialog(&mut self, save: bool) {
        let path = self.files.copy.as_ref().or(self.files.active.as_ref());
        match Dialog::browser(save, path.map(|file| file.path.as_path())) {
            Ok(dialog) => self.files.dialog = Some(dialog),
            Err(error) => self.status = error,
        }
    }

    pub(super) fn new_document(&mut self, size: (i32, i32)) {
        self.request_transition(Transition::New, size);
    }

    pub(super) fn quit_document(&mut self, size: (i32, i32)) {
        self.request_transition(Transition::Quit, size);
    }

    fn request_transition(&mut self, transition: Transition, size: (i32, i32)) {
        self.library = None;
        self.context = None;
        if self.modified() {
            self.files.pending = Some(transition);
            self.files.dialog = Some(Dialog::Leave);
        } else {
            self.transition(transition, size);
        }
    }

    fn transition(&mut self, transition: Transition, size: (i32, i32)) {
        self.files.dialog = None;
        let result = match transition {
            Transition::Quit => {
                self.files.quit = true;
                return;
            }
            Transition::New => self.replace_document(
                Project {
                    document: wirebay::document::Document::empty(),
                    layout: Default::default(),
                    sources: Vec::new(),
                    tests: Vec::new(),
                },
                None,
                size,
            ),
            Transition::Open(file, project) => file
                .check()
                .and_then(|_| self.replace_document(*project, Some(file), size)),
        };
        if let Err(error) = result {
            self.status = error;
        }
    }

    fn replace_document(
        &mut self,
        project: Project,
        path: Option<CheckedPath>,
        size: (i32, i32),
    ) -> Result<(), String> {
        let mut next =
            Self::new(size.0, size.1, Some(project), None).map_err(|error| error.to_string())?;
        next.sidebar = self.sidebar;
        next.viewport(size.0, size.1);
        next.load_cameras();
        next.files.active = path;
        next.status = next.files.active.as_ref().map_or_else(
            || "NEW STUDIO / CTRL+SHIFT+S SAVE AS".into(),
            |file| format!("OPENED {}", file.path.display()),
        );
        *self = next;
        Ok(())
    }

    pub(super) fn save_document(&mut self, size: (i32, i32)) {
        let Some(project) = &self.project else { return };
        let target = self.files.copy.as_mut().or(self.files.active.as_mut());
        let Some(target) = target else {
            self.file_dialog(true);
            return;
        };
        let path = target.path.clone();
        match target.write(project) {
            Ok(()) => self.saved(path, size),
            Err(error) => {
                self.status = format!("SAVE REFUSED: {error}");
                if self.files.pending.is_some() {
                    // A change on disk may require a new path; Cancel keeps this studio.
                    self.file_dialog(true);
                }
            }
        }
    }

    fn saved(&mut self, path: PathBuf, size: (i32, i32)) {
        self.saved_revision = self
            .project
            .as_ref()
            .and_then(|project| project.revision().ok());
        self.status = format!("SAVED {}", path.display());
        self.files.dialog = None;
        if let Some(transition) = self.files.pending.take() {
            // If Open targets the file we just saved, use the new on-disk revision.
            if let Transition::Open(file, _) = &transition {
                if file.path == path {
                    match CheckedPath::load(&path) {
                        Ok((file, project)) => {
                            self.transition(Transition::Open(file, Box::new(project)), size)
                        }
                        Err(error) => self.status = error,
                    }
                    return;
                }
            }
            self.transition(transition, size);
        }
    }

    fn save_as_path(&mut self, mut file: CheckedPath, size: (i32, i32)) {
        let Some(project) = &self.project else { return };
        match file.write(project) {
            Ok(()) => {
                let path = file.path.clone();
                self.files.active = Some(file);
                self.files.copy = None;
                self.saved(path, size);
            }
            Err(error) => {
                self.status = format!("SAVE REFUSED: {error}");
                self.file_dialog(true);
            }
        }
    }

    fn handle_file_intent(&mut self, intent: Intent, size: (i32, i32)) {
        match intent {
            Intent::Stay => {}
            Intent::Cancel => {
                self.files.pending = None;
                self.files.dialog = None;
            }
            Intent::Save => self.save_document(size),
            Intent::Discard => {
                if let Some(transition) = self.files.pending.take() {
                    self.transition(transition, size);
                }
            }
            Intent::Open(path) => match CheckedPath::load(&path) {
                Ok((file, project)) => {
                    self.request_transition(Transition::Open(file, Box::new(project)), size)
                }
                Err(error) => self.status = format!("OPEN FAILED: {error}"),
            },
            Intent::SaveAs(path) => {
                if path.exists() {
                    match CheckedPath::existing(&path) {
                        Ok(file) => self.files.dialog = Some(Dialog::Replace(file)),
                        Err(error) => self.status = error,
                    }
                } else {
                    self.save_as_path(CheckedPath { path, stamp: None }, size);
                }
            }
            Intent::Replace => {
                if let Some(Dialog::Replace(file)) = self.files.dialog.take() {
                    self.save_as_path(file, size);
                }
            }
        }
    }

    pub(super) fn file_key(&mut self, sym: u32, ctrl: bool, size: (i32, i32)) -> bool {
        let Some(dialog) = &mut self.files.dialog else {
            return false;
        };
        let intent = dialog.key(sym, ctrl);
        self.handle_file_intent(intent, size);
        true
    }

    pub(super) fn file_press(&mut self, point: (i32, i32), button: u8, size: (i32, i32)) -> bool {
        let Some(dialog) = &mut self.files.dialog else {
            return false;
        };
        let intent = dialog.press(point, button, size);
        self.handle_file_intent(intent, size);
        true
    }

    pub(super) fn draw_file_dialog(&self, frame: &mut Frame, pal: &scene::Palette) {
        if let Some(dialog) = &self.files.dialog {
            dialog.draw(frame, pal);
        }
    }
}
