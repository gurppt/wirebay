use crate::{draw::Point, model::Device};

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

// Only placement is transactional. Titles, sockets and cords keep their identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub racks: [Rack; 2],
    pub layers: Vec<Layer>,
}

impl Placement {
    pub fn reference() -> Self {
        Self {
            racks: [
                Rack {
                    origin: (0, 0),
                    devices: vec![Device::Samson, Device::Behringer],
                },
                Rack {
                    origin: (112, 0),
                    devices: vec![Device::Drawmer, Device::Alesis],
                },
            ],
            layers: vec![Layer::Rack(0), Layer::Rack(1)],
        }
    }

    pub fn raise(&mut self, rack: usize) {
        self.layers.retain(|l| *l != Layer::Rack(rack));
        self.layers.push(Layer::Rack(rack));
    }

    pub fn place(&mut self, device: Device, target: Option<(usize, usize)>, origin: Point) {
        for rack in &mut self.racks {
            rack.devices.retain(|&d| d != device);
        }
        self.layers
            .retain(|l| !matches!(l, Layer::Free(d, _) if *d == device));
        if let Some((rack, slot)) = target {
            self.racks[rack].devices.insert(slot, device);
            self.raise(rack);
        } else {
            self.layers.push(Layer::Free(device, origin));
        }
    }
}
