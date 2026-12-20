use crate::{
    bay,
    camera::Camera,
    draw::{Bitmap, Point, Rect, rgb},
    equipment,
    geometry::{Layout, Pick, Studio},
    model::{Bay, Device, Side},
    movement::Movement,
    placement::Layer,
    rack,
};

struct Face {
    device: Device,
    origin: Point,
    image: Bitmap,
}

pub struct Pane {
    pub view: Rect,
    pub camera: Camera,
    pub side: Side,
    pub tidy: bool,
    pub routes: std::cell::RefCell<Option<crate::tidy::Projection>>,
    faces: Vec<Face>,
    titles: [Bitmap; 2],
}

impl Pane {
    pub fn new(view: Rect, side: Side, bounds: Rect) -> Self {
        Self {
            view,
            side,
            tidy: false,
            routes: Default::default(),
            camera: Camera::fit(view, bounds),
            faces: Vec::new(),
            titles: std::array::from_fn(|_| Bitmap::new(0, 0)),
        }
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

    pub fn update_faces(&mut self, layout: &Layout, bay: &Bay, names: &[String; 2]) {
        self.faces.clear();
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
                equipment::draw(module, layout.side)
            });
        }
        self.cache_face(Device::Samson, layout.bay, || bay::draw(bay, layout));
    }

    pub fn update_bay(&mut self, layout: &Layout, bay: &Bay) {
        self.faces.retain(|f| f.device != Device::Samson);
        self.cache_face(Device::Samson, layout.bay, || bay::draw(bay, layout));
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

    pub fn draw(&self, frame: &mut Bitmap, studio: &Studio, movement: Option<&Movement>) {
        self.grid(frame);
        let layout = studio.layout(self.side);
        let active = movement.filter(|m| m.moved());
        let picked = active.map(|m| m.pick);
        let paint = |frame: &mut Bitmap, device| {
            let origin = self.camera.project(layout.rect(device));
            let face = self.faces.iter().find(|f| f.device == device).unwrap();
            frame.blit(&face.image, (origin.x, origin.y));
        };
        for &layer in &studio.placement.layers {
            match layer {
                Layer::Rack(i) => {
                    rack::draw(
                        frame,
                        &self.camera,
                        layout.rack(&studio.placement, i),
                        &self.titles[i],
                        picked == Some(Pick::Rack(i)),
                    );
                    for &d in &studio.placement.racks[i].devices {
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
