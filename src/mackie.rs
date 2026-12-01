//! Ordinary route choices of the original CR1604. See the manual references in docs/AUDIT.md.
use crate::{
    document::Definition,
    relations::{Behavior, Relation},
};

pub fn declare_routes(model: &mut Definition) {
    let mut add = |from: &str, to: &str, condition: &str| {
        model
            .add_relation(Relation {
                from: from.into(),
                to: to.into(),
                behavior: Behavior::Switch,
                enabled: false,
                condition: condition.into(),
            })
            .expect("Invalid manufacturer route");
    };
    for (group, count) in [("line", 16), ("mic", 6)] {
        for channel in 1..=count {
            let from = format!("{group}{channel}");
            for (to, setting) in [
                ("mainL", "MUTE/ALT relache, pan vers L, bus Main ouvert"),
                ("mainR", "MUTE/ALT relache, pan vers R, bus Main ouvert"),
                ("alt3", "MUTE/ALT enfonce, pan vers L"),
                ("alt4", "MUTE/ALT enfonce, pan vers R"),
            ] {
                add(&from, to, setting);
            }
        }
    }
    for n in 1..=4 {
        for (side, to) in [("L", "mainL"), ("R", "mainR")] {
            add(
                &format!("return{n}{side}"),
                to,
                "Retour stereo ouvert, Mono relache, balance et bus Main ouverts",
            );
        }
    }
}
