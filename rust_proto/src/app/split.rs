use super::*;
use crate::{paint::Rect, patchbay::Side, studio::Projection};
use wirebay::{
    document::project::{ProjectFace, ProjectSplit},
    split_geometry,
};

fn side(face: ProjectFace) -> Side {
    match face {
        ProjectFace::Rear => Side::Rear,
        ProjectFace::Front => Side::Front,
    }
}

pub(super) fn face_name(side: Side) -> &'static str {
    match side {
        Side::Rear => "REAR",
        Side::Front => "FRONT",
    }
}

pub(super) fn initial_side(project: &Project) -> Side {
    let layout = &project.layout;
    side(
        layout
            .pane_faces
            .filter(|_| layout.split.is_some())
            .map_or(layout.face, |faces| faces[layout.active_pane.min(1)]),
    )
}

pub(super) struct Split {
    pub axis: ProjectSplit,
    pub enabled: bool,
    pub ratio: f64,
    active: usize,
    other: Projection,
}

impl Split {
    pub fn new(project: Option<&Project>, camera: Camera) -> Self {
        let layout = project.map(|project| &project.layout);
        let enabled = layout.is_some_and(|layout| layout.split.is_some());
        let active = layout
            .filter(|_| enabled)
            .map_or(0, |layout| layout.active_pane.min(1));
        let opposite = |face| match face {
            Side::Rear => Side::Front,
            Side::Front => Side::Rear,
        };
        let other_side = layout.map_or(Side::Front, |layout| {
            layout.pane_faces.filter(|_| enabled).map_or_else(
                || opposite(side(layout.face)),
                |faces| side(faces[1 - active]),
            )
        });
        Self {
            axis: layout.map_or(ProjectSplit::SideBySide, |layout| {
                layout.split.unwrap_or(layout.last_split)
            }),
            enabled,
            ratio: layout.map_or(0.5, |layout| layout.split_ratio),
            active,
            other: Projection {
                camera,
                side: other_side,
            },
        }
    }

    fn rects(&self, area: Rect) -> [Rect; 2] {
        let (first, bar, second) = split_geometry::sizes(self.extent(area), self.ratio);
        match self.axis {
            ProjectSplit::SideBySide => [
                Rect { w: first, ..area },
                Rect {
                    x: area.x + first + bar,
                    w: second,
                    ..area
                },
            ],
            ProjectSplit::Stacked => [
                Rect { h: first, ..area },
                Rect {
                    y: area.y + first + bar,
                    h: second,
                    ..area
                },
            ],
        }
    }

    fn extent(&self, area: Rect) -> i32 {
        match self.axis {
            ProjectSplit::SideBySide => area.w,
            ProjectSplit::Stacked => area.h,
        }
    }
}

impl State {
    pub(super) fn draw_canvas(
        &self,
        frame: &mut Frame,
        pal: &scene::Palette,
        atlas: &atlas::Atlas,
    ) {
        let project = self.project.as_ref().expect("canvas has document");
        let active = self.active_projection();
        let other = self.other_projection();
        let during_box = self.selection_box.map(|(start, end, mode)| {
            studio::select_units(project, self.cam, start, end, &self.selected_units, mode)
        });
        let drag = self.cable_drag.as_ref().map(|(from, point)| (from, *point));
        let selected = self.selected_port.as_ref();
        let preview = self.placement_view(project);
        for (index, pane) in std::iter::once(active).chain(other).enumerate() {
            let selection_box = if index == 0 {
                self.selection_box.map(|(a, b, _)| (a, b))
            } else {
                None
            };
            studio::draw(
                frame,
                pane.camera,
                pal,
                atlas,
                project,
                selected,
                drag,
                pane.side,
                during_box.as_ref().unwrap_or(&self.selected_units),
                selection_box,
                preview,
                other.is_none(),
                self.signal.result.as_ref(),
            );
            if !self.wiring.sources.is_empty() {
                studio::draw_range(
                    frame,
                    pane,
                    pal,
                    project,
                    &self.wiring.sources,
                    &self.wiring.targets,
                    self.wiring.invalid_start(),
                );
            }
        }
        if let Some(other) = other {
            let area = self.inactive_cam.viewport;
            frame.clip(area);
            if let Some(divider) = self.divider() {
                frame.rect(divider, pal.chrome);
            }
            studio::draw_split_links(
                frame,
                area,
                pal,
                project,
                [active, other],
                preview,
                selected,
                drag,
            );
            for (index, pane) in [active, other].into_iter().enumerate() {
                let viewport = pane.camera.viewport;
                let badge = Rect {
                    x: viewport.x + viewport.w - 42,
                    y: viewport.y + 3,
                    w: 38,
                    h: 15,
                };
                frame.clip(viewport);
                frame.rect(badge, if index == 0 { pal.accent } else { pal.chrome });
                paint::screen_text(
                    frame,
                    badge.x + 3,
                    badge.y + 1,
                    face_name(pane.side),
                    paint::Face::Body,
                    badge.w - 4,
                    if index == 0 { pal.canvas } else { pal.text },
                );
            }
        }
    }

    pub(super) fn load_cameras(&mut self) {
        let Some(project) = &self.project else { return };
        let camera_for = |side, viewport| {
            let saved = match side {
                Side::Rear => project.layout.rear_camera,
                Side::Front => project.layout.front_camera,
            };
            saved.filter(|camera| !camera.auto_fit).map_or_else(
                || studio::fit(project, viewport),
                |camera| Camera {
                    x: camera.origin[0] * studio::PLACEMENT_SCALE,
                    y: camera.origin[1] * studio::PLACEMENT_SCALE,
                    zoom: camera.zoom,
                    viewport,
                },
            )
        };
        self.cam = camera_for(self.bay.side, self.cam.viewport);
        self.split.other.camera =
            camera_for(self.split.other.side, self.split.other.camera.viewport);
    }

    pub(super) fn split_visible(&self) -> bool {
        self.overview && self.split.enabled
    }

    pub(super) fn resize_views(&mut self, area: Rect) {
        let studio = if self.overview {
            &mut self.cam
        } else {
            &mut self.inactive_cam
        };
        if self.split.enabled {
            let rects = self.split.rects(area);
            studio.viewport = rects[self.split.active];
            self.split.other.camera.viewport = rects[1 - self.split.active];
        } else {
            studio.viewport = area;
        }
        let detail = if self.overview {
            &mut self.inactive_cam
        } else {
            &mut self.cam
        };
        detail.viewport = area;
    }

    pub(super) fn active_projection(&self) -> Projection {
        Projection {
            camera: self.cam,
            side: self.bay.side,
        }
    }

    pub(super) fn other_projection(&self) -> Option<Projection> {
        self.split_visible().then_some(self.split.other)
    }

    pub(super) fn projection_at(&self, point: (i32, i32)) -> Option<Projection> {
        std::iter::once(self.active_projection())
            .chain(self.other_projection())
            .find(|pane| studio::in_view(pane.camera, point))
    }

    pub(super) fn activate_at(&mut self, point: (i32, i32)) -> bool {
        if !self
            .other_projection()
            .is_some_and(|pane| studio::in_view(pane.camera, point))
        {
            return false;
        }
        std::mem::swap(&mut self.cam, &mut self.split.other.camera);
        std::mem::swap(&mut self.bay.side, &mut self.split.other.side);
        self.split.active = 1 - self.split.active;
        self.refresh_bay();
        true
    }

    pub(super) fn divider(&self) -> Option<Rect> {
        if !self.split_visible() {
            return None;
        }
        let [first, second] = self.split.rects(self.inactive_cam.viewport);
        Some(match self.split.axis {
            ProjectSplit::SideBySide => Rect {
                x: first.x + first.w,
                w: second.x - first.x - first.w,
                ..first
            },
            ProjectSplit::Stacked => Rect {
                y: first.y + first.h,
                h: second.y - first.y - first.h,
                ..first
            },
        })
    }

    pub(super) fn resize_split(&mut self, point: (i32, i32)) {
        let area = self.inactive_cam.viewport;
        let offset = match self.split.axis {
            ProjectSplit::SideBySide => point.0 - area.x,
            ProjectSplit::Stacked => point.1 - area.y,
        };
        self.split.ratio = split_geometry::ratio_at(self.split.extent(area), f64::from(offset));
        self.resize_views(area);
    }

    pub(super) fn toggle_split(&mut self) {
        if !self.overview {
            return;
        }
        let first_open =
            !self.split.enabled && self.split.other.camera.viewport == self.inactive_cam.viewport;
        self.split.enabled = !self.split.enabled;
        self.resize_views(self.inactive_cam.viewport);
        if first_open {
            let project = self.project.as_ref().unwrap();
            self.split.other.camera = studio::fit(project, self.split.other.camera.viewport);
        }
        self.status = if self.split.enabled {
            "SPLIT / DRAG DIVIDER | REAR OR FRONT CHANGES ACTIVE PANE"
        } else {
            "STUDIO / DRAG PORTS TO PATCH"
        }
        .into();
    }

    pub(super) fn rotate_split(&mut self) {
        self.split.axis = match self.split.axis {
            ProjectSplit::SideBySide => ProjectSplit::Stacked,
            ProjectSplit::Stacked => ProjectSplit::SideBySide,
        };
        self.resize_views(self.inactive_cam.viewport);
    }
}
