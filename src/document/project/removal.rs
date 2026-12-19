//! Reversible Project unit removal. Physical assemblies keep their reserved lane IDs.
use super::{Placement, Project, RouteDrawing, RouteKey, StudioFrame, Terminal, UnitId};
use crate::document::RemovedUnit;
use std::collections::{BTreeMap, BTreeSet};

type Relation = (UnitId, UnitId);

struct FrameRemoval {
    id: u32,
    before: StudioFrame,
    after: Option<StudioFrame>,
}

pub struct RemovedModules {
    units: Vec<RemovedUnit>,
    rear: BTreeMap<UnitId, Placement>,
    front: BTreeMap<UnitId, [f64; 2]>,
    unfolded: BTreeSet<UnitId>,
    frames: Vec<FrameRemoval>,
    routes: BTreeMap<RouteKey, RouteDrawing>,
    open_relations: BTreeSet<Relation>,
    suspended_relations: BTreeSet<Relation>,
    sources: Vec<(usize, Terminal)>,
}

impl RemovedModules {
    pub fn cables(&self) -> impl Iterator<Item = &crate::document::Cable> {
        self.units.iter().flat_map(RemovedUnit::cables)
    }
}

impl Project {
    pub fn remove_modules(&mut self, ids: &[UnitId]) -> Result<Box<RemovedModules>, &'static str> {
        let mut units = self.document.remove_units(ids)?;
        units.reverse();
        let ids: BTreeSet<_> = ids.iter().copied().collect();
        let layout = &mut self.layout;
        let mut frames = Vec::new();
        layout.frames.retain(|&id, frame| {
            if frame.members.is_disjoint(&ids) {
                return true;
            }
            let before = frame.clone();
            frame.members.retain(|unit| !ids.contains(unit));
            if let Some(rack) = &mut frame.rack {
                rack.order.retain(|unit| !ids.contains(unit));
            }
            let keep = frame.rack.is_some() || !frame.members.is_empty();
            frames.push(FrameRemoval {
                id,
                before,
                after: keep.then(|| frame.clone()),
            });
            keep
        });
        let mut routes = BTreeMap::new();
        layout.routes.retain(|key, route| {
            let keep = self.document.cables.contains_key(&key.0);
            if !keep {
                routes.insert(*key, route.clone());
            }
            keep
        });
        let mut sources = Vec::new();
        let mut index = 0;
        self.sources.retain(|terminal| {
            let keep = !ids.contains(&terminal.end.unit);
            if !keep {
                sources.push((index, terminal.clone()));
            }
            index += 1;
            keep
        });
        let moved_relations = |relations: &mut BTreeSet<Relation>| {
            let removed: BTreeSet<_> = relations
                .iter()
                .copied()
                .filter(|(a, b)| ids.contains(a) || ids.contains(b))
                .collect();
            relations.retain(|pair| !removed.contains(pair));
            removed
        };
        Ok(Box::new(RemovedModules {
            units,
            frames,
            routes,
            sources,
            rear: ids
                .iter()
                .filter_map(|id| layout.rear.remove(id).map(|p| (*id, p)))
                .collect(),
            front: ids
                .iter()
                .filter_map(|id| layout.front.remove(id).map(|p| (*id, p)))
                .collect(),
            unfolded: ids
                .iter()
                .copied()
                .filter(|id| layout.unfolded.remove(id))
                .collect(),
            open_relations: moved_relations(&mut layout.open_relations),
            suspended_relations: layout
                .suspended_relations
                .as_mut()
                .map_or_else(BTreeSet::new, moved_relations),
        }))
    }

    /// A failed restoration leaves both the project and the undo record unchanged.
    #[allow(clippy::boxed_local)] // History stores the transaction on the heap.
    pub fn restore_modules(
        &mut self,
        mut removed: Box<RemovedModules>,
    ) -> Result<(), Box<RemovedModules>> {
        let layout = &mut self.layout;
        if removed
            .frames
            .iter()
            .any(|frame| layout.frames.get(&frame.id) != frame.after.as_ref())
            || removed
                .routes
                .keys()
                .any(|key| layout.routes.contains_key(key))
        {
            return Err(removed);
        }
        if let Err(units) = self
            .document
            .restore_units(std::mem::take(&mut removed.units))
        {
            removed.units = units;
            return Err(removed);
        }
        layout.rear.extend(removed.rear);
        layout.front.extend(removed.front);
        layout.unfolded.extend(removed.unfolded);
        layout.frames.extend(
            removed
                .frames
                .into_iter()
                .map(|frame| (frame.id, frame.before)),
        );
        layout.routes.extend(removed.routes);
        layout.open_relations.extend(removed.open_relations);
        if !removed.suspended_relations.is_empty() {
            layout
                .suspended_relations
                .get_or_insert_with(BTreeSet::new)
                .extend(removed.suspended_relations);
        }
        for (index, source) in removed.sources {
            self.sources.insert(index.min(self.sources.len()), source);
        }
        Ok(())
    }
}
