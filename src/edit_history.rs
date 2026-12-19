//! Bounded session history. Applying records belongs to the project/editor.
use std::collections::VecDeque;

pub struct EditHistory<T> {
    undo: VecDeque<T>,
    redo: Vec<T>,
}

impl<T> Default for EditHistory<T> {
    fn default() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }
}

impl<T> EditHistory<T> {
    pub fn len(&self, redo: bool) -> usize {
        if redo {
            self.redo.len()
        } else {
            self.undo.len()
        }
    }

    pub fn can_step(&self, redo: bool) -> bool {
        self.len(redo) != 0
    }

    pub fn push(&mut self, entry: T) {
        if self.undo.len() == 32 {
            self.undo.pop_front();
        }
        self.undo.push_back(entry);
        self.redo.clear();
    }

    pub fn take(&mut self, redo: bool) -> Option<T> {
        if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        }
    }

    /// Return a failed edit to the source stack, or an inverse to the other.
    pub fn put(&mut self, redo: bool, entry: T) {
        if redo {
            self.redo.push(entry);
        } else {
            self.undo.push_back(entry);
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = &T> {
        self.undo.iter().chain(&self.redo)
    }
}
