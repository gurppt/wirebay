//! Direction of individual cords in confirmed passive networks.
use super::{Document, Signal, Terminal};
use std::collections::{BTreeMap, BTreeSet};

type Directions = (BTreeMap<u32, bool>, BTreeMap<(u32, bool), bool>);

pub(super) fn cable_directions(
    doc: &Document,
    terminals: &BTreeMap<Terminal, usize>,
    edges: &[(usize, usize)],
    roots: &[usize],
    signals: &[Signal],
    drivers: &[BTreeSet<usize>],
) -> Directions {
    use super::Contact;
    use crate::document::{DistributionPinout, Role};
    let mut neighbors = vec![Vec::new(); roots.len()];
    for &(a, b) in edges {
        neighbors[a].push(b);
        neighbors[b].push(a);
    }
    let mut pending = Vec::new();
    let mut visited = vec![0u64; roots.len()];
    let mut front = BTreeMap::new();
    let mut rear = BTreeMap::new();
    for (&id, cable) in &doc.cables {
        if cable
            .distribution_y
            .as_ref()
            .is_some_and(|y| y.pinout == DistributionPinout::Unknown)
            || cable.insert_y.is_none()
                && cable.ends().any(|end| {
                    doc.socket(end)
                        .is_none_or(|socket| socket.role == Role::Insert)
                })
        {
            continue;
        }
        let legs =
            std::iter::once((false, &cable.b)).chain(cable.third_end().map(|end| (true, end)));
        for (branch, end) in legs {
            let contact = match (cable.insert_y.is_some(), branch) {
                (true, false) => Contact::Send,
                (true, true) => Contact::Return,
                _ => Contact::Jack,
            };
            let a = terminals[&Terminal {
                end: cable.a.clone(),
                contact,
            }];
            let b = terminals[&Terminal::jack(end.clone())];
            let net = roots[a];
            if signals[net].conflict || signals[net].confirmed.is_empty() || drivers[net].len() != 1
            {
                continue;
            }
            let source = *drivers[net].first().unwrap();
            let stamp = u64::from(id) * 2 + u64::from(branch);
            // Removing one physical leg must isolate its other side from the driver.
            pending.push(source);
            while let Some(at) = pending.pop() {
                if visited[at] == stamp {
                    continue;
                }
                visited[at] = stamp;
                pending.extend(neighbors[at].iter().copied().filter(|&next| {
                    (at, next) != (a, b) && (at, next) != (b, a) && visited[next] != stamp
                }));
            }
            let from_a = match (visited[a] == stamp, visited[b] == stamp) {
                (true, false) => true,
                (false, true) => false,
                _ => continue,
            };
            if cable.is_front() {
                front.insert(id, from_a);
            } else {
                rear.insert((id, branch), from_a);
            }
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
