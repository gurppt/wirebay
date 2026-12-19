use super::*;
use paint::{Face, Rect};
use wirebay::selection_mode::SelectionMode;
use wirebay::simulation::Terminal;

const WIDTH: i32 = 190;
const ROW: i32 = 22;

enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Port(End),
    Signal(Vec<Terminal>, bool, bool),
    Disconnect(End),
    PreviewRange(End),
    CommitRange,
    ReleaseMultipair(End),
    Edit(UnitId),
    Stikbay(UnitId),
    Relations(UnitId),
    Remove(UnitId),
    Fit,
}

impl Action {
    fn label(&self) -> &'static str {
        match self {
            Self::New => "New / Ctrl+N",
            Self::Open => "Open / Ctrl+O",
            Self::Save => "Save / Ctrl+S",
            Self::SaveAs => "Save As / Ctrl+Shift+S",
            Self::Port(_) => "Toggle port selection",
            Self::Signal(_, false, false) => "Test source: ON",
            Self::Signal(_, true, false) => "Test source: OFF",
            Self::Signal(_, false, true) => "Stereo sources: ON",
            Self::Signal(_, true, true) => "Stereo sources: OFF",
            Self::Disconnect(_) => "Disconnect cable",
            Self::PreviewRange(_) => "Preview patch range",
            Self::CommitRange => "Connect previewed range",
            Self::ReleaseMultipair(_) => "Dissolve multipair",
            Self::Edit(_) => "Edit module",
            Self::Stikbay(_) => "Export Stikbay labels",
            Self::Relations(_) => "Fold / unfold relations",
            Self::Remove(_) => "Remove module selection",
            Self::Fit => "Fit studio",
        }
    }

    fn run(self, state: &mut State, size: (i32, i32)) {
        match self {
            Self::New => state.new_document(size),
            Self::Open => state.file_dialog(false),
            Self::Save => state.save_document(size),
            Self::SaveAs => state.file_dialog(true),
            Self::Port(end) => state.toggle_wiring_port(end),
            Self::Signal(sources, _, _) => state.toggle_sources(sources),
            Self::Disconnect(end) => {
                state.wiring.clear();
                state.disconnect(end);
            }
            Self::PreviewRange(end) => state.preview_range(end),
            Self::CommitRange => state.commit_range(),
            Self::ReleaseMultipair(end) => {
                state.wiring.clear();
                state.selected_port = Some(end);
                state.edit_assembly(true);
            }
            Self::Edit(unit) => state.open_editor(unit),
            Self::Stikbay(unit) => state.export_dialog(files::Export::Stikbay(unit)),
            Self::Relations(id) | Self::Remove(id) => {
                let remove = matches!(self, Self::Remove(_));
                if !state.selected_units.contains(&id) {
                    state.select_unit(id, SelectionMode::Replace);
                }
                if remove {
                    state.delete_modules();
                } else {
                    state.toggle_fold();
                }
            }
            Self::Fit => {
                if let Some(project) = &state.project {
                    state.cam = studio::fit(project, state.cam.viewport);
                }
            }
        }
    }
}

pub(super) struct ContextMenu {
    actions: Vec<Action>,
    rect: Rect,
    hover: Option<usize>,
}

impl ContextMenu {
    pub fn files(state: &State, frame: &Frame) -> Self {
        let mut actions = vec![Action::New, Action::Open];
        if state.project.is_some() {
            actions.extend([Action::Save, Action::SaveAs]);
        }
        Self::new(
            actions,
            (scene::FILE_TAB.x, scene::FILE_TAB.y + scene::FILE_TAB.h),
            frame,
        )
    }

    pub fn at(state: &State, point: (i32, i32), frame: &Frame) -> Option<Self> {
        let project = state.project.as_ref()?;
        if !state.overview || !state.cam.viewport.contains(point) {
            return None;
        }
        let mut actions = Vec::new();
        if let Some(end) = studio::port_hit(project, state.cam, point, state.bay.side) {
            actions.push(Action::Port(end.clone()));
            let doc = &project.document;
            if let Some(source) = Terminal::source_for(doc, &end) {
                let active = project.sources.contains(&source);
                actions.push(Action::Signal(vec![source], active, false));
                if doc
                    .instrument(end.unit)
                    .is_some_and(|instrument| instrument.channels() == 2)
                {
                    let group: Vec<_> = doc
                        .device(end.unit)
                        .into_iter()
                        .flat_map(|d| &d.sockets)
                        .filter_map(|socket| {
                            Terminal::source_for(doc, &End::new(end.unit, &socket.id))
                        })
                        .collect();
                    if group.len() == 2 {
                        let active = group.iter().all(|source| project.sources.contains(source));
                        actions.push(Action::Signal(group, active, true));
                    }
                }
            }
            if !state.wiring.sources.is_empty()
                && !end.is_front()
                && project.document.is_bay(end.unit)
            {
                actions.push(Action::PreviewRange(end.clone()));
            }
            if let Some(id) = project.document.attached(&end) {
                actions.push(Action::Disconnect(end.clone()));
                if project.document.multipair_for(id).is_some() {
                    actions.push(Action::ReleaseMultipair(end));
                }
            }
        } else if let Some(unit) = studio::hit(project, state.cam, point) {
            if project.document.patch_pairs(unit) > 0 {
                actions.push(Action::Stikbay(unit));
            } else if project.document.instrument(unit).is_none() {
                actions.push(Action::Edit(unit));
            }
            actions.push(Action::Relations(unit));
            actions.push(Action::Remove(unit));
        } else {
            actions.push(Action::Fit);
        }
        if !state.wiring.targets.is_empty() {
            actions.push(Action::CommitRange);
        }
        Some(Self::new(actions, point, frame))
    }

    fn new(actions: Vec<Action>, point: (i32, i32), frame: &Frame) -> Self {
        let height = ROW * actions.len() as i32;
        Self {
            actions,
            rect: Rect {
                x: point.0.clamp(0, (frame.width - WIDTH).max(0)),
                y: point
                    .1
                    .clamp(0, (frame.height - scene::STATUS - height).max(0)),
                w: WIDTH,
                h: height,
            },
            hover: None,
        }
    }

    fn item_at(&self, point: (i32, i32)) -> Option<usize> {
        self.rect
            .contains(point)
            .then_some(((point.1 - self.rect.y) / ROW) as usize)
    }

    pub fn motion(&mut self, point: (i32, i32)) -> bool {
        let item = self.item_at(point);
        std::mem::replace(&mut self.hover, item) != item
    }

    pub fn choose(mut self, state: &mut State, point: (i32, i32), size: (i32, i32)) {
        if let Some(index) = self.item_at(point) {
            self.actions.remove(index).run(state, size);
        }
    }

    pub fn draw(&self, frame: &mut Frame, pal: &scene::Palette) {
        frame.clip(Rect {
            x: 0,
            y: 0,
            w: frame.width,
            h: frame.height,
        });
        for (i, action) in self.actions.iter().enumerate() {
            let rect = Rect {
                y: self.rect.y + i as i32 * ROW,
                h: ROW,
                ..self.rect
            };
            let focused = self.hover == Some(i);
            frame.frame(
                rect,
                if focused { pal.accent } else { pal.chrome },
                pal.border,
                pal.panel,
            );
            paint::screen_text(
                frame,
                rect.x + 7,
                rect.y + 4,
                action.label(),
                Face::Body,
                rect.w - 14,
                if focused { pal.canvas } else { pal.text },
            );
        }
    }
}
