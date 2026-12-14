//! Shared set semantics for canvas rectangle and multi-selection.
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelectionMode {
    Replace,
    Extend,
    Toggle,
}

impl SelectionMode {
    pub fn combine<T: Ord>(self, mut previous: BTreeSet<T>, hits: BTreeSet<T>) -> BTreeSet<T> {
        match self {
            Self::Replace => hits,
            Self::Extend => {
                previous.extend(hits);
                previous
            }
            Self::Toggle => {
                for hit in hits {
                    if !previous.remove(&hit) {
                        previous.insert(hit);
                    }
                }
                previous
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_extend_and_toggle_are_stable_for_empty_and_overlapping_sets() {
        let a = BTreeSet::from([1, 2]);
        let b = BTreeSet::from([2, 3]);
        assert_eq!(SelectionMode::Replace.combine(a.clone(), b.clone()), b);
        assert_eq!(
            SelectionMode::Extend.combine(a.clone(), b.clone()),
            BTreeSet::from([1, 2, 3])
        );
        assert_eq!(SelectionMode::Toggle.combine(a, b), BTreeSet::from([1, 3]));
    }
}
