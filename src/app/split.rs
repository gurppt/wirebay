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
        self.split = axis;
        if let Some(axis) = axis {
            self.last_split = axis;
            self.status = "Split / Glisser la separation / Rear ou Front pour agrandir".into();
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
        let (rear, front) = self.split.map_or((area, area), |axis| {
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
        for (camera, layout, viewport) in [
            (&mut self.camera, &self.layout, rear),
            (&mut self.front_camera, &self.front_layout, front),
        ] {
            if camera.viewport != viewport {
                camera.viewport = viewport;
                if camera.auto_fit {
                    layout.fit(camera, &self.rack_bounds);
                }
            }
        }
    }

    pub(super) fn view_at(&self, screen: P) -> Option<View> {
        if self.split.is_none() {
            return self.in_canvas(screen).then_some(self.view);
        }
        [View::Rear, View::Front]
            .into_iter()
            .find(|&view| self.camera_for(view).viewport.contains(screen))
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
