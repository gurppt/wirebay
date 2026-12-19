use super::{placement::Moving, *};
use std::collections::BTreeSet;
use wirebay::selection_mode::SelectionMode;

type Point = (i32, i32);

enum Drag {
    Pan(Point, u8, Camera),
    Sidebar(i32),
    Divider(f64),
    Cable {
        start: Point,
        from: End,
        previous_port: Option<End>,
        previous_units: BTreeSet<UnitId>,
    },
    Placement(Moving, Point),
    Box(Point, SelectionMode),
}

#[derive(Default)]
pub(super) struct Pointer {
    drag: Option<Drag>,
    pending_move: Option<Point>,
}

impl Pointer {
    pub(super) fn active(&self) -> bool {
        self.drag.is_some()
    }

    pub(super) fn press(&mut self, state: &mut State, e: ButtonPressEvent, frame: &Frame) -> bool {
        if self.active() {
            return false;
        }
        let point = (e.event_x.into(), e.event_y.into());
        if let Some(context) = state.context.take() {
            if e.detail == 1 {
                context.choose(state, point, (frame.width, frame.height));
            }
            return true;
        }
        if e.detail == 1 && scene::FILE_TAB.contains(point) {
            state.context = Some(context::ContextMenu::files(state, frame));
            return true;
        }
        if e.detail == 1 && scene::DEVICE_TAB.contains(point) {
            state.open_library();
            return true;
        }
        if e.detail == 3 {
            let activated = state.activate_at(point);
            state.context = context::ContextMenu::at(state, point, frame);
            return activated || state.context.is_some();
        }
        if e.detail == 1
            && state.divider().is_some_and(|bar| {
                (bar.x..bar.x + bar.w).contains(&point.0)
                    && (bar.y..bar.y + bar.h).contains(&point.1)
            })
        {
            self.drag = Some(Drag::Divider(state.split.ratio));
            return false;
        }
        if e.detail == 1
            && state.sidebar != scene::COLLAPSED
            && (state.sidebar - 3..=state.sidebar + 2).contains(&point.0)
            && (scene::HEADER..frame.height - scene::STATUS).contains(&point.1)
        {
            self.drag = Some(Drag::Sidebar(state.sidebar));
            return false;
        }
        let activated = matches!(e.detail, 1 | 2 | 4 | 5) && state.activate_at(point);
        let canvas = studio::in_view(state.cam, point);
        match e.detail {
            1 if canvas && state.overview => {
                let mode = if e.state.contains(KeyButMask::CONTROL) {
                    SelectionMode::Toggle
                } else if e.state.contains(KeyButMask::SHIFT) {
                    SelectionMode::Extend
                } else {
                    SelectionMode::Replace
                };
                self.studio_press(state, point, mode, frame)
            }
            1 => {
                if state.click(point, frame.width, frame.height) {
                    return true;
                }
                if canvas {
                    self.drag = Some(Drag::Pan(point, 1, state.cam));
                }
                activated
            }
            2 if canvas => {
                self.drag = Some(Drag::Pan(point, 2, state.cam));
                activated
            }
            4 | 5 if canvas => {
                state
                    .cam
                    .anchor_zoom(point, if e.detail == 4 { 1.25 } else { 0.8 });
                true
            }
            _ => false,
        }
    }

    fn studio_press(
        &mut self,
        state: &mut State,
        point: Point,
        mode: SelectionMode,
        frame: &Frame,
    ) -> bool {
        let project = state.project.as_ref().expect("studio has document");
        if let Some(end) = studio::port_hit(project, state.cam, point, state.bay.side) {
            if mode != SelectionMode::Replace {
                state.toggle_wiring_port(end);
                return true;
            }
            if !state.wiring.sources.is_empty() {
                state.preview_range(end);
                return true;
            }
            let previous_port = state.selected_port.clone();
            let previous_units = std::mem::take(&mut state.selected_units);
            state.click(point, frame.width, frame.height);
            self.drag = Some(Drag::Cable {
                start: point,
                from: end,
                previous_port,
                previous_units,
            });
        } else if studio::bay_hit(project, state.cam, point, state.bay.side)
            .is_some_and(|(_, _, row)| row == "MODE")
        {
            return state.click(point, frame.width, frame.height);
        } else if let Some(id) = studio::rack_header(project, state.cam, point) {
            self.begin_placement(state, Moving::Rack(id), point);
        } else if let Some(id) = studio::hit(project, state.cam, point) {
            if mode == SelectionMode::Replace {
                self.begin_placement(state, Moving::Module(id), point);
            } else {
                state.select_unit(id, mode);
            }
        } else {
            self.drag = Some(Drag::Box(point, mode));
            state.selection_box = Some((point, point, mode));
        }
        true
    }

    fn begin_placement(&mut self, state: &mut State, target: Moving, point: Point) {
        state.begin_preview(target, point);
        self.drag = Some(Drag::Placement(target, point));
        state.status = "DRAG TO PLACE / ESC CANCEL".into();
    }

    pub(super) fn release(&mut self, state: &mut State, e: ButtonReleaseEvent) -> bool {
        let button = match self.drag {
            Some(Drag::Pan(_, button, _)) => button,
            Some(_) => 1,
            None => return false,
        };
        if e.detail != button {
            return false;
        }
        let point = (e.event_x.into(), e.event_y.into());
        match self.drag.take().unwrap() {
            Drag::Cable { start, from, .. } => {
                if moved(start, point) {
                    let project = state.project.as_ref().expect("studio has document");
                    match state.projection_at(point) {
                        Some(pane)
                            if from.is_front() == (pane.side == patchbay::Side::Front)
                                && studio::empty_canvas(project, pane.camera, point) =>
                        {
                            state.disconnect(from)
                        }
                        Some(pane) => {
                            if let Some(to) =
                                studio::port_hit(project, pane.camera, point, pane.side)
                            {
                                state.patch_ports(from, to);
                            } else {
                                state.status = "PATCH CANCELLED / OUTSIDE PORT".into();
                            }
                        }
                        None => state.status = "PATCH CANCELLED / OUTSIDE CANVAS".into(),
                    }
                }
            }
            Drag::Box(start, mode) => state.select_box(start, point, mode),
            Drag::Placement(_, start) if moved(start, point) => state.finish_preview(point),
            Drag::Placement(Moving::Module(unit), _) => {
                state.select_unit(unit, SelectionMode::Replace)
            }
            Drag::Placement(Moving::Rack(_), _) => state.status = "RACK / DRAG TO MOVE".into(),
            Drag::Sidebar(_) | Drag::Divider(_) | Drag::Pan(..) => return false,
        }
        self.clear_preview(state);
        true
    }

    pub(super) fn motion(
        &mut self,
        state: &mut State,
        e: MotionNotifyEvent,
        frame: &Frame,
    ) -> bool {
        let point = (e.event_x.into(), e.event_y.into());
        if let Some(menu) = &mut state.context {
            return menu.motion(point);
        }
        match &mut self.drag {
            Some(Drag::Pan(last, _, _)) => {
                state.cam.x -= f64::from(point.0 - last.0) / state.cam.zoom;
                state.cam.y -= f64::from(point.1 - last.1) / state.cam.zoom;
                *last = point;
            }
            Some(Drag::Sidebar(_)) => {
                state.sidebar = point.0.clamp(110, (frame.width - 320).max(110));
                state.viewport(frame.width, frame.height);
            }
            Some(Drag::Divider(_)) => state.resize_split(point),
            Some(Drag::Cable { start, from, .. }) => {
                state.cable_drag = moved(*start, point).then(|| (from.clone(), point));
            }
            Some(Drag::Box(start, mode)) => state.selection_box = Some((*start, point, *mode)),
            Some(Drag::Placement(..)) => self.pending_move = Some(point),
            None => return false,
        }
        true
    }

    pub(super) fn flush(&mut self, state: &mut State) {
        if let Some(point) = self.pending_move.take() {
            state.preview_move(point);
        }
    }

    pub(super) fn cancel(&mut self, state: &mut State, frame: &Frame) {
        match self.drag.take() {
            Some(Drag::Pan(_, _, camera)) => state.cam = camera,
            Some(Drag::Sidebar(width)) => state.sidebar = width,
            Some(Drag::Divider(ratio)) => state.split.ratio = ratio,
            Some(Drag::Cable {
                previous_port,
                previous_units,
                ..
            }) => {
                state.selected_port = previous_port;
                state.selected_units = previous_units;
            }
            _ => {}
        }
        state.viewport(frame.width, frame.height);
        self.clear_preview(state);
        state.status = "GESTURE CANCELLED / ESC".into();
    }

    fn clear_preview(&mut self, state: &mut State) {
        state.cable_drag = None;
        state.selection_box = None;
        state.preview = None;
        self.pending_move = None;
    }
}

fn moved(start: Point, end: Point) -> bool {
    (start.0 - end.0).abs() + (start.1 - end.1).abs() > 4
}
