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
