use super::*;
use paint::{Face, Rect};
use wirebay::selection_mode::SelectionMode;

const WIDTH: i32 = 190;
const ROW: i32 = 22;

enum Action {
    Port(End),
    Disconnect(End),
    PreviewRange(End),
    CommitRange,
    ReleaseMultipair(End),
    Relations(UnitId),
    Remove(UnitId),
    Fit,
}

impl Action {
    fn label(&self) -> &'static str {
        match self {
            Self::Port(_) => "Toggle port selection",
            Self::Disconnect(_) => "Disconnect cable",
            Self::PreviewRange(_) => "Preview patch range",
            Self::CommitRange => "Connect previewed range",
            Self::ReleaseMultipair(_) => "Dissolve multipair",
            Self::Relations(_) => "Fold / unfold relations",
            Self::Remove(_) => "Remove module selection",
            Self::Fit => "Fit studio",
        }
    }

    fn run(self, state: &mut State) {
        match self {
            Self::Port(end) => state.toggle_wiring_port(end),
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
    pub fn at(state: &State, point: (i32, i32), frame: &Frame) -> Option<Self> {
        let project = state.project.as_ref()?;
        if !state.overview || !state.cam.viewport.contains(point) {
            return None;
        }
        let mut actions = Vec::new();
        if let Some(end) = studio::port_hit(project, state.cam, point, state.bay.side) {
            actions.push(Action::Port(end.clone()));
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
            actions.push(Action::Relations(unit));
            actions.push(Action::Remove(unit));
        } else {
            actions.push(Action::Fit);
        }
        if !state.wiring.targets.is_empty() {
            actions.push(Action::CommitRange);
        }
        let height = ROW * actions.len() as i32;
        Some(Self {
            actions,
            rect: Rect {
                x: point.0.clamp(0, (frame.width - WIDTH).max(0)),
                y: point.1.clamp(
                    scene::HEADER,
                    (frame.height - scene::STATUS - height).max(scene::HEADER),
                ),
                w: WIDTH,
                h: height,
            },
            hover: None,
        })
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

    pub fn choose(mut self, state: &mut State, point: (i32, i32)) {
        if let Some(index) = self.item_at(point) {
            self.actions.remove(index).run(state);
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
