use crate::{
    bay,
    camera::Camera,
    draw::{Bitmap, Point, Rect, rgb},
    equipment,
    geometry::{Layout, Pick, Studio},
    model::{Bay, Device, Jack, Side},
    movement::Movement,
    placement::Layer,
    rack,
};

struct Face {
    device: Device,
    origin: Point,
    image: Bitmap,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Override {
    Detail,
    Group,
}

#[derive(Default)]
pub struct RearView {
    pub tidy: bool,
    exceptions: Vec<(Device, Override)>,
}

impl RearView {
    fn exception(&self, device: Device) -> Option<Override> {
        self.exceptions.iter().find(|e| e.0 == device).map(|e| e.1)
    }

    pub fn toggle(&mut self, device: Device, detail: bool) {
        let mode = if detail || self.tidy {
            Override::Detail
        } else {
            Override::Group
        };
        if let Some(n) = self.exceptions.iter().position(|e| e.0 == device) {
            if detail && self.exceptions[n].1 != mode {
                self.exceptions[n].1 = mode;
                return;
            }
            self.exceptions.swap_remove(n);
        } else {
            self.exceptions.push((device, mode));
        }
    }

    pub fn reset(&mut self, tidy: bool) {
        self.tidy = tidy;
        self.exceptions.clear();
    }

    pub fn mixed(&self) -> bool {
        !self.exceptions.is_empty()
    }
}

pub struct Pane {
    pub view: Rect,
    pub camera: Camera,
    pub side: Side,
    pub rear: RearView,
    pub routes: std::cell::RefCell<Option<crate::tidy::Projection>>,
    faces: Vec<Face>,
    titles: Vec<Bitmap>,
}

impl Pane {
    pub fn new(view: Rect, side: Side, bounds: Rect) -> Self {
        Self {
            view,
            side,
            rear: RearView::default(),
            routes: Default::default(),
            camera: Camera::fit(view, bounds),
            faces: Vec::new(),
            titles: Vec::new(),
        }
    }

    pub fn has_groups(&self) -> bool {
        self.side == Side::Rear && (self.rear.tidy || self.rear.mixed())
    }

    pub fn physical(&self, ends: [Jack; 2]) -> bool {
        if self.side == Side::Front || !self.rear.mixed() {
            return self.side == Side::Front || !self.rear.tidy;
        }
        let modes = ends.map(|j| self.rear.exception(j.device()));
        modes.contains(&Some(Override::Detail))
            || (!self.rear.tidy && !modes.contains(&Some(Override::Group)))
    }

    pub fn resize(&mut self, view: Rect) {
        let (x, y) = self.view.center();
        let (u, v) = view.center();
        self.camera.pan((u - x, v - y));
        self.view = view;
    }

    pub fn update_title(&mut self, i: usize, name: &str) {
        self.titles[i] = self.camera.rasterize(rack::title(name));
    }

    pub fn update_faces(&mut self, layout: &Layout, bay: &Bay, names: &[String]) {
        self.faces.clear();
        self.titles.resize_with(names.len(), || Bitmap::new(0, 0));
        for (i, name) in names.iter().enumerate() {
            self.update_title(i, name);
        }
        self.refresh_positions(layout, bay);
    }

    // At fractional zoom a new origin changes which source pixels are sampled.
    // Translate cached faces during a drag, then resample only the moved ones.
    pub fn refresh_positions(&mut self, layout: &Layout, bay: &Bay) {
        for module in &layout.modules {
            self.cache_face(module.device, module.rect, || {
                let tag =
                    matches!(module.device, Device::Native(..)).then(|| bay.tag(module.device));
                if module.device.is_bay() {
                    bay::draw(bay, layout, module, tag.as_deref())
                } else {
                    equipment::draw(module, layout.side, tag.as_deref())
                }
            });
        }
    }

    pub fn forget(&mut self, device: Device) {
        self.faces.retain(|f| f.device != device);
        self.rear.exceptions.retain(|e| e.0 != device);
        *self.routes.get_mut() = None;
    }

    pub fn update_face(&mut self, layout: &Layout, bay: &Bay, device: Device) {
        self.faces.retain(|f| f.device != device);
        self.refresh_positions(layout, bay);
    }

    fn cache_face(&mut self, device: Device, rect: Rect, draw: impl FnOnce() -> Bitmap) {
        let origin = (rect.x, rect.y);
        let image = || self.camera.at(origin).rasterize(draw());
        if let Some(face) = self.faces.iter_mut().find(|f| f.device == device) {
            if face.origin != origin && !self.camera.percent().is_multiple_of(100) {
                face.image = image();
            }
            face.origin = origin;
        } else {
            self.faces.push(Face {
                device,
                origin,
                image: image(),
            });
        }
    }

    fn grid(&self, frame: &mut Bitmap) {
        const GRID: i32 = 20;
        let view = self.view;
        let size = i32::from((self.camera.percent() + 50) / 100);
        let first = self.camera.logical_pixel((view.x, view.y));
        let last = self
            .camera
            .logical_pixel((view.right() - 1, view.bottom() - 1));
        for y in (first.1.div_euclid(GRID)..=last.1.div_euclid(GRID)).map(|n| n * GRID) {
            for x in (first.0.div_euclid(GRID)..=last.0.div_euclid(GRID)).map(|n| n * GRID) {
                let dot = self.camera.project(Rect::new(x, y, 1, 1));
                frame.fill(Rect::new(dot.x, dot.y, size, size), rgb(0x33405b));
            }
        }
    }

    pub fn draw(
        &self,
        frame: &mut Bitmap,
        studio: &Studio,
        movement: Option<&Movement>,
        selected: Option<Device>,
    ) {
        self.grid(frame);
        let layout = studio.layout(self.side);
        let placement = studio.placement_for(self.side);
        let active = movement.filter(|m| m.moved() && (studio.linked() || m.side == self.side));
        let picked = active.map(|m| m.pick);
        let paint = |frame: &mut Bitmap, device| {
            let origin = self.camera.project(layout.rect(device));
            let face = self.faces.iter().find(|f| f.device == device).unwrap();
            frame.blit(&face.image, (origin.x, origin.y));
            if selected == Some(device) && picked.is_none() {
                rack::outline(frame, &self.camera, layout.rect(device), 0xffc15d);
            }
            if self.side == Side::Rear
                && let Some(mode) = self.rear.exception(device)
            {
                let color = rgb(if mode == Override::Detail {
                    0xffce68
                } else {
                    0x4bd8c3
                });
                frame.fill(Rect::new(origin.x + 2, origin.y + 2, 14, 3), color);
                frame.fill(Rect::new(origin.x + 2, origin.y + 2, 3, 10), color);
            }
        };
        for &layer in &placement.layers {
            match layer {
                Layer::Rack(i) => {
                    rack::draw(
                        frame,
                        &self.camera,
                        layout.rack(placement, i),
                        &self.titles[i],
                        picked == Some(Pick::Rack(i)),
                    );
                    for &d in &placement.racks[i].devices {
                        if picked != Some(Pick::Device(d)) {
                            paint(frame, d);
                        }
                    }
                }
                Layer::Free(d, _) if picked != Some(Pick::Device(d)) => paint(frame, d),
                _ => {}
            }
        }
        if let Some(Pick::Device(d)) = picked {
            paint(frame, d);
            rack::outline(frame, &self.camera, layout.rect(d), 0xffc15d);
            if let Some(slot) = active.and_then(|m| m.slot) {
                rack::outline(frame, &self.camera, layout.reflect(slot), 0x4bd8c3);
            }
        }
    }
}
