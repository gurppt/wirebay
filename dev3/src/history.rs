use crate::{interaction::Link, placement::Placement};
use std::collections::VecDeque;

pub enum Edit {
    Move(Placement),
    Patch(Vec<Link>),
}

impl Edit {
    fn swap(&mut self, placement: &mut Placement, links: &mut Vec<Link>) {
        match self {
            Self::Move(p) => std::mem::swap(p, placement),
            Self::Patch(l) => std::mem::swap(l, links),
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

    pub fn step(&mut self, placement: &mut Placement, links: &mut Vec<Link>, redo: bool) -> bool {
        if redo {
            let Some(mut next) = self.future.pop() else {
                return false;
            };
            next.swap(placement, links);
            self.past.push_back(next);
        } else {
            let Some(mut previous) = self.past.pop_back() else {
                return false;
            };
            previous.swap(placement, links);
            self.future.push(previous);
        }
        true
    }
}
