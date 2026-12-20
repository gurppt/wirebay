use crate::{assembly::Patch, interaction::Wiring, model::Mode, placement::Placement};
use std::collections::VecDeque;

pub enum Edit {
    Move(Placement),
    Patch(Patch),
    Mode(usize, Mode),
}

impl Edit {
    fn swap(&mut self, placement: &mut Placement, wiring: &mut Wiring) {
        match self {
            Self::Move(p) => std::mem::swap(p, placement),
            Self::Patch(l) => std::mem::swap(l, &mut wiring.patch),
            Self::Mode(i, mode) => std::mem::swap(mode, &mut wiring.bay.modes[*i]),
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

    pub fn step(&mut self, placement: &mut Placement, wiring: &mut Wiring, redo: bool) -> bool {
        if redo {
            let Some(mut next) = self.future.pop() else {
                return false;
            };
            next.swap(placement, wiring);
            self.past.push_back(next);
        } else {
            let Some(mut previous) = self.past.pop_back() else {
                return false;
            };
            previous.swap(placement, wiring);
            self.future.push(previous);
        }
        true
    }
}
