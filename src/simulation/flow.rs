//! Direction of individual cords in confirmed passive networks.
use super::{Document, Signal, Terminal};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn cable_directions(
    doc: &Document,
    terminals: &BTreeMap<Terminal, usize>,
    edges: &[(usize, usize)],
    roots: &[usize],
    signals: &[Signal],
    drivers: &[BTreeSet<usize>],
) -> (BTreeMap<u32, bool>, BTreeMap<u32, bool>) {
    let mut neighbors = vec![Vec::new(); roots.len()];
    for &(a, b) in edges {
        neighbors[a].push(b);
        neighbors[b].push(a);
    }
    let mut pending = Vec::new();
    let mut visited = vec![0; roots.len()];
    let mut front = BTreeMap::new();
    let mut rear = BTreeMap::new();
    for (&id, cable) in &doc.cables {
        if cable.insert_y.is_some()
            || cable.ends().any(|end| {
                doc.socket(end)
                    .is_none_or(|socket| socket.role == crate::document::Role::Insert)
            })
        {
            continue;
        }
        let a = terminals[&Terminal::jack(cable.a.clone())];
        let b = terminals[&Terminal::jack(cable.b.clone())];
        let result = if cable.is_front() {
            &mut front
        } else {
            &mut rear
        };
        let net = roots[a];
        if signals[net].conflict || signals[net].confirmed.is_empty() || drivers[net].len() != 1 {
            continue;
        }
        let source = *drivers[net].first().unwrap();
        // Removing the cord must isolate one side from the driver. A passive loop is ambiguous.
        pending.push(source);
        while let Some(at) = pending.pop() {
            if visited[at] == id {
                continue;
            }
            visited[at] = id;
            pending.extend(neighbors[at].iter().copied().filter(|&next| {
                (at, next) != (a, b) && (at, next) != (b, a) && visited[next] != id
            }));
        }
        match (visited[a] == id, visited[b] == id) {
            (true, false) => {
                result.insert(id, true);
            }
            (false, true) => {
                result.insert(id, false);
            }
            _ => (),
        }
    }
    (front, rear)
}

#[cfg(test)]
mod tests {
    use crate::{
        document::{Definition, Document, End, NormalMode, Role},
        simulation::{simulate_with_flow, Terminal},
    };

    #[test]
    fn front_flow_follows_the_driver_and_leaves_passive_cycles_static() {
        let mut doc = Document::empty();
        let mut generator = Definition::new("Source");
        generator.add_series("Out", 1, Role::Output, "TRS").unwrap();
        let source = doc.install("source", "Source".into(), generator).unwrap();
        let source = Terminal::jack(End::new(source, "user-1"));
        let bay = doc.install_patchbay(2).unwrap();
        let port = |s| End::new(bay, s);
        doc.connect(source.end.clone(), port("rear-top-1")).unwrap();
        let id = doc
            .connect(port("front-top-2"), port("front-top-1"))
            .unwrap();
        let simulation =
            |doc: &Document, track| simulate_with_flow(doc, std::slice::from_ref(&source), track);
        assert_eq!(simulation(&doc, true).front_flows_from_a(id), Some(false));
        assert_eq!(simulation(&doc, false).front_flows_from_a(id), None);
        doc.connect(port("rear-bottom-1"), port("rear-bottom-2"))
            .unwrap();
        doc.set_normal_mode(bay, 1, Some(NormalMode::HalfNormal));
        doc.set_normal_mode(bay, 2, Some(NormalMode::HalfNormal));
        assert_eq!(simulation(&doc, true).front_flows_from_a(id), None);
        assert_eq!(
            simulation(&doc, true)
                .at(&Terminal::jack(port("front-top-2")))
                .unwrap()
                .confirmed
                .len(),
            1
        );
    }
}
