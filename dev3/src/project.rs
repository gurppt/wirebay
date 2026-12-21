//! Projection of a validated Wirebay document onto the two physical faces.
use crate::{
    assembly::{Distribution, Lane, Link, Multipair, Patch},
    cable::Cable,
    draw::{Bitmap, Font, Rect, rgb},
    geometry::{CHANNEL_PORTS, Layout, Module, Studio, socket},
    model::{Device, Jack, Port, Side},
    panel,
    placement::{Layer, Placement, Rack},
};
use std::path::Path;
use wirebay::{
    document::{Document, End, Role, bay::pair_number, project::Project},
    instance::UnitId,
};

const LEGACY: [u32; 10] = [
    0x8dd3c1, 0xffbc66, 0x9ebde3, 0xc6abcd, 0x9acb8c, 0xe47b78, 0xe49b63, 0x79c7d3, 0xd58bad,
    0xd7c486,
];
const PAIR: u64 = 1 << 32;
const EMPTY: u64 = 1 << 48;
pub const NEW: u64 = 1 << 63;

pub struct Session {
    pub project: Project,
}

fn port(doc: &Document, id: UnitId, i: usize) -> Port {
    let s = &doc.device(id).unwrap().sockets[i];
    let side = if End::new(id, &s.id).is_front() {
        Side::Front
    } else {
        Side::Rear
    };
    Port::Socket(i, side, s.role)
}

impl Session {
    pub fn load(path: &Path) -> Result<Self, String> {
        let project = Project::load(path)?;
        Ok(Self { project })
    }

    fn jack(&self, end: &End) -> Jack {
        let doc = &self.project.document;
        let i = doc
            .device(end.unit)
            .unwrap()
            .sockets
            .iter()
            .position(|s| s.id == end.socket)
            .unwrap();
        Jack::Unit(Device::Real(end.unit), port(doc, end.unit, i))
    }

    pub fn end(&self, j: Jack) -> End {
        let Jack::Unit(Device::Real(id), Port::Socket(i, ..)) = j else {
            unreachable!()
        };
        End::new(id, &self.project.document.device(id).unwrap().sockets[i].id)
    }

    pub fn hint(&self, j: Jack) -> String {
        let e = self.end(j);
        let doc = &self.project.document;
        let s = doc.socket(&e).unwrap();
        let badge = doc
            .cabled_ports()
            .patch_badge(&e)
            .map(|b| format!(" / {} {}", doc.alias(b.peer), b.role))
            .unwrap_or_default();
        format!(
            "{} / {} / {} {}{}",
            doc.alias(e.unit),
            s.id,
            s.label,
            s.connector,
            badge
        )
    }

    pub fn patch(&self) -> Patch {
        let doc = &self.project.document;
        let mut patch = Patch::default();
        for (&key, c) in &doc.cables {
            let id = u64::from(key);
            let (a, b) = (self.jack(&c.a), self.jack(&c.b));
            let color = c.color.unwrap_or(doc.cable_color_owner(c).0 as usize) % 4;
            if let Some(third) = c.third_end() {
                patch.ys.push(Distribution {
                    id,
                    color,
                    ends: [a, b, self.jack(third)],
                    panels: [0; 3],
                    offset: None,
                });
            } else {
                patch.links.push(Link {
                    cable: Cable { id, a, b, color },
                    split_from: None,
                });
            }
        }
        for (&key, m) in doc.multipairs() {
            let id = PAIR + u64::from(key);
            let lanes = m
                .lanes
                .iter()
                .enumerate()
                .map(|(i, l)| match l {
                    Some(l) => Lane {
                        id: u64::from(l.cable),
                        reversed: l.reversed,
                        color: doc.cables.get(&l.cable).and_then(|c| c.color),
                    },
                    None => Lane {
                        id: EMPTY + (id << 8) + i as u64,
                        reversed: false,
                        color: None,
                    },
                })
                .collect();
            patch.pairs.push(Multipair {
                id,
                color: m.color.unwrap_or(0),
                trunk: None,
                offsets: [None; 2],
                lanes,
                split_from: None,
            });
        }
        patch
    }

    pub fn studio(&self) -> (Studio, Vec<String>) {
        let p = &self.project;
        let mut names = Vec::new();
        let mut placement = Placement {
            racks: Vec::new(),
            layers: Vec::new(),
        };
        for f in p.layout.frames.values() {
            if let Some(r) = &f.rack {
                placement.layers.push(Layer::Rack(names.len()));
                names.push(f.name.clone());
                placement.racks.push(Rack {
                    origin: position(r.origin.map(f64::from)),
                    devices: r.order.iter().copied().map(Device::Real).collect(),
                });
            }
        }
        for (i, id) in p.document.units().enumerate() {
            let d = Device::Real(id);
            if !placement.racks.iter().any(|r| r.devices.contains(&d)) {
                let at = p
                    .layout
                    .rear
                    .get(&id)
                    .map_or((0, i as i32 * 200), |v| position(v.position));
                placement.layers.push(Layer::Free(d, at));
            }
        }
        let mut studio = Studio {
            placement,
            independent_front: None,
            rear: self.layout(Side::Rear),
            front: self.layout(Side::Front),
        };
        studio.arrange();
        let b = studio.bounds(Side::Rear);
        studio.front.axis = b.x + b.right();
        studio.arrange();
        (studio, names)
    }

    fn color(&self, id: UnitId) -> u32 {
        let l = &self.project.layout;
        let palette = l
            .device_palette
            .as_ref()
            .unwrap_or(if l.legacy_device_palette {
                &LEGACY
            } else {
                &wirebay::theme::DEVICE_COLORS
            });
        let i = l
            .rear
            .get(&id)
            .and_then(|p| p.color)
            .unwrap_or(id.0 as usize);
        palette[i % palette.len()]
    }

    // Match the physical profile, independently of the model name and JSON order.
    fn channel_pair(&self, id: UnitId, side: Side, body: u32) -> Option<Module> {
        let doc = &self.project.document;
        let def = doc.device(id)?;
        if def.panel_units.unwrap_or(1) != 1 || def.sockets.len() != CHANNEL_PORTS.len() {
            return None;
        }
        let device = Device::Real(id);
        let mut module = Module::channel_pair(device, doc.name(id), side);
        module.body = body;
        for (i, port) in CHANNEL_PORTS.into_iter().enumerate() {
            let key = Jack::Unit(device, port).id();
            let role = if matches!(port, Port::In(_)) {
                Role::Input
            } else {
                Role::Output
            };
            let index = def.sockets.iter().position(|s| {
                s.id == key && s.role == role && s.connector.eq_ignore_ascii_case("TRS")
            })?;
            if side == Side::Rear {
                module.ports[i].0 = Port::Socket(index, side, role);
            }
        }
        Some(module)
    }

    fn layout(&self, side: Side) -> Layout {
        let doc = &self.project.document;
        let cabled = doc.cabled_ports();
        let modules = doc
            .units()
            .map(|id| {
                let def = doc.device(id).unwrap();
                let pairs = doc.patch_pairs(id);
                let body = (self.color(id) >> 1) & 0x7f7f7f;
                if pairs == 0
                    && let Some(module) = self.channel_pair(id, side, body)
                {
                    return module;
                }
                let mut ports = Vec::new();
                let mut labels = Vec::new();
                let mut modes = Vec::new();
                let mut count = [0usize; 2];
                let width = if pairs > 0 {
                    (pairs as i32 * 36 + 64).max(400)
                } else {
                    928
                };
                for (i, s) in def.sockets.iter().enumerate() {
                    let p = port(doc, id, i);
                    let face = Jack::Unit(Device::Real(id), p).side();
                    let idx = count[face as usize];
                    count[face as usize] += 1;
                    if face != side {
                        continue;
                    }
                    let mut label = s.label.clone();
                    let mut section = None;
                    let (x, y) =
                        if let Some(n) = pair_number(&s.id).filter(|n| *n > 0 && *n <= pairs) {
                            let bottom = s.id.contains("-bottom-");
                            let col = if side == Side::Rear { pairs - n } else { n - 1 };
                            let x = 50 + 36 * col as i32;
                            if let Some(b) = cabled.patch_badge(&End::new(id, &s.id)) {
                                label = b.role.into();
                                section = Some(if b.automatic {
                                    (doc.alias(b.peer).into(), self.color(b.peer))
                                } else {
                                    (b.group.into(), b.color.rgb())
                                });
                            } else {
                                label.clear();
                            }
                            if !bottom && doc.has_normalisation(id) {
                                let mode = doc.normal_mode(id, n).map_or("?", |m| m.abbreviation());
                                modes.push((Rect::new(x - 12, 96, 24, 18), n, mode));
                            }
                            label = format!("{n} {label}");
                            (x, if bottom { 134 } else { 76 })
                        } else {
                            (42 + 56 * (idx % 16) as i32, 60 + 50 * (idx / 16) as i32)
                        };
                    ports.push((p, socket(x, y)));
                    labels.push((label, section));
                }
                let h = if pairs > 0 {
                    if doc.has_normalisation(id) { 182 } else { 96 }
                } else {
                    let rows = count.into_iter().max().unwrap().div_ceil(16).max(1);
                    82 + 50 * (rows as i32 - 1).max(i32::from(def.panel_units.unwrap_or(1)) - 1)
                };
                Module {
                    device: Device::Real(id),
                    body,
                    title: format!("{}  /  {}", doc.alias(id), doc.name(id)),
                    rect: Rect::new(0, 0, width, h),
                    ports,
                    panel: Some(Panel {
                        bay: pairs > 0,
                        labels,
                        modes,
                    }),
                }
            })
            .collect();
        Layout {
            side,
            modules,
            axis: 0,
            bay_size: Rect::new(0, 0, 0, 0),
            pitch: 0,
            sections: Vec::new(),
        }
    }
}

fn position([x, y]: [f64; 2]) -> (i32, i32) {
    ((x * 1.25).round() as i32, (y * 1.5).round() as i32)
}

pub struct Panel {
    bay: bool,
    labels: Vec<(String, Option<(String, u32)>)>,
    pub modes: Vec<(Rect, usize, &'static str)>,
}

impl Panel {
    pub fn draw(&self, m: &Module, side: Side) -> Bitmap {
        let bounds = Rect::new(0, 0, m.rect.w, m.rect.h);
        let mut face = panel::chassis(bounds, side, m.body, &m.title, None);
        face.fill(
            Rect::new(19, 31, bounds.w - 38, bounds.h - 38),
            rgb(0x162338),
        );
        for ((_, r), (text, group)) in m.ports().zip(&self.labels) {
            let (x, y) = r.center();
            let bottom = y == 134 && self.bay;
            let label: String = text.chars().take(if self.bay { 6 } else { 9 }).collect();
            face.text(
                (
                    x - Font::Point.width(&label) / 2,
                    if bottom { y + 14 } else { y - 24 },
                ),
                &label,
                Font::Point,
                rgb(0xfff2d9),
            );
            if let Some((name, color)) = group {
                let y = if bottom { 158 } else { 33 };
                face.fill(Rect::new(x - 18, y, 36, 16), rgb(*color));
                let name: String = name.chars().take(6).collect();
                face.text(
                    (x - Font::Point.width(&name) / 2, y + 4),
                    &name,
                    Font::Point,
                    rgb(0x101827),
                );
            }
            panel::socket(&mut face, r, side);
        }
        for &(r, _, mode) in &self.modes {
            face.fill(r, rgb(if mode == "T" { 0x35526b } else { 0x9c5e37 }));
            face.text(
                (r.center().0 - Font::Label.width(mode) / 2, r.y + 1),
                mode,
                Font::Label,
                rgb(0xfff3db),
            );
        }
        face
    }
}
