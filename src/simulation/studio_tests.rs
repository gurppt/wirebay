use super::*;
use crate::{
    document::NormalMode,
    instance::Instrument,
    model_relation::{Behavior, Relation},
};

fn installed(doc: &mut Document, key: &str) -> UnitId {
    let model = Document::reference_hardware().remove(key).unwrap();
    doc.install(key, model.name.clone(), model).unwrap()
}

fn fed(sim: &Simulation, end: &End) -> bool {
    sim.contact(end, Contact::Jack)
        .is_some_and(|s| s.confirmed.contains(&0) && !s.conflict)
}

#[test]
fn samson_switch_contacts_in_both_directions() {
    for mode in [NormalMode::Normal, NormalMode::HalfNormal, NormalMode::Thru] {
        for (top_plug, bottom_plug) in [(false, false), (true, false), (false, true), (true, true)]
        {
            for driver_side in ["top", "bottom"] {
                let mut doc = Document::empty();
                let bay = doc.install_patchbay(3).unwrap();
                let source = doc
                    .install_source(Instrument::Synth, "Synth".into(), false)
                    .unwrap();
                let from = End::new(source, "user-1");
                assert!(doc.set_normal_mode(bay, 1, Some(mode)));
                let driver = End::new(bay, format!("rear-{driver_side}-1"));
                doc.connect(from.clone(), driver).unwrap();
                for (used, row, port) in [(top_plug, "top", 2), (bottom_plug, "bottom", 3)] {
                    if used {
                        doc.connect(
                            End::new(bay, format!("front-{row}-1")),
                            End::new(bay, format!("front-top-{port}")),
                        )
                        .unwrap();
                    }
                }
                let destination = if driver_side == "top" {
                    "bottom"
                } else {
                    "top"
                };
                let expected = match mode {
                    NormalMode::Normal => !top_plug && !bottom_plug,
                    NormalMode::HalfNormal => !bottom_plug,
                    NormalMode::Thru => false,
                    _ => unreachable!(),
                };
                let sim = simulate(&doc, &[Terminal::jack(from)]);
                assert_eq!(
                    fed(&sim, &End::new(bay, format!("rear-{destination}-1"))),
                    expected
                );
                assert!(fed(&sim, &End::new(bay, format!("front-{driver_side}-1"))));
            }
        }
    }
}

#[test]
fn drawmer_mackie_and_umc_are_reached_with_the_documented_patch() {
    let mut doc = Document::empty();
    let bay = doc.install_patchbay(8).unwrap();
    let synth = doc
        .install_source(Instrument::Synth, "Synth Front".into(), true)
        .unwrap();
    let drawmer = installed(&mut doc, "DL241");
    let mackie = installed(&mut doc, "CR1604");
    let umc = installed(&mut doc, "UMC1820");
    let mut definition = doc.device(drawmer).unwrap().clone();
    definition
        .add_relation(Relation {
            from: "in1".into(),
            to: "out1".into(),
            behavior: Behavior::Through,
            condition: String::new(),
            enabled: true,
        })
        .unwrap();
    doc.apply_definition(drawmer, definition).unwrap();
    let mut definition = doc.device(mackie).unwrap().clone();
    definition
        .relations
        .iter_mut()
        .find(|r| r.from == "line1" && r.to == "mainL")
        .unwrap()
        .enabled = true;
    doc.apply_definition(mackie, definition).unwrap();
    let generator = End::new(synth, "front-user-1");
    let port = |s| End::new(bay, s);
    let line = End::new(mackie, "line1");
    let dest = End::new(umc, "in3");
    let front = doc
        .connect(generator.clone(), port("front-bottom-1"))
        .unwrap();
    doc.connect(port("rear-bottom-1"), End::new(drawmer, "in1"))
        .unwrap();
    doc.connect(End::new(drawmer, "out1"), port("rear-top-2"))
        .unwrap();
    doc.connect(port("rear-bottom-2"), line.clone()).unwrap();
    doc.connect(End::new(mackie, "mainL"), port("rear-top-6"))
        .unwrap();
    let last = doc.connect(dest.clone(), port("rear-bottom-6")).unwrap();
    doc.set_normal_mode(bay, 6, Some(NormalMode::Normal));
    assert!(doc.cables[&front].is_front());
    for mode in [NormalMode::Normal, NormalMode::HalfNormal, NormalMode::Thru] {
        doc.set_normal_mode(bay, 2, Some(mode));
        for (plug_top, plug_bottom) in [(false, false), (true, false), (false, true), (true, true)]
        {
            let top = plug_top.then(|| {
                doc.connect(port("front-top-2"), port("front-top-4"))
                    .unwrap()
            });
            let bottom = plug_bottom.then(|| {
                doc.connect(port("front-bottom-2"), port("front-top-5"))
                    .unwrap()
            });
            let sim = simulate_with_flow(&doc, &[Terminal::jack(generator.clone())], true);
            let expected = mode != NormalMode::Thru
                && !plug_bottom
                && (!plug_top || mode == NormalMode::HalfNormal);
            assert_eq!(fed(&sim, &line), expected);
            assert_eq!(fed(&sim, &dest), expected);
            assert_eq!(sim.rear_flows_from_a(last), expected.then_some(false));
            assert_eq!(fed(&sim, &port("rear-top-4")), plug_top);
            for id in top.into_iter().chain(bottom) {
                doc.cables.remove(&id);
            }
        }
    }
}

#[test]
fn bottom_insertion_leaves_the_top_recorder_isolated() {
    let mut doc = Document::empty();
    let bay = doc.install_patchbay(4).unwrap();
    let synth = doc
        .install_source(Instrument::Synth, "Synth Front".into(), true)
        .unwrap();
    let mackie = installed(&mut doc, "CR1604");
    let umc = installed(&mut doc, "UMC1820");
    let source = End::new(synth, "front-user-1");
    let port = |s| End::new(bay, s);
    let input = End::new(umc, "in3");
    doc.connect(port("rear-top-3"), input.clone()).unwrap();
    doc.connect(port("rear-bottom-3"), End::new(mackie, "line3"))
        .unwrap();
    doc.connect(source.clone(), port("front-bottom-3")).unwrap();
    for mode in [NormalMode::Normal, NormalMode::HalfNormal, NormalMode::Thru] {
        doc.set_normal_mode(bay, 3, Some(mode));
        let sim = simulate(&doc, &[Terminal::jack(source.clone())]);
        assert!(!fed(&sim, &input));
        assert!(fed(&sim, &End::new(mackie, "line3")));
    }
}

#[test]
fn unknown_mode_never_confirms_a_path_except_the_occupied_bottom_open_contact() {
    let mut doc = Document::empty();
    let bay = doc.install_patchbay(2).unwrap();
    let driver = End::new(
        doc.install_source(Instrument::Synth, "Synth".into(), false)
            .unwrap(),
        "user-1",
    );
    doc.set_normal_mode(bay, 1, None);
    doc.connect(driver.clone(), End::new(bay, "rear-top-1"))
        .unwrap();
    let sources = [Terminal::jack(driver)];
    let rb = End::new(bay, "rear-bottom-1");
    assert_eq!(doc.normal_continuity(bay, 1), None);
    let unknown = simulate(&doc, &sources);
    let uncertain = unknown.contact(&rb, Contact::Jack).unwrap();
    assert!(uncertain.confirmed.is_empty());
    assert!(uncertain.possible.contains(&0));
    doc.connect(
        End::new(bay, "front-bottom-1"),
        End::new(bay, "front-bottom-2"),
    )
    .unwrap();
    assert_eq!(doc.normal_continuity(bay, 1), Some(false));
    assert!(!fed(&simulate(&doc, &sources), &rb));
    assert!(!fed(&simulate(&doc, &[]), &rb));
    assert_eq!(doc.normal_continuity(bay, 1), Some(false));
    assert_eq!(doc.normal_continuity(bay, 2), Some(false));
}

#[test]
fn distribution_y_is_one_passive_assembly_and_preserves_its_reference_on_repatch() {
    use crate::document::{inventory::CableEnds, project::Project, DistributionPinout, Plug};
    let mut doc = Document::empty();
    let mixer = installed(&mut doc, "CR1604");
    let drawmer = installed(&mut doc, "DL241");
    let bay = doc.install_patchbay(4).unwrap();
    let common = End::new(bay, "rear-top-1");
    let first = End::new(mixer, "mainL");
    let second = End::new(drawmer, "in1");
    let extra_driver = End::new(mixer, "mainR");
    assert!(doc
        .connect_distribution_y(
            [End::new(bay, "front-top-1"), first.clone(), second.clone()],
            DistributionPinout::BalancedMono,
        )
        .is_err());
    let y = doc
        .connect_distribution_y(
            [common.clone(), first.clone(), second.clone()],
            DistributionPinout::BalancedMono,
        )
        .unwrap();
    assert_eq!(y, 1);
    assert_eq!(doc.cables[&y].ends().count(), 3);
    let other = doc
        .connect(extra_driver.clone(), End::new(bay, "rear-bottom-1"))
        .unwrap();
    doc.set_normal_mode(bay, 1, Some(NormalMode::Normal));
    let one = [Terminal::jack(first.clone())];
    let one_sim = simulate_with_flow(&doc, &one, true);
    assert_eq!(one_sim.rear_branch_from_a(y, false), Some(false));
    assert_eq!(one_sim.rear_branch_from_a(y, true), Some(true));
    assert!(fed(&one_sim, &second));
    assert!(fed(&one_sim, &common));
    let duplicate = simulate(&doc, &[one[0].clone(), one[0].clone()]);
    assert_eq!(
        duplicate
            .contact(&second, Contact::Jack)
            .unwrap()
            .confirmed
            .len(),
        1
    );
    let two = [one[0].clone(), Terminal::jack(extra_driver)];
    let conflict = simulate(&doc, &two);
    assert!(conflict.contact(&second, Contact::Jack).unwrap().conflict);
    doc.cables.remove(&other);
    let destination = End::new(drawmer, "in2");
    assert_eq!(
        doc.repatch_ordered(&[(second, destination.clone())])
            .unwrap(),
        vec![y]
    );
    assert!(fed(&simulate(&doc, &one), &destination));
    let (reference, amounts) = doc.inventory().rows.into_iter().next().unwrap();
    assert_eq!(amounts.required(false), 1);
    assert!(matches!(
        reference.ends,
        CableEnds::Distribution {
            common: Plug::Trs,
            ..
        }
    ));
    let path =
        std::env::temp_dir().join(format!("wirebay-distribution-{}.json", std::process::id()));
    let project = Project {
        document: doc,
        sources: one.to_vec(),
        tests: Vec::new(),
        layout: Default::default(),
    };
    project.save(&path, true).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(data["schema_version"], 7);
    let read = Project::load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(read.document.cables[&y].third_end(), Some(&destination));
    assert!(fed(&simulate(&read.document, &one), &destination));
}

#[test]
fn unknown_y_pinout_marks_only_possible_signals() {
    use crate::document::DistributionPinout;
    let mut doc = Document::empty();
    let bay = doc.install_patchbay(2).unwrap();
    let source = End::new(
        doc.install_source(Instrument::Synth, "Synth".into(), false)
            .unwrap(),
        "user-1",
    );
    let first = End::new(bay, "rear-top-1");
    let second = End::new(bay, "rear-top-2");
    let id = doc
        .connect_distribution_y(
            [source.clone(), first.clone(), second.clone()],
            DistributionPinout::Unknown,
        )
        .unwrap();
    let result = simulate(&doc, &[Terminal::jack(source)]);
    assert!(result.unresolved_distributions.contains(&id));
    for end in [first, second] {
        let signal = result.contact(&end, Contact::Jack).unwrap();
        assert!(signal.confirmed.is_empty());
        assert!(signal.possible.contains(&0));
    }
}

#[test]
fn explicit_many_to_many_preserves_only_declared_routes_and_the_shared_mix() {
    use crate::document::{Definition, Role};
    let mut doc = Document::empty();
    let mut definition = Definition::new("Matrice de test");
    definition.add_series("IN", 3, Role::Input, "TRS").unwrap();
    definition
        .add_series("OUT", 3, Role::Output, "TRS")
        .unwrap();
    for (from, to, behavior) in [
        (1, 4, Behavior::Through),
        (1, 6, Behavior::Mix),
        (2, 5, Behavior::Through),
        (2, 6, Behavior::Mix),
    ] {
        definition
            .add_relation(Relation {
                from: format!("user-{from}"),
                to: format!("user-{to}"),
                behavior,
                condition: String::new(),
                enabled: true,
            })
            .unwrap();
    }
    let mixer = doc.install("test", "Matrice".into(), definition).unwrap();
    let mut sources = Vec::new();
    for i in 1..=3 {
        let id = doc
            .install_source(Instrument::Synth, format!("Synth {i}"), false)
            .unwrap();
        let end = End::new(id, "user-1");
        doc.connect(end.clone(), End::new(mixer, format!("user-{i}")))
            .unwrap();
        sources.push(Terminal::jack(end));
    }
    let signal = simulate(&doc, &sources);
    for (index, expected) in [(4, vec![0]), (5, vec![1]), (6, vec![0, 1])] {
        let state = signal
            .contact(&End::new(mixer, format!("user-{index}")), Contact::Jack)
            .unwrap();
        assert_eq!(
            state.confirmed.iter().copied().collect::<Vec<_>>(),
            expected
        );
        assert!(state.possible.iter().all(|id| *id != 2));
        assert!(!state.conflict);
    }
    assert!(signal.undefined_inputs.contains(&End::new(mixer, "user-3")));
}

#[test]
fn a_front_cord_restores_the_route_without_closing_the_normal_contact() {
    let mut doc = Document::empty();
    let bay = doc.install_patchbay(2).unwrap();
    let source = End::new(
        doc.install_source(Instrument::Synth, "Synth".into(), false)
            .unwrap(),
        "user-1",
    );
    let port = |s| End::new(bay, s);
    let out = port("rear-bottom-1");
    doc.connect(source.clone(), port("rear-top-1")).unwrap();
    for mode in [NormalMode::Normal, NormalMode::HalfNormal, NormalMode::Thru] {
        doc.set_normal_mode(bay, 1, Some(mode));
        let id = doc
            .connect(port("front-top-1"), port("front-bottom-1"))
            .unwrap();
        assert_eq!(doc.normal_continuity(bay, 1), Some(false));
        assert!(fed(
            &simulate(&doc, &[Terminal::jack(source.clone())]),
            &out
        ));
        assert!(!fed(&simulate(&doc, &[]), &out));
        doc.cables.remove(&id);
    }
}
