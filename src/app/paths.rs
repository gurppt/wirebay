use crate::{
    app::{App, View},
    commands::{Chord, ENTER, ESC},
    document::{End, Role},
    layout::{p, Viewport, P},
    text_input::{TextField, TextInput},
};
use wirebay::simulation::{
    Contact, Interruption, PathOutcome, PathResult, PathTest, Simulation, Terminal,
};

pub struct PathCase {
    pub test: PathTest,
    pub result: PathResult,
}

#[derive(Default)]
pub struct PathDraft {
    source: Option<Terminal>,
    via: Vec<Terminal>,
}

#[derive(Default)]
pub struct Paths {
    pub cases: Vec<PathCase>,
    pub open: bool,
    pub selected: usize,
    pub offset: usize,
    pub(crate) rename: Option<TextInput>,
    pub draft: Option<PathDraft>,
    pub located: Option<usize>,
}

impl Paths {
    pub fn draft_contains(&self, end: &End) -> bool {
        self.draft.as_ref().is_some_and(|draft| {
            draft
                .source
                .iter()
                .chain(&draft.via)
                .any(|port| &port.end == end)
        })
    }

    pub fn refresh(&mut self, simulation: Option<&Simulation>) {
        for case in &mut self.cases {
            case.result =
                simulation.map_or_else(|| case.test.inactive(), |sim| sim.check_path(&case.test));
        }
    }
}

pub fn outcome_label(result: &PathResult) -> &'static str {
    match result.outcome {
        PathOutcome::Reached => "Trajet valide",
        PathOutcome::Inactive => "Source inactive",
        PathOutcome::Broken if result.interruption == Some(Interruption::Normalization) => {
            "Normal ouvert"
        }
        PathOutcome::Broken if result.interruption == Some(Interruption::Insert) => {
            "Retour d’insert interrompu"
        }
        PathOutcome::Broken => "Trajet interrompu",
        PathOutcome::Indeterminate => "Trajet indéterminé",
        PathOutcome::Conflict => "Conflit de signal",
        PathOutcome::MissingPort => "Prise manquante",
    }
}

pub struct PathPanel {
    pub bounds: Viewport,
    pub close: Viewport,
    pub list: Viewport,
    pub actions: [Viewport; 4],
}

impl PathPanel {
    pub const ROW: i32 = 21;

    pub fn new(width: i32, height: i32) -> Self {
        let w = (width - 24).clamp(1, 650);
        let h = (height - 24).clamp(1, 350);
        let bounds = Viewport {
            x: (width - w) / 2,
            y: (height - h) / 2,
            width: w,
            height: h,
        };
        let close = Viewport {
            x: bounds.right() - 69,
            y: bounds.y + 3,
            width: 65,
            height: 19,
        };
        let list = Viewport {
            x: bounds.x + 8,
            y: bounds.y + 46,
            width: w - 16,
            height: h - 112,
        };
        let step = list.width / 4;
        let actions = std::array::from_fn(|i| Viewport {
            x: list.x + step * i as i32,
            y: bounds.bottom() - 31,
            width: step - 3,
            height: 22,
        });
        Self {
            bounds,
            close,
            list,
            actions,
        }
    }

    pub fn rows(&self) -> usize {
        (self.list.height / Self::ROW).max(0) as usize
    }

    pub fn outcome_x(&self) -> i32 {
        self.list.x + self.list.width * 2 / 3
    }
}

impl App {
    pub(super) fn open_path_tests(&mut self) {
        self.paths.draft = None;
        self.paths.rename = None;
        self.paths.open = true;
    }

    fn select_path(&mut self, index: usize) {
        let rows = PathPanel::new(self.width, self.height).rows();
        self.paths.selected = index.min(self.paths.cases.len().saturating_sub(1));
        self.paths.offset = self.paths.offset.min(self.paths.selected);
        if self.paths.selected >= self.paths.offset + rows {
            self.paths.offset = self.paths.selected + 1 - rows;
        }
    }

    pub(super) fn cancel_path_draft(&mut self) -> bool {
        if self.paths.draft.take().is_none() {
            return false;
        }
        self.status = "Test de trajet annulé".into();
        true
    }

    fn new_path(&mut self) {
        self.reset_edit();
        self.paths.open = false;
        self.paths.rename = None;
        self.paths.located = None;
        self.paths.draft = Some(PathDraft::default());
        self.status = "Test de trajet / Cliquer une sortie / Échap ou fond : annuler".into();
    }

    pub(super) fn capture_path(&mut self, screen: P, via: bool) {
        let Ok(Some(end)) = self.pick_pin(screen, None) else {
            self.status = "Test de trajet / Viser une prise visible".into();
            return;
        };
        if self.paths.draft.as_ref().unwrap().source.is_none() {
            if let Some(source) = self.source_terminal(&end) {
                self.paths.draft.as_mut().unwrap().source = Some(source);
                self.status =
                    "Test de trajet / Maj+clic : passage / Clic : destination / Échap : annuler"
                        .into();
            } else {
                self.status = "Le test doit commencer sur une sortie ou un Send d’insert Y".into();
            }
            return;
        }
        let contact = if self
            .doc
            .socket(&end)
            .is_some_and(|socket| socket.role == Role::Insert)
        {
            Contact::Return
        } else {
            Contact::Jack
        };
        let port = Terminal { end, contact };
        if via {
            let draft = self.paths.draft.as_mut().unwrap();
            draft.via.push(port);
            self.status = format!(
                "{} passage(s) / Maj+clic : passage / Clic : destination",
                draft.via.len()
            );
            return;
        }
        let draft = self.paths.draft.take().unwrap();
        let number = (1..)
            .find(|n| {
                let name = format!("Trajet {n}");
                !self.paths.cases.iter().any(|case| case.test.name == name)
            })
            .unwrap();
        let test = PathTest {
            name: format!("Trajet {number}"),
            source: draft.source.unwrap(),
            via: draft.via,
            destination: port,
        };
        let result = self
            .signal
            .as_ref()
            .map_or_else(|| test.inactive(), |sim| sim.check_path(&test));
        self.paths.cases.push(PathCase { test, result });
        self.select_path(self.paths.cases.len() - 1);
        self.open_path_tests();
        self.rename_path();
    }

    fn rename_path(&mut self) {
        self.paths.rename = self
            .paths
            .cases
            .get(self.paths.selected)
            .map(|case| TextInput::new(case.test.name.clone(), 48, false));
    }

    pub(crate) fn focus_port(&mut self, location: &End) {
        let face = if location.is_front() {
            View::Front
        } else {
            View::Rear
        };
        if self.split.is_some() {
            self.activate(face);
        } else if face != self.view {
            self.show(face);
        }
        self.focus(location.unit);
        let anchor = self.active_layout().anchor(location);
        let camera = self.active_camera_mut();
        camera.origin = anchor
            - p(
                f64::from(camera.viewport.width) / (camera.zoom * 2.),
                f64::from(camera.viewport.height) / (camera.zoom * 2.),
            );
        self.port_context = Some(location.clone());
    }

    fn locate_path(&mut self) {
        if self.paths.rename.is_some() {
            return;
        }
        let Some(case) = self.paths.cases.get(self.paths.selected) else {
            return;
        };
        let location = case.result.location.clone();
        if self.doc.socket(&location).is_none() {
            return;
        }
        let message = format!("{} / {}", case.test.name, outcome_label(&case.result));
        self.focus_port(&location);
        self.paths.open = false;
        self.paths.located = Some(self.paths.selected);
        self.status = message;
    }

    fn run_path_action(&mut self, action: usize) {
        match action {
            0 => self.new_path(),
            1 => self.rename_path(),
            2 if self.paths.selected < self.paths.cases.len() && self.paths.rename.is_none() => {
                self.paths.cases.remove(self.paths.selected);
                self.paths.located = None;
                self.select_path(self.paths.selected);
            }
            3 => self.locate_path(),
            _ => (),
        }
    }

    pub(crate) fn path_name_area(&self) -> Viewport {
        let panel = PathPanel::new(self.width, self.height);
        Viewport {
            x: panel.list.x + 38,
            y: panel.bounds.bottom() - 51,
            width: panel.list.width - 43,
            height: 14,
        }
    }

    pub(super) fn path_press(&mut self, button: u8, at: P, extend: bool) {
        let panel = PathPanel::new(self.width, self.height);
        if panel.list.contains(at) && matches!(button, 4 | 5) {
            self.paths.offset = if button == 4 {
                self.paths.offset.saturating_sub(3)
            } else {
                (self.paths.offset + 3).min(self.paths.cases.len().saturating_sub(panel.rows()))
            };
        } else if button == 1 {
            if panel.close.contains(at) || !panel.bounds.contains(at) {
                self.paths.rename = None;
                self.paths.open = false;
            } else if self.paths.rename.is_some() && self.path_name_area().contains(at) {
                self.begin_text_selection(TextField::PathName, self.path_name_area(), at, extend);
            } else if self.paths.rename.is_none() {
                if let Some(action) = panel.actions.iter().position(|button| button.contains(at)) {
                    self.run_path_action(action);
                } else if panel.list.contains(at) {
                    let row = ((at.y as i32 - panel.list.y) / PathPanel::ROW) as usize;
                    let index = self.paths.offset + row;
                    if row < panel.rows() && index < self.paths.cases.len() {
                        self.select_path(index);
                        if at.x >= f64::from(panel.outcome_x()) {
                            self.locate_path();
                        }
                    }
                }
            }
        }
    }

    pub(super) fn path_key(&mut self, chord: Chord, sym: u32) {
        if let Some(name) = &mut self.paths.rename {
            match chord.key() {
                ESC => self.paths.rename = None,
                ENTER if !name.value.trim().is_empty() => {
                    self.paths.cases[self.paths.selected].test.name = name.value.trim().into();
                    self.paths.rename = None;
                }
                _ => {
                    name.key(chord, sym);
                }
            }
            return;
        }
        match chord.key() {
            ESC => self.paths.open = false,
            ENTER => self.locate_path(),
            0xff52 => self.select_path(self.paths.selected.saturating_sub(1)),
            0xff54 => self.select_path(self.paths.selected + 1),
            0xff63 => self.new_path(),
            0xffbf => self.rename_path(),
            0xffff => self.run_path_action(2),
            _ => (),
        }
    }
}
