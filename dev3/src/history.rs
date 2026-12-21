use crate::{
    assembly::Patch,
    geometry::Studio,
    interaction::Wiring,
    model::{BayState, Device, Mode, Side},
    placement::Placement,
};
use std::collections::VecDeque;

pub enum Edit {
    Move(Side, Placement),
    Link(Option<Placement>),
    Patch(Patch),
    Mode(Device, usize, Mode),
    Rename(Device, Option<String>),
    Inventory {
        device: Device,
        positions: Placement,
        independent_front: Option<Placement>,
        patch: Option<Patch>,
        state: Option<Box<BayState>>,
        alias: Option<String>,
    },
}

impl Edit {
    fn swap(&mut self, studio: &mut Studio, wiring: &mut Wiring) {
        let mut swap_alias = |device: Device, alias: &mut Option<String>| {
            *alias = match alias.take() {
                Some(saved) => wiring.bay.aliases.insert(device, saved),
                None => wiring.bay.aliases.remove(&device),
            };
        };
        match self {
            Self::Rename(device, alias) => swap_alias(*device, alias),
            Self::Move(side, p) => std::mem::swap(p, studio.placement_for_mut(*side)),
            Self::Link(front) => std::mem::swap(front, &mut studio.independent_front),
            Self::Patch(l) => std::mem::swap(l, &mut wiring.patch),
            Self::Mode(d, i, mode) => {
                std::mem::swap(mode, &mut wiring.bay.states.get_mut(d).unwrap().modes[*i])
            }
            Self::Inventory {
                device,
                positions,
                independent_front,
                patch,
                state,
                alias,
            } => {
                swap_alias(*device, alias);
                std::mem::swap(positions, &mut studio.placement);
                std::mem::swap(independent_front, &mut studio.independent_front);
                if let Some(patch) = patch {
                    std::mem::swap(patch, &mut wiring.patch);
                }
                if let Some(saved) = state.take() {
                    wiring.bay.states.insert(*device, *saved);
                } else {
                    *state = wiring.bay.states.remove(device).map(Box::new);
                }
            }
        }
    }
}

#[derive(Default)]
pub struct History {
    past: VecDeque<Edit>,
    future: Vec<Edit>,
}

impl History {
    pub fn record(&mut self, before: Edit) {
        self.future.clear();
        if self.past.len() == 64 {
            self.past.pop_front();
        }
        self.past.push_back(before);
    }

    pub fn step(&mut self, studio: &mut Studio, wiring: &mut Wiring, redo: bool) -> Option<&Edit> {
        if redo {
            let mut next = self.future.pop()?;
            next.swap(studio, wiring);
            self.past.push_back(next);
            self.past.back()
        } else {
            let mut previous = self.past.pop_back()?;
            previous.swap(studio, wiring);
            self.future.push(previous);
            self.future.last()
        }
    }
}
