use super::{End, Simulation, Terminal};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Serialize, Deserialize)]
pub struct PathTest {
    pub name: String,
    pub source: Terminal,
    pub via: Vec<Terminal>,
    pub destination: Terminal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PathOutcome {
    Reached,
    Inactive,
    Broken,
    Indeterminate,
    Conflict,
    MissingPort,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Interruption {
    Normalization,
    Insert,
}

pub struct PathResult {
    pub outcome: PathOutcome,
    pub location: End,
    pub interruption: Option<Interruption>,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Quality {
    Confirmed,
    Possible,
    Conflict,
}

#[derive(Clone, Copy)]
struct Reach {
    quality: Quality,
    position: usize,
}

impl PathTest {
    pub fn inactive(&self) -> PathResult {
        PathResult {
            outcome: PathOutcome::Inactive,
            location: self.source.end.clone(),
            interruption: None,
        }
    }
}

impl Simulation {
    pub fn check_path(&self, test: &PathTest) -> PathResult {
        let result = |outcome, end: &End| PathResult {
            outcome,
            location: end.clone(),
            interruption: None,
        };
        let Some(mut net) = self.network(&test.source) else {
            return result(PathOutcome::MissingPort, &test.source.end);
        };
        if !self.active_sources.contains(&test.source) {
            return test.inactive();
        }
        let mut quality = Reach {
            quality: Quality::Confirmed,
            position: net,
        };
        for waypoint in test.via.iter().chain(std::iter::once(&test.destination)) {
            let Some(target) = self.network(waypoint) else {
                return result(PathOutcome::MissingPort, &waypoint.end);
            };
            let visited = self.paths_from(net, target);
            let Some(path) = visited[target] else {
                if let Some(contact) = self.open_contact_to(&visited, target) {
                    if let Some(port) = &self.locations[contact.location] {
                        return PathResult {
                            outcome: PathOutcome::Broken,
                            location: port.clone(),
                            interruption: Some(contact.kind),
                        };
                    }
                }
                // A missing model path is a diagnosis at the reached input.
                // It does not create speculative audio edges to every output.
                if let Some(input) = self.undefined_inputs.iter().find(|input| {
                    input.unit == waypoint.end.unit
                        && self
                            .network(&Terminal::jack((*input).clone()))
                            .is_some_and(|point| visited[point].is_some())
                }) {
                    return result(PathOutcome::Indeterminate, input);
                }
                return result(PathOutcome::Broken, &waypoint.end);
            };
            if path.quality > quality.quality {
                quality = path;
            }
            net = target;
        }
        match quality.quality {
            Quality::Confirmed => result(PathOutcome::Reached, &test.destination.end),
            other => result(
                if other == Quality::Possible {
                    PathOutcome::Indeterminate
                } else {
                    PathOutcome::Conflict
                },
                self.locations[quality.position]
                    .as_ref()
                    .unwrap_or(&test.destination.end),
            ),
        }
    }

    fn paths_from(&self, from: usize, target: usize) -> Vec<Option<Reach>> {
        let mut best = vec![None; self.arcs.len()];
        let mut queue = VecDeque::from([(
            from,
            Reach {
                quality: if self.signals[from].conflict {
                    Quality::Conflict
                } else {
                    Quality::Confirmed
                },
                position: from,
            },
        )]);
        while let Some((at, reach)) = queue.pop_front() {
            if best[at].is_some_and(|earlier: Reach| earlier.quality <= reach.quality) {
                continue;
            }
            best[at] = Some(reach);
            if at == target && reach.quality == Quality::Confirmed {
                break;
            }
            for arc in &self.arcs[at] {
                let next = if self.signals[arc.to].conflict && reach.quality < Quality::Conflict {
                    Reach {
                        quality: Quality::Conflict,
                        position: arc.to,
                    }
                } else if let Some(port) = arc
                    .uncertain_at
                    .filter(|_| reach.quality == Quality::Confirmed)
                {
                    Reach {
                        quality: Quality::Possible,
                        position: port,
                    }
                } else {
                    reach
                };
                queue.push_back((arc.to, next));
            }
        }
        best
    }

    // Attribue la coupure si la fermeture d’un seul contact permet d’atteindre la cible.
    fn open_contact_to(
        &self,
        visited: &[Option<Reach>],
        target: usize,
    ) -> Option<&super::OpenContact> {
        if self.interruptions.is_empty() || self.signals[target].conflict {
            return None;
        }
        let mut reverse = vec![Vec::new(); self.arcs.len()];
        for (index, arcs) in self.arcs.iter().enumerate() {
            if !self.signals[index].conflict {
                for arc in arcs
                    .iter()
                    .filter(|arc| arc.confirmed() && !self.signals[arc.to].conflict)
                {
                    reverse[arc.to].push(index);
                }
            }
        }
        let mut reaches_target = vec![false; self.arcs.len()];
        let mut pending = vec![target];
        while let Some(at) = pending.pop() {
            if !std::mem::replace(&mut reaches_target[at], true) {
                pending.extend(&reverse[at]);
            }
        }
        let confirmed =
            |index: usize| visited[index].is_some_and(|path| path.quality == Quality::Confirmed);
        let mut candidates = self.interruptions.iter().filter(|contact| {
            let (a, b) = (contact.from, contact.to);
            confirmed(a) && reaches_target[b]
                || contact.kind == Interruption::Normalization && confirmed(b) && reaches_target[a]
        });
        let contact = candidates.next()?;
        candidates.next().is_none().then_some(contact)
    }
}
