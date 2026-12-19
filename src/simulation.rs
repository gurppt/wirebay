//! Propagation topologique. Un réseau passif forme un nœud, un trajet interne une arête dirigée.
use crate::{
    document::{DistributionPinout, Document, End, Role},
    instance::UnitId,
    model_relation::{Behavior, InsertStage},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod flow;
mod path_tests;
#[cfg(test)]
mod studio_tests;
pub use path_tests::{Interruption, PathOutcome, PathResult, PathTest};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum Contact {
    Jack,
    Send,
    Return,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Terminal {
    pub end: End,
    pub contact: Contact,
}

impl Terminal {
    pub fn source_for(document: &Document, end: &End) -> Option<Self> {
        let contact = match document.socket(end)?.role {
            Role::Output => Contact::Jack,
            Role::Insert => {
                let cable = document.cables.get(&document.attached(end)?)?;
                if cable.a != *end || cable.insert_y.is_none() {
                    return None;
                }
                Contact::Send
            }
            _ => return None,
        };
        Some(Self {
            end: end.clone(),
            contact,
        })
    }

    pub fn jack(end: End) -> Self {
        Self {
            end,
            contact: Contact::Jack,
        }
    }

    fn patch(unit: UnitId, face: &str, row: &str, pair: usize) -> Self {
        Self::jack(End::new(unit, format!("{face}-{row}-{pair}")))
    }
}

#[derive(Default)]
pub struct Signal {
    /// Les entiers indexent la liste de sources passée au calcul.
    pub confirmed: BTreeSet<usize>,
    pub possible: BTreeSet<usize>,
    pub conflict: bool,
}

pub struct Simulation {
    terminals: BTreeMap<End, [Option<usize>; 3]>,
    signals: Vec<Signal>,
    arcs: Vec<Vec<Arc>>,
    interruptions: Vec<OpenContact>,
    locations: Vec<Option<End>>,
    active_sources: BTreeSet<Terminal>,
    front_flow: BTreeMap<u32, bool>,
    rear_flow: BTreeMap<(u32, bool), bool>,
    pub rejected_sources: Vec<usize>,
    pub unresolved_inserts: Vec<u32>,
    pub unresolved_distributions: Vec<u32>,
    pub undefined_inputs: Vec<End>,
    pub feedback: bool,
}

impl Simulation {
    pub fn is_active_source(&self, source: &Terminal) -> bool {
        self.active_sources.contains(source)
    }

    pub fn front_flows(&self) -> impl Iterator<Item = (u32, bool)> + '_ {
        self.front_flow.iter().map(|(&id, &from_a)| (id, from_a))
    }

    pub fn front_flows_from_a(&self, id: u32) -> Option<bool> {
        self.front_flow.get(&id).copied()
    }

    pub fn rear_flows_from_a(&self, id: u32) -> Option<bool> {
        self.rear_branch_from_a(id, false)
    }

    pub fn rear_branch_from_a(&self, id: u32, branch: bool) -> Option<bool> {
        self.rear_flow.get(&(id, branch)).copied()
    }

    fn network(&self, terminal: &Terminal) -> Option<usize> {
        self.terminals.get(&terminal.end)?[terminal.contact as usize]
    }

    pub fn at(&self, terminal: &Terminal) -> Option<&Signal> {
        self.contact(&terminal.end, terminal.contact)
    }

    pub fn contact(&self, end: &End, contact: Contact) -> Option<&Signal> {
        let net = self.terminals.get(end)?[contact as usize]?;
        Some(&self.signals[net])
    }

    pub fn contacts(&self, end: &End) -> impl Iterator<Item = &Signal> {
        self.terminals
            .get(end)
            .into_iter()
            .flatten()
            .flatten()
            .map(|&net| &self.signals[net])
    }
}

#[derive(Clone, Copy)]
struct Arc {
    to: usize,
    uncertain_at: Option<usize>,
}

impl Arc {
    fn confirmed(self) -> bool {
        self.uncertain_at.is_none()
    }
}

struct Route {
    input: usize,
    output: usize,
    mix: bool,
}

struct OpenContact {
    from: usize,
    to: usize,
    location: usize,
    kind: Interruption,
}

struct Topology {
    terminals: BTreeMap<Terminal, usize>,
    outlets: BTreeSet<usize>,
    links: Vec<usize>,
    passive_edges: Option<Vec<(usize, usize)>>,
    uncertain_routes: Vec<(usize, usize)>,
    interruptions: Vec<OpenContact>,
    routes: Vec<Route>,
    undefined_inputs: Vec<(usize, End)>,
    unresolved_inserts: Vec<u32>,
    unresolved_distributions: Vec<u32>,
}

impl Topology {
    fn terminal(&mut self, terminal: Terminal) -> usize {
        *self.terminals.entry(terminal).or_insert_with(|| {
            let id = self.links.len();
            self.links.push(id);
            id
        })
    }

    fn root(&self, mut id: usize) -> usize {
        while self.links[id] != id {
            id = self.links[id];
        }
        id
    }

    fn wire(&mut self, a: Terminal, b: Terminal) {
        let a = self.terminal(a);
        let b = self.terminal(b);
        if let Some(edges) = &mut self.passive_edges {
            edges.push((a, b));
        }
        let from = self.root(a);
        let to = self.root(b);
        self.links[from.max(to)] = from.min(to);
    }

    fn route(&mut self, input: usize, output: usize, mix: bool) {
        self.routes.push(Route { input, output, mix });
    }

    fn read_device(&mut self, doc: &Document, unit: UnitId) {
        let definition = doc.device(unit).unwrap();
        let jack = |socket: &str| Terminal::jack(End::new(unit, socket));
        let mut channel_stages = BTreeMap::new();
        let mut bus_stages = BTreeMap::new();
        for insert in &definition.series_inserts {
            let end = End::new(unit, &insert.socket);
            let send = self.terminal(Terminal {
                end: end.clone(),
                contact: Contact::Send,
            });
            let receive = self.terminal(Terminal {
                end: end.clone(),
                contact: Contact::Return,
            });
            match doc.attached(&end).map(|id| &doc.cables[&id]) {
                None => self.route(send, receive, false),
                Some(cable) if cable.insert_y.is_some() && cable.a == end => {
                    self.interruptions.push(OpenContact {
                        from: send,
                        to: receive,
                        location: receive,
                        kind: Interruption::Insert,
                    });
                }
                Some(_) => self.uncertain_routes.push((send, receive)),
            }
            match &insert.stage {
                InsertStage::Channel { inputs } => {
                    for input in inputs {
                        let point = self.terminal(jack(input));
                        self.route(point, send, false);
                        channel_stages.insert(input.as_str(), receive);
                    }
                }
                InsertStage::Bus { output } => {
                    let point = self.terminal(jack(output));
                    self.route(receive, point, false);
                    bus_stages.insert(output.as_str(), send);
                }
            }
        }

        let mut has_outputs = false;
        for socket in definition.sockets.iter().filter(|s| s.role == Role::Output) {
            let point = self.terminal(jack(&socket.id));
            self.outlets.insert(point);
            has_outputs = true;
        }
        for socket in &definition.sockets {
            if matches!(socket.role, Role::Insert | Role::Output) {
                continue;
            }
            let end = End::new(unit, &socket.id);
            let point = self.terminal(Terminal::jack(end.clone()));
            if socket.role == Role::Input
                && has_outputs
                && !definition
                    .relations
                    .iter()
                    .any(|route| route.from == socket.id)
            {
                self.undefined_inputs.push((point, end));
            }
        }
        // Line and Mic choices for the same channel converge at its Return terminal.
        let mut routes = BTreeMap::new();
        for relation in definition
            .relations
            .iter()
            .filter(|r| r.enabled && r.behavior != Behavior::Control)
        {
            let input = channel_stages
                .get(relation.from.as_str())
                .copied()
                .unwrap_or_else(|| self.terminal(jack(&relation.from)));
            let bus = bus_stages.get(relation.to.as_str()).copied();
            let output = bus.unwrap_or_else(|| self.terminal(jack(&relation.to)));
            let mix = bus.is_some() || relation.behavior == Behavior::Mix;
            routes
                .entry((input, output))
                .and_modify(|previous| *previous &= mix)
                .or_insert(mix);
        }
        self.routes
            .extend(
                routes
                    .into_iter()
                    .map(|((input, output), mix)| Route { input, output, mix }),
            );
    }

    fn read(doc: &Document, track_flow: bool) -> Self {
        let mut topo = Self {
            terminals: BTreeMap::new(),
            outlets: BTreeSet::new(),
            links: Vec::new(),
            passive_edges: track_flow.then(Vec::new),
            uncertain_routes: Vec::new(),
            interruptions: Vec::new(),
            routes: Vec::new(),
            undefined_inputs: Vec::new(),
            unresolved_inserts: Vec::new(),
            unresolved_distributions: Vec::new(),
        };
        let cabled = doc.cabled_ports();
        for unit in doc.units() {
            topo.read_device(doc, unit);
            for pair in 1..=doc.patch_pairs(unit) {
                let rear_top = Terminal::patch(unit, "rear", "top", pair);
                topo.wire(
                    rear_top.clone(),
                    Terminal::patch(unit, "front", "top", pair),
                );
                if !doc.has_normalisation(unit) {
                    continue;
                }
                let rear_bottom = Terminal::patch(unit, "rear", "bottom", pair);
                topo.wire(
                    rear_bottom.clone(),
                    Terminal::patch(unit, "front", "bottom", pair),
                );
                match cabled.normal_continuity(unit, pair) {
                    Some(true) => topo.wire(rear_top, rear_bottom),
                    mode => {
                        let front_bottom = Terminal::patch(unit, "front", "bottom", pair).end;
                        let top = topo.terminal(rear_top);
                        let bottom = topo.terminal(rear_bottom);
                        let bottom_occupied = cabled.occupied(&front_bottom);
                        if mode.is_none() {
                            topo.uncertain_routes.extend([(top, bottom), (bottom, top)]);
                        } else {
                            let (face, row) = if doc.normal_mode(unit, pair)
                                == Some(crate::document::NormalMode::RearSplit)
                            {
                                ("rear", "top")
                            } else if bottom_occupied {
                                ("front", "bottom")
                            } else {
                                ("front", "top")
                            };
                            let location = topo.terminal(Terminal::patch(unit, face, row, pair));
                            topo.interruptions.push(OpenContact {
                                from: top,
                                to: bottom,
                                location,
                                kind: Interruption::Normalization,
                            });
                        }
                    }
                }
            }
        }
        for (&id, cable) in &doc.cables {
            if let Some(insert) = &cable.insert_y {
                let send = Terminal {
                    end: cable.a.clone(),
                    contact: Contact::Send,
                };
                let receive = Terminal {
                    end: cable.a.clone(),
                    contact: Contact::Return,
                };
                let outlet = topo.terminal(send.clone());
                topo.outlets.insert(outlet);
                topo.wire(send, Terminal::jack(cable.b.clone()));
                topo.wire(receive, Terminal::jack(insert.return_end.clone()));
            } else if let Some(y) = &cable.distribution_y {
                let common = Terminal::jack(cable.a.clone());
                if y.pinout == DistributionPinout::BalancedMono {
                    for branch in [&cable.b, &y.branch] {
                        topo.wire(common.clone(), Terminal::jack(branch.clone()));
                    }
                } else {
                    topo.unresolved_distributions.push(id);
                    let common = topo.terminal(common);
                    for branch in [&cable.b, &y.branch] {
                        let branch = topo.terminal(Terminal::jack(branch.clone()));
                        topo.uncertain_routes
                            .extend([(common, branch), (branch, common)]);
                    }
                }
            } else if cable.ends().any(|end| {
                doc.socket(end)
                    .is_none_or(|socket| socket.role == Role::Insert)
            }) {
                topo.unresolved_inserts.push(id);
            } else {
                topo.wire(
                    Terminal::jack(cable.a.clone()),
                    Terminal::jack(cable.b.clone()),
                );
            }
        }
        topo
    }
}

pub fn simulate(doc: &Document, sources: &[Terminal]) -> Simulation {
    simulate_with_flow(doc, sources, false)
}

pub fn simulate_with_flow(doc: &Document, sources: &[Terminal], track_flow: bool) -> Simulation {
    let topo = Topology::read(doc, track_flow);
    let n = topo.links.len();
    let roots: Vec<_> = (0..n).map(|point| topo.root(point)).collect();
    let mut arcs = vec![Vec::new(); n];
    for route in &topo.routes {
        arcs[roots[route.input]].push(Arc {
            to: roots[route.output],
            uncertain_at: None,
        });
    }
    for &(input, output) in &topo.uncertain_routes {
        let (a, b) = (roots[input], roots[output]);
        if a != b {
            arcs[a].push(Arc {
                to: b,
                uncertain_at: Some(input),
            });
        }
    }

    let mut signals: Vec<Signal> = (0..n).map(|_| Signal::default()).collect();
    let mut rejected_sources = Vec::new();
    let mut active_sources = BTreeSet::new();
    let mut drivers = vec![BTreeSet::new(); n];
    for (id, terminal) in sources.iter().enumerate() {
        let Some(&outlet) = topo
            .terminals
            .get(terminal)
            .filter(|outlet| topo.outlets.contains(outlet))
        else {
            rejected_sources.push(id);
            continue;
        };
        let root = roots[outlet];
        if !active_sources.insert(terminal.clone()) {
            continue;
        }
        drivers[root].insert(outlet);
        let mut queue = VecDeque::from([(root, false)]);
        while let Some((at, uncertain)) = queue.pop_front() {
            let set = if uncertain {
                &mut signals[at].possible
            } else {
                &mut signals[at].confirmed
            };
            if set.insert(id) {
                queue.extend(
                    arcs[at]
                        .iter()
                        .map(|arc| (arc.to, uncertain || !arc.confirmed())),
                );
            }
        }
    }
    for signal in &mut signals {
        signal.possible.retain(|id| !signal.confirmed.contains(id));
    }

    let mut active_routes = vec![(0, true); n];
    for route in &topo.routes {
        if !signals[roots[route.input]].confirmed.is_empty() {
            drivers[roots[route.output]].insert(route.output);
            active_routes[route.output].0 += 1;
            active_routes[route.output].1 &= route.mix;
        }
    }
    let mut conflicts = VecDeque::new();
    for (point, &(count, mixes)) in active_routes.iter().enumerate() {
        if count > 1 && !mixes {
            conflicts.push_back(roots[point]);
        }
    }
    for (net, outputs) in drivers.iter().enumerate() {
        if outputs.len() > 1 {
            conflicts.push_back(net);
        }
    }
    while let Some(net) = conflicts.pop_front() {
        if !std::mem::replace(&mut signals[net].conflict, true) {
            conflicts.extend(
                arcs[net]
                    .iter()
                    .filter(|arc| arc.confirmed())
                    .map(|arc| arc.to),
            );
        }
    }

    let mut indegree = vec![0; n];
    let mut active = 0;
    for (net, _) in signals
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.confirmed.is_empty())
    {
        active += 1;
        for edge in arcs[net].iter().filter(|arc| arc.confirmed()) {
            indegree[edge.to] += 1;
        }
    }
    let mut free: Vec<_> = (0..n)
        .filter(|&net| indegree[net] == 0 && !signals[net].confirmed.is_empty())
        .collect();
    while let Some(net) = free.pop() {
        active -= 1;
        for edge in arcs[net].iter().filter(|arc| arc.confirmed()) {
            indegree[edge.to] -= 1;
            if indegree[edge.to] == 0 {
                free.push(edge.to);
            }
        }
    }
    let (front_flow, rear_flow) = topo
        .passive_edges
        .as_ref()
        .map_or_else(Default::default, |edges| {
            flow::cable_directions(doc, &topo.terminals, edges, &roots, &signals, &drivers)
        });
    let mut terminals = BTreeMap::<_, [Option<usize>; 3]>::new();
    let mut locations = vec![None; n];
    for (terminal, point) in topo.terminals {
        locations[point] = Some(terminal.end.clone());
        terminals.entry(terminal.end).or_default()[terminal.contact as usize] = Some(roots[point]);
    }
    Simulation {
        terminals,
        undefined_inputs: topo
            .undefined_inputs
            .into_iter()
            .filter(|(point, _)| !signals[roots[*point]].confirmed.is_empty())
            .map(|(_, end)| end)
            .collect(),
        signals,
        arcs,
        active_sources,
        front_flow,
        rear_flow,
        locations,
        interruptions: topo
            .interruptions
            .into_iter()
            .map(|contact| OpenContact {
                from: roots[contact.from],
                to: roots[contact.to],
                ..contact
            })
            .collect(),
        rejected_sources,
        unresolved_inserts: topo.unresolved_inserts,
        unresolved_distributions: topo.unresolved_distributions,
        feedback: active > 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        document::{Definition, NormalMode},
        model_relation::Relation,
    };

    fn endpoint(doc: &mut Document, name: &str, role: Role) -> End {
        let mut definition = Definition::new("Test");
        definition.add_series("Port", 1, role, "TRS").unwrap();
        let unit = doc.install("test", name.into(), definition).unwrap();
        End::new(unit, "user-1")
    }

    fn route(from: usize, to: usize, behavior: Behavior) -> Relation {
        Relation {
            from: format!("user-{from}"),
            to: format!("user-{to}"),
            behavior,
            condition: String::new(),
            enabled: true,
        }
    }

    fn console(doc: &mut Document, routes: &[(&str, &str)]) -> UnitId {
        let mut model = Document::reference_hardware().remove("CR1604").unwrap();
        for route in &mut model.relations {
            route.enabled = routes.contains(&(route.from.as_str(), route.to.as_str()));
        }
        doc.install("CR1604", "Console".into(), model).unwrap()
    }

    #[test]
    fn original_channel_send_precedes_routing_and_y_requires_a_return() {
        let mut doc = Document::empty();
        let cr = console(
            &mut doc,
            &[("line1", "mainL"), ("mic1", "mainL"), ("line1", "mainR")],
        );
        let source = endpoint(&mut doc, "Synth", Role::Output);
        doc.connect(source.clone(), End::new(cr, "line1")).unwrap();
        let source = Terminal::jack(source);
        let sources = std::slice::from_ref(&source);
        let at = |contact| Terminal {
            end: End::new(cr, "access1"),
            contact,
        };
        let main = Terminal::jack(End::new(cr, "mainL"));
        let test = PathTest {
            name: "Vers Main".into(),
            source: source.clone(),
            via: vec![at(Contact::Send)],
            destination: main.clone(),
        };
        let bypass = simulate(&doc, sources);
        assert_eq!(bypass.check_path(&test).outcome, PathOutcome::Reached);
        assert!(!bypass.at(&main).unwrap().conflict);

        let bay = doc.install_patchbay(2).unwrap();
        for pair in [1, 2] {
            doc.set_normal_mode(bay, pair, Some(NormalMode::Thru));
        }
        let send = Terminal::patch(bay, "rear", "top", 1);
        let ret = Terminal::patch(bay, "rear", "bottom", 2);
        let y = doc
            .connect_insert_y(at(Contact::Send).end, send.end.clone(), ret.end)
            .unwrap();
        let open = simulate(&doc, sources);
        assert!(open.at(&main).unwrap().confirmed.is_empty());
        assert_eq!(open.at(&send).unwrap().confirmed, BTreeSet::from([0]));
        assert!(open.at(&at(Contact::Return)).unwrap().confirmed.is_empty());
        let broken = open.check_path(&test);
        assert_eq!(broken.outcome, PathOutcome::Broken);
        assert_eq!(broken.interruption, Some(Interruption::Insert));
        assert_eq!(broken.location, at(Contact::Return).end);

        let jumper = doc
            .connect(
                Terminal::patch(bay, "front", "top", 1).end,
                Terminal::patch(bay, "front", "bottom", 2).end,
            )
            .unwrap();
        let closed = simulate(&doc, sources);
        assert_eq!(closed.check_path(&test).outcome, PathOutcome::Reached);
        assert_eq!(
            closed.at(&at(Contact::Return)).unwrap().confirmed,
            BTreeSet::from([0])
        );

        doc.cables.remove(&y);
        doc.cables.remove(&jumper);
        let simple = doc.connect(at(Contact::Send).end, send.end).unwrap();
        let unknown = simulate(&doc, sources);
        assert_eq!(unknown.unresolved_inserts, vec![simple]);
        assert_eq!(unknown.at(&main).unwrap().possible, BTreeSet::from([0]));
        assert!(unknown.at(&main).unwrap().confirmed.is_empty());
        assert_eq!(
            unknown.check_path(&test).outcome,
            PathOutcome::Indeterminate
        );
        assert_eq!(unknown.check_path(&test).location, at(Contact::Return).end);
    }

    #[test]
    fn original_bus_insert_uses_the_mixed_signal_and_leaves_the_other_bus_intact() {
        let mut doc = Document::empty();
        let cr = console(
            &mut doc,
            &[("line1", "mainL"), ("line9", "mainL"), ("line9", "mainR")],
        );
        let sources = [("Synth", "line1"), ("Drum", "line9")].map(|(name, input)| {
            let from = endpoint(&mut doc, name, Role::Output);
            doc.connect(from.clone(), End::new(cr, input)).unwrap();
            Terminal::jack(from)
        });
        let mut processor = Definition::new("Compresseur");
        processor.add_series("In", 1, Role::Input, "TS").unwrap();
        processor.add_series("Out", 1, Role::Output, "TS").unwrap();
        processor
            .add_relation(route(1, 2, Behavior::Through))
            .unwrap();
        let unit = doc
            .install("comp", "Compresseur".into(), processor.clone())
            .unwrap();
        let root = End::new(cr, "busL");
        let return_end = End::new(unit, "user-2");
        doc.connect_insert_y(root.clone(), End::new(unit, "user-1"), return_end.clone())
            .unwrap();
        let left = Terminal::jack(End::new(cr, "mainL"));
        let right = Terminal::jack(End::new(cr, "mainR"));
        let active = simulate(&doc, &sources);
        assert_eq!(
            active.contact(&root, Contact::Send).unwrap().confirmed,
            BTreeSet::from([0, 1])
        );
        assert_eq!(active.at(&left).unwrap().confirmed, BTreeSet::from([0, 1]));
        assert!(!active.at(&left).unwrap().conflict);
        assert_eq!(active.at(&right).unwrap().confirmed, BTreeSet::from([1]));

        processor.relations[0].enabled = false;
        doc.apply_definition(unit, processor).unwrap();
        let cut = simulate(&doc, &sources);
        assert!(cut.at(&left).unwrap().confirmed.is_empty());
        assert_eq!(cut.at(&right).unwrap().confirmed, BTreeSet::from([1]));
        let result = cut.check_path(&PathTest {
            name: "Master L".into(),
            source: sources[0].clone(),
            via: Vec::new(),
            destination: left,
        });
        assert_eq!(result.interruption, Some(Interruption::Insert));
        assert_eq!(result.location, root);
    }

    #[test]
    fn half_normal_taps_without_cutting_and_unknown_is_only_possible() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(2).unwrap();
        let source = endpoint(&mut doc, "Source", Role::Output);
        let destination = endpoint(&mut doc, "Destination", Role::Input);
        let probe = Terminal::patch(bay, "front", "bottom", 2);
        let top = Terminal::patch(bay, "front", "top", 1);
        doc.connect(source.clone(), Terminal::patch(bay, "rear", "top", 1).end)
            .unwrap();
        doc.connect(
            destination.clone(),
            Terminal::patch(bay, "rear", "bottom", 1).end,
        )
        .unwrap();
        doc.connect(top.end, probe.end.clone()).unwrap();

        let source = [Terminal::jack(source)];
        let dest = Terminal::jack(destination);
        let test = PathTest {
            name: "Prélèvement".into(),
            source: source[0].clone(),
            via: vec![probe.clone()],
            destination: dest.clone(),
        };
        assert_eq!(
            simulate(&doc, &[]).check_path(&test).outcome,
            PathOutcome::Inactive
        );
        let unknown = simulate(&doc, &source);
        assert_eq!(unknown.at(&dest).unwrap().possible, BTreeSet::from([0]));
        assert!(unknown.at(&dest).unwrap().confirmed.is_empty());
        assert_eq!(
            unknown.check_path(&test).outcome,
            PathOutcome::Indeterminate
        );
        doc.set_normal_mode(bay, 1, Some(NormalMode::HalfNormal));
        let half = simulate(&doc, &source);
        assert!(half.at(&dest).unwrap().confirmed.contains(&0));
        assert!(half.at(&probe).unwrap().confirmed.contains(&0));
        assert_eq!(half.check_path(&test).outcome, PathOutcome::Reached);
        doc.set_normal_mode(bay, 1, Some(NormalMode::Normal));
        let full = simulate(&doc, &source);
        assert!(full.at(&dest).unwrap().confirmed.is_empty());
        assert!(full.at(&dest).unwrap().possible.is_empty());
        assert!(full.at(&probe).unwrap().confirmed.contains(&0));
        let broken = full.check_path(&test);
        assert_eq!(broken.outcome, PathOutcome::Broken);
        assert_eq!(broken.interruption, Some(Interruption::Normalization));
        assert_eq!(broken.location, Terminal::patch(bay, "front", "top", 1).end);

        let bottom = Terminal::patch(bay, "front", "bottom", 1);
        let isolated = Terminal::patch(bay, "front", "top", 2);
        doc.connect(bottom.end, isolated.end).unwrap();
        doc.set_normal_mode(bay, 1, Some(NormalMode::HalfNormal));
        assert!(!simulate(&doc, &source)
            .at(&dest)
            .unwrap()
            .confirmed
            .contains(&0));
    }

    #[test]
    fn path_checks_require_waypoints_in_the_declared_order() {
        let mut doc = Document::empty();
        let source = endpoint(&mut doc, "Source", Role::Output);
        let destination = endpoint(&mut doc, "Destination", Role::Input);
        let mut definition = Definition::new("Processor");
        definition.add_series("In", 1, Role::Input, "TRS").unwrap();
        definition
            .add_series("Out", 1, Role::Output, "TRS")
            .unwrap();
        let unit = doc
            .install("processor", "Processor".into(), definition.clone())
            .unwrap();
        let input = Terminal::jack(End::new(unit, "user-1"));
        let output = Terminal::jack(End::new(unit, "user-2"));
        doc.connect(source.clone(), input.end.clone()).unwrap();
        doc.connect(output.end.clone(), destination.clone())
            .unwrap();
        let source = Terminal::jack(source);
        let mut test = PathTest {
            name: "Traitement".into(),
            source: source.clone(),
            via: vec![input.clone(), output.clone()],
            destination: Terminal::jack(destination),
        };
        let check = |doc: &Document, test: &PathTest| {
            simulate(doc, std::slice::from_ref(&source)).check_path(test)
        };
        let unknown = check(&doc, &test);
        assert_eq!(unknown.outcome, PathOutcome::Indeterminate);
        assert_eq!(unknown.location, input.end);
        definition
            .add_relation(route(1, 2, Behavior::Through))
            .unwrap();
        doc.apply_definition(unit, definition).unwrap();
        assert_eq!(check(&doc, &test).outcome, PathOutcome::Reached);
        test.via.reverse();
        let wrong_order = check(&doc, &test);
        assert_eq!(wrong_order.outcome, PathOutcome::Broken);
        assert_eq!(wrong_order.location, input.end);
        assert_eq!(wrong_order.interruption, None);
    }

    #[test]
    fn insert_y_uses_distinct_terminals_and_respects_the_declared_pass_through() {
        let mut doc = Document::empty();
        let insert = endpoint(&mut doc, "Insert", Role::Insert);
        let mut definition = Definition::new("Processor");
        definition.add_series("In", 1, Role::Input, "TS").unwrap();
        definition.add_series("Out", 1, Role::Output, "TS").unwrap();
        definition
            .add_relation(route(1, 2, Behavior::Through))
            .unwrap();
        let unit = doc
            .install("processor", "Processor".into(), definition.clone())
            .unwrap();
        let input = End::new(unit, "user-1");
        let output = End::new(unit, "user-2");
        doc.connect_insert_y(insert.clone(), input.clone(), output.clone())
            .unwrap();
        let send = Terminal {
            end: insert.clone(),
            contact: Contact::Send,
        };
        let return_contact = Terminal {
            end: insert,
            contact: Contact::Return,
        };
        let signal = simulate(&doc, std::slice::from_ref(&send));
        assert!(signal
            .at(&Terminal::jack(input))
            .unwrap()
            .confirmed
            .contains(&0));
        assert!(signal.at(&return_contact).unwrap().confirmed.contains(&0));
        assert!(!signal.feedback);

        definition.relations[0].enabled = false;
        doc.apply_definition(unit, definition).unwrap();
        let cut = simulate(&doc, &[send, return_contact.clone()]);
        assert!(cut.at(&return_contact).unwrap().confirmed.is_empty());
        assert_eq!(cut.rejected_sources, [1]);
    }

    #[test]
    fn declared_mix_combines_ids_and_two_active_outputs_conflict() {
        let mut doc = Document::empty();
        let a = endpoint(&mut doc, "A", Role::Output);
        let b = endpoint(&mut doc, "B", Role::Output);
        let mut mixer = Definition::new("Mixer");
        mixer.add_series("In", 2, Role::Input, "TRS").unwrap();
        mixer.add_series("Out", 1, Role::Output, "TRS").unwrap();
        mixer.add_relation(route(1, 3, Behavior::Mix)).unwrap();
        mixer.add_relation(route(2, 3, Behavior::Mix)).unwrap();
        let mixer_id = doc.install("mixer", "Mixer".into(), mixer.clone()).unwrap();
        doc.connect(a.clone(), End::new(mixer_id, "user-1"))
            .unwrap();
        doc.connect(b.clone(), End::new(mixer_id, "user-2"))
            .unwrap();
        let output = Terminal::jack(End::new(mixer_id, "user-3"));
        let sources = [Terminal::jack(a), Terminal::jack(b)];
        let mix = simulate(&doc, &sources);
        assert_eq!(mix.at(&output).unwrap().confirmed, BTreeSet::from([0, 1]));
        assert!(!mix.at(&output).unwrap().conflict);
        mixer.relations[0].behavior = Behavior::Through;
        doc.apply_definition(mixer_id, mixer).unwrap();
        assert!(simulate(&doc, &sources).at(&output).unwrap().conflict);

        let mut doc = Document::empty();
        let a = endpoint(&mut doc, "A", Role::Output);
        let b = endpoint(&mut doc, "B", Role::Output);
        let bay = doc.install_patchbay(1).unwrap();
        doc.connect(a.clone(), Terminal::patch(bay, "rear", "top", 1).end)
            .unwrap();
        doc.connect(b.clone(), Terminal::patch(bay, "rear", "bottom", 1).end)
            .unwrap();
        doc.set_normal_mode(bay, 1, Some(NormalMode::HalfNormal));
        let a = Terminal::jack(a);
        let conjoined = simulate(&doc, &[a.clone(), Terminal::jack(b)]);
        assert!(conjoined.at(&a).unwrap().conflict);
    }

    #[test]
    fn feedback_converges_on_the_same_source_identity() {
        let mut doc = Document::empty();
        let mut module = Definition::new("Module");
        module.add_series("In", 1, Role::Input, "TRS").unwrap();
        module.add_series("Out", 1, Role::Output, "TRS").unwrap();
        module.add_relation(route(1, 2, Behavior::Switch)).unwrap();
        let a = doc.install("module", "A".into(), module.clone()).unwrap();
        let b = doc.install("module", "B".into(), module).unwrap();
        let source = Terminal::jack(End::new(a, "user-2"));
        doc.connect(source.end.clone(), End::new(b, "user-1"))
            .unwrap();
        doc.connect(End::new(b, "user-2"), End::new(a, "user-1"))
            .unwrap();
        let simulated = simulate(&doc, std::slice::from_ref(&source));
        assert!(simulated.feedback);
        assert_eq!(
            simulated.at(&source).unwrap().confirmed,
            BTreeSet::from([0])
        );
    }
}
