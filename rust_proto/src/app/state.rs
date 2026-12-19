use super::*;
use std::collections::BTreeSet;
use wirebay::selection_mode::SelectionMode;

pub(super) type SelectionBox = ((i32, i32), (i32, i32), SelectionMode);

#[derive(Clone, Copy)]
pub(super) struct ModeChange {
    pub(super) unit: UnitId,
    pub(super) pair: usize,
    pub(super) before: Option<NormalMode>,
    pub(super) after: Option<NormalMode>,
}

pub(super) enum Edit {
    Sources(Vec<wirebay::simulation::Terminal>),
    Stock {
        spec: wirebay::document::inventory::CableSpec,
        before: u32,
        after: u32,
    },
    Definition {
        unit: UnitId,
        before: Box<wirebay::document::Definition>,
        after: Box<wirebay::document::Definition>,
    },
    Mode(ModeChange),
    Cords(history::CordEdit),
    Multipair {
        id: u32,
        before: Option<wirebay::document::multipair::Multipair>,
        after: Option<wirebay::document::multipair::Multipair>,
    },
    MoveRack {
        id: u32,
        before: [i32; 2],
        after: [i32; 2],
    },
    Arrange {
        positions: Vec<(UnitId, [f64; 2], [f64; 2])>,
        before: Vec<(u32, StudioFrame)>,
        after: Vec<(u32, StudioFrame)>,
    },
    Unfold {
        before: Vec<(UnitId, bool)>,
        after: bool,
    },
    Units {
        units: Vec<UnitId>,
        removed: Option<Box<wirebay::document::project::RemovedModules>>,
        added: bool,
    },
}

pub(super) struct State {
    pub(super) cam: Camera,
    pub(super) inactive_cam: Camera,
    pub(super) sidebar: i32,
    pub(super) bay: patchbay::Bay,
    pub(super) project: Option<Project>,
    pub(super) unit: Option<UnitId>,
    pub(super) selected: Option<(usize, &'static str)>,
    pub(super) selected_port: Option<End>,
    pub(super) status: String,
    pub(super) overview: bool,
    pub(super) history: EditHistory<Edit>,
    pub(super) saved_revision: Option<u64>,
    pub(super) files: files::Files,
    pub(super) cable_drag: Option<(End, (i32, i32))>,
    pub(super) selected_units: BTreeSet<UnitId>,
    pub(super) selection_box: Option<SelectionBox>,
    pub(super) preview: Option<placement::Preview>,
    pub(super) split: split::Split,
    pub(super) wiring: wiring::Wiring,
    pub(super) context: Option<context::ContextMenu>,
    pub(super) library: Option<library::Library>,
    pub(super) matrix: Option<matrix::Matrix>,
    pub(super) editor: Option<editor::Editor>,
    pub(super) signal: signal::SignalView,
    pub(super) inventory: Option<inventory::InventoryPanel>,
}

impl State {
    pub(super) fn new(
        width: i32,
        height: i32,
        project: Option<Project>,
        save_as: Option<PathBuf>,
    ) -> Result<Self, Box<dyn Error>> {
        if project.is_none() && save_as.is_some() {
            return Err("--save-as requires --open".into());
        }
        let saved_revision = project.as_ref().map(Project::revision).transpose()?;
        let unit = project
            .as_ref()
            .and_then(|p| p.document.units().find(|&id| p.document.is_bay(id)));
        let side = project
            .as_ref()
            .map_or(patchbay::Side::Rear, split::initial_side);
        let mut bay = if let (Some(p), Some(id)) = (&project, unit) {
            patchbay::Bay::from_project(p, id, side).ok_or("missing patchbay")?
        } else if project.is_some() {
            patchbay::Bay::empty()
        } else {
            patchbay::Bay::reference()
        };
        bay.side = side;
        let view = scene::viewport(width, height, scene::DEFAULT_SIDEBAR);
        let overview = project.is_some();
        let cam = project.as_ref().map_or_else(
            || scene::initial_camera(view),
            |project| studio::initial_camera(project, view),
        );
        let split = split::Split::new(project.as_ref(), cam);
        let mut state = Self {
            cam,
            inactive_cam: scene::initial_camera(view),
            sidebar: scene::DEFAULT_SIDEBAR,
            bay,
            project,
            unit,
            selected: None,
            selected_port: None,
            status: if overview {
                "STUDIO / REAR | CLICK RACK | DRAG PORTS TO PATCH/REPATCH".into()
            } else {
                "REFERENCE | 24 PAIRS / 12 DOCUMENTED | DRAG TO PAN | R RELOAD GFX".into()
            },
            overview,
            history: EditHistory::default(),
            saved_revision,
            files: files::Files::new(save_as),
            cable_drag: None,
            selected_units: BTreeSet::new(),
            selection_box: None,
            preview: None,
            split,
            wiring: wiring::Wiring::default(),
            context: None,
            library: None,
            matrix: None,
            editor: None,
            signal: signal::SignalView::default(),
            inventory: None,
        };
        state.viewport(width, height);
        state.load_cameras();
        Ok(state)
    }

    pub(super) fn select_unit(&mut self, unit: UnitId, mode: SelectionMode) {
        self.wiring.clear();
        self.selected_units = mode.combine(
            std::mem::take(&mut self.selected_units),
            BTreeSet::from([unit]),
        );
        self.selected_port = None;
        if self
            .project
            .as_ref()
            .is_some_and(|p| p.document.is_bay(unit))
        {
            self.unit = Some(unit);
            self.refresh_bay();
        }
        self.status = format!(
            "{} MODULE(S) SELECTED | DEL REMOVE",
            self.selected_units.len()
        );
    }

    pub(super) fn select_box(&mut self, start: (i32, i32), end: (i32, i32), mode: SelectionMode) {
        self.wiring.clear();
        if let Some(project) = &self.project {
            self.selected_units =
                studio::select_units(project, self.cam, start, end, &self.selected_units, mode);
            self.selected_port = None;
            self.status = format!(
                "{} MODULE(S) SELECTED | DEL REMOVE",
                self.selected_units.len()
            );
        }
    }

    pub(super) fn viewport(&mut self, w: i32, h: i32) {
        self.resize_views(scene::viewport(w, h, self.sidebar));
    }

    pub(super) fn click(&mut self, point: (i32, i32), w: i32, h: i32) -> bool {
        let (x, y) = point;
        if (24..50).contains(&y) {
            if x < 23 {
                self.sidebar = if self.sidebar == scene::COLLAPSED {
                    scene::DEFAULT_SIDEBAR
                } else {
                    scene::COLLAPSED
                };
                self.viewport(w, h);
                return true;
            }
            let start = self.sidebar + 3;
            if self.project.is_some() && (start + 298..start + 369).contains(&x) {
                self.toggle_matrix((w, h));
                return true;
            }
            if self.overview && (start + 104..start + 156).contains(&x) {
                self.toggle_split();
                return true;
            }
            if self.split_visible() && (start + 158..start + 216).contains(&x) {
                self.rotate_split();
                return true;
            }
            if self.project.is_some()
                && self.unit.is_some()
                && (start + 218..start + 294).contains(&x)
            {
                self.toggle_overview(w, h);
                return true;
            }
            if x >= start && x < start + 48 {
                self.set_side(patchbay::Side::Rear);
                return true;
            }
            if !self.bay.reference && x >= start + 50 && x < start + 102 {
                self.set_side(patchbay::Side::Front);
                return true;
            }
            return false;
        }
        if x < self.sidebar && y >= scene::HEADER && y < h - scene::STATUS {
            if y >= 72 {
                let index = (y - 72) / 21;
                if self.overview {
                    if let Some(camera) = self
                        .project
                        .as_ref()
                        .and_then(|p| studio::focus(p, self.cam.viewport, index as usize))
                    {
                        self.cam = camera;
                        self.status = "RACK / REAR | DRAG PORTS TO PATCH/REPATCH".into();
                        return true;
                    }
                    return false;
                }
                let next = self.project.as_ref().and_then(|p| {
                    p.document
                        .units()
                        .filter(|&id| p.document.is_bay(id))
                        .nth(index as usize)
                });
                if let (Some(p), Some(id)) = (self.project.as_ref(), next) {
                    if let Some(bay) = patchbay::Bay::from_project(p, id, self.bay.side) {
                        self.bay = bay;
                        self.unit = Some(id);
                        self.selected = None;
                        self.selected_port = None;
                        self.overview = false;
                        self.cam = scene::initial_camera(self.cam.viewport);
                        self.status =
                            format!("{} / MODE CLICK / PORTS READ ONLY", p.document.name(id));
                        return true;
                    }
                }
            }
            return false;
        }
        if self.overview {
            if let Some(p) = self.project.as_ref() {
                if let Some(end) = studio::port_hit(p, self.cam, point, self.bay.side) {
                    let doc = &p.document;
                    let socket = doc.socket(&end).expect("visible port belongs to document");
                    self.status = if let Some(cable_id) = doc.attached(&end) {
                        format!(
                            "{} / {} / CABLE #{cable_id} | DRAG TO REPATCH",
                            doc.alias(end.unit),
                            socket.label
                        )
                    } else {
                        format!(
                            "{} / {} / FREE | DRAG TO PATCH",
                            doc.alias(end.unit),
                            socket.label
                        )
                    };
                    self.selected_port = Some(end);
                    self.selected_units.clear();
                    return true;
                }
                if let Some((id, pair, "MODE")) = studio::bay_hit(p, self.cam, point, self.bay.side)
                {
                    self.unit = Some(id);
                    self.edit_mode(pair);
                    return true;
                }
                if let Some(id) = studio::hit(p, self.cam, point) {
                    self.selected_port = None;
                    self.selected_units.clear();
                    let name = p.document.name(id).to_owned();
                    if p.document.is_bay(id) {
                        if let Some(bay) = patchbay::Bay::from_project(p, id, self.bay.side) {
                            self.bay = bay;
                            self.unit = Some(id);
                            self.switch_view();
                            self.selected = None;
                        }
                    }
                    self.status = format!(
                        "{} / {}",
                        name,
                        if self.overview {
                            "RACK / READ ONLY"
                        } else {
                            "PATCHBAY / MODE CLICK / PORTS READ ONLY"
                        }
                    );
                    return true;
                }
            }
            return false;
        }
        if let Some((number, row)) = self.bay.hit(self.cam, point) {
            self.selected = Some((number, row));
            if row == "MODE" && self.project.is_some() {
                self.edit_mode(number);
            } else {
                self.status = format!("{} {} | {} | READ ONLY", row, number, self.bay.title);
            }
            return true;
        }
        false
    }

    pub(super) fn toggle_overview(&mut self, w: i32, h: i32) {
        if self.project.is_none() || self.unit.is_none() {
            return;
        }
        self.viewport(w, h);
        self.switch_view();
    }

    fn switch_view(&mut self) {
        self.matrix = None;
        self.wiring.clear();
        std::mem::swap(&mut self.cam, &mut self.inactive_cam);
        self.overview = !self.overview;
        self.selected = None;
        self.selected_port = None;
        self.selected_units.clear();
        self.status = if self.overview {
            "STUDIO / REAR | CLICK RACK | DRAG PORTS TO PATCH/REPATCH".into()
        } else {
            "PATCHBAY / MODE CLICK / PORTS READ ONLY".into()
        };
    }

    pub(super) fn set_side(&mut self, side: patchbay::Side) {
        self.matrix = None;
        if self.bay.side == side || self.bay.reference {
            return;
        }
        self.bay.side = side;
        self.refresh_bay();
        self.selected = None;
        self.selected_port = None;
        self.status = format!("{} / MODE CLICK / DRAG PORTS", split::face_name(side));
    }

    pub(super) fn refresh_bay(&mut self) {
        if let Some(project) = &self.project {
            self.unit = self
                .unit
                .filter(|&id| project.document.is_bay(id))
                .or_else(|| {
                    project
                        .document
                        .units()
                        .find(|&id| project.document.is_bay(id))
                });
            let side = self.bay.side;
            self.bay = self
                .unit
                .and_then(|id| patchbay::Bay::from_project(project, id, side))
                .unwrap_or_else(patchbay::Bay::empty);
            self.bay.side = side;
        }
    }

    pub(super) fn modified(&self) -> bool {
        match (&self.project, self.saved_revision) {
            (Some(p), Some(saved)) => p.revision().map_or(true, |revision| revision != saved),
            (Some(_), None) => true,
            (None, _) => false,
        }
    }
}
