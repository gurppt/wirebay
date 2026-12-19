//! Reversible cable and route records shared by both editors.
use super::{BTreeMap, Cable, Document, RouteDrawing, RouteKey};

pub type CableRecords = Vec<(u32, Option<Cable>)>;
pub type Drawings = BTreeMap<RouteKey, RouteDrawing>;

pub fn snapshot(document: &Document, ids: impl IntoIterator<Item = u32>) -> CableRecords {
    ids.into_iter()
        .map(|id| (id, document.cables.get(&id).cloned()))
        .collect()
}

pub fn remove_orphan_drawings(document: &Document, routes: &mut Drawings) -> Drawings {
    let mut removed = Drawings::new();
    routes.retain(|key, route| {
        let keep = document.cables.contains_key(&key.0);
        if !keep {
            removed.insert(*key, route.clone());
        }
        keep
    });
    removed
}

/// Apply an inverse captured from a validated edit in the same history.
/// The returned record is the inverse for the other direction.
pub fn swap(
    document: &mut Document,
    routes: &mut Drawings,
    cables: CableRecords,
    drawings: Drawings,
) -> (CableRecords, Drawings) {
    let mut inverse = Vec::with_capacity(cables.len());
    for (id, cable) in cables {
        let previous = if let Some(cable) = cable {
            document.cables.insert(id, cable)
        } else {
            document.cables.remove(&id)
        };
        inverse.push((id, previous));
    }
    let removed = remove_orphan_drawings(document, routes);
    routes.extend(drawings);
    (inverse, removed)
}
