use crate::placement::Placement;
use std::collections::VecDeque;

#[derive(Default)]
pub struct History {
    past: VecDeque<Placement>,
    future: Vec<Placement>,
}

impl History {
    pub fn record(&mut self, before: Placement, after: &Placement) {
        if before == *after {
            return;
        }
        self.future.clear();
        if self.past.len() == 64 {
            self.past.pop_front();
        }
        self.past.push_back(before);
    }

    pub fn step(&mut self, current: &mut Placement, redo: bool) -> bool {
        if redo {
            let Some(next) = self.future.pop() else {
                return false;
            };
            self.past.push_back(std::mem::replace(current, next));
        } else {
            let Some(previous) = self.past.pop_back() else {
                return false;
            };
            self.future.push(std::mem::replace(current, previous));
        }
        true
    }
}
