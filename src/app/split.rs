use super::{App, Drag, View};
use crate::layout::{Viewport, P};

const BAR: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SplitAxis {
    SideBySide,
    Stacked,
}

impl App {
    pub(super) fn set_split(&mut self, axis: Option<SplitAxis>) {
        self.reset_edit();
        if self.split.is_some() && axis.is_none() {
            // Keep the active pane's camera attached to its face outside Split.
            let active = self.active_pane.min(1);
            let other = 1 - active;
            let (active_camera, other_camera) =
                (*self.pane_camera(active), *self.pane_camera(other));
            match self.view {
                View::Rear => {
                    self.camera = active_camera;
                    self.front_camera = other_camera;
                }
                View::Front => {
                    self.front_camera = active_camera;
                    self.camera = other_camera;
                }
            }
            self.panes = [self.view, self.view.other()];
            self.active_pane = 0;
            self.pane_cursor.set(0);
            self.status = Self::face_status(self.view).into();
        }
        self.split = axis;
        if let Some(axis) = axis {
            self.last_split = axis;
            self.status =
                "Split / Glisser la separation / Rear ou Front change le panneau actif".into();
            self.pane_cursor.set(self.active_pane.min(1));
        }
        self.update_viewports();
    }

    fn split_extent(&self, axis: SplitAxis) -> (Viewport, i32, i32) {
        let area = self.canvas_area();
        let extent = match axis {
            SplitAxis::SideBySide => area.width,
            SplitAxis::Stacked => area.height,
        };
        let bar = BAR.min((extent - 2).max(0));
        (area, (extent - bar).max(2), bar)
    }

    pub(crate) fn update_viewports(&mut self) {
        let area = self.canvas_area();
        let (first, second) = self.split.map_or((area, area), |axis| {
            let (_, extent, bar) = self.split_extent(axis);
            let first = (self.split_ratio * f64::from(extent)).round() as i32;
            let margin = 96.min(extent / 2);
            let first = first.clamp(margin, extent - margin);
            match axis {
                SplitAxis::SideBySide => (
                    Viewport {
                        width: first,
                        ..area
                    },
                    Viewport {
                        x: area.x + first + bar,
                        width: extent - first,
                        ..area
                    },
                ),
                SplitAxis::Stacked => (
                    Viewport {
                        height: first,
                        ..area
                    },
                    Viewport {
                        y: area.y + first + bar,
                        height: extent - first,
                        ..area
                    },
                ),
            }
        });
        let bounds = self.rack_bounds.clone();
        for (pane, viewport) in [first, second].into_iter().enumerate() {
            let face = self.panes[pane];
            let layout = match face {
                View::Rear => &self.layout,
                View::Front => &self.front_layout,
            };
            let rack_bounds = &bounds;
            let camera = if pane == 0 {
                &mut self.camera
            } else {
                &mut self.front_camera
            };
            if camera.viewport != viewport {
                camera.viewport = viewport;
                if camera.auto_fit {
                    layout.fit(camera, rack_bounds);
                }
            }
        }
    }

    pub(super) fn pane_at(&self, screen: P) -> Option<usize> {
        if self.split.is_none() {
            return self.active_camera().viewport.contains(screen).then_some(0);
        }
        (0..2).find(|&pane| self.pane_camera(pane).viewport.contains(screen))
    }

    pub(super) fn view_at(&self, screen: P) -> Option<View> {
        self.pane_at(screen).map(|pane| self.panes[pane])
    }

    /// Camera of the pane under `screen` when it shows `face`, else the active
    /// pane showing that face. Used by hit-testing so both identical faces keep
    /// their own pan and zoom.
    pub(crate) fn camera_at(&self, screen: P, face: View) -> &crate::layout::Camera {
        self.pane_at(screen)
            .filter(|&pane| self.split.is_some() && self.panes[pane] == face)
            .map_or_else(|| self.camera_for(face), |pane| self.pane_camera(pane))
    }

    pub fn divider(&self) -> Option<Viewport> {
        let rear = self.camera.viewport;
        let front = self.front_camera.viewport;
        Some(match self.split? {
            SplitAxis::SideBySide => Viewport {
                x: rear.right(),
                width: front.x - rear.right(),
                ..rear
            },
            SplitAxis::Stacked => Viewport {
                y: rear.bottom(),
                height: front.y - rear.bottom(),
                ..rear
            },
        })
    }

    pub(super) fn press_divider(&mut self, screen: P) -> bool {
        if self.divider().is_some_and(|bar| bar.contains(screen)) {
            self.hover = None;
            self.drag = Some(Drag::Divider(self.split_ratio));
            return true;
        }
        false
    }

    pub(super) fn move_divider(&mut self, screen: P) {
        let Some(axis) = self.split else { return };
        let (area, extent, bar) = self.split_extent(axis);
        let at = match axis {
            SplitAxis::SideBySide => screen.x - f64::from(area.x),
            SplitAxis::Stacked => screen.y - f64::from(area.y),
        };
        self.split_ratio = ((at - f64::from(bar) / 2.) / f64::from(extent)).clamp(0., 1.);
        self.update_viewports();
    }
}
