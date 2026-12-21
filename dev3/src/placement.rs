use crate::{catalog::initial::*, draw::Point, model::Device};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rack {
    pub origin: Point,
    pub devices: Vec<Device>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Rack(usize),
    Free(Device, Point),
}

// Physical positions are independent of titles, sockets and cords.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub racks: Vec<Rack>,
    pub layers: Vec<Layer>,
}

impl Placement {
    pub fn reference() -> Self {
        Self {
            racks: vec![
                Rack {
                    origin: (0, 0),
                    devices: vec![SAMSON, UMC],
                },
                Rack {
                    origin: (112, 0),
                    devices: vec![DRAWMER, ALESIS],
                },
            ],
            layers: vec![
                Layer::Rack(0),
                Layer::Rack(1),
                Layer::Free(DELAY, (598, 364)),
                Layer::Free(REVERB, (598, 454)),
            ],
        }
    }

    pub fn raise(&mut self, rack: usize) {
        self.layers.retain(|l| *l != Layer::Rack(rack));
        self.layers.push(Layer::Rack(rack));
    }

    pub fn devices(&self) -> impl Iterator<Item = Device> + '_ {
        self.racks
            .iter()
            .flat_map(|r| r.devices.iter().copied())
            .chain(self.layers.iter().filter_map(|l| match l {
                Layer::Free(d, _) => Some(*d),
                Layer::Rack(_) => None,
            }))
    }

    pub fn remove(&mut self, device: Device) {
        for rack in &mut self.racks {
            rack.devices.retain(|&d| d != device);
        }
        self.layers
            .retain(|l| !matches!(l, Layer::Free(d, _) if *d == device));
    }

    pub fn place(&mut self, device: Device, target: Option<(usize, usize)>, origin: Point) {
        self.remove(device);
        if let Some((rack, slot)) = target {
            self.racks[rack].devices.insert(slot, device);
            self.raise(rack);
        } else {
            self.layers.push(Layer::Free(device, origin));
        }
    }
}
