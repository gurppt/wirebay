//! Route choices of the original CR1604. See the manual references in docs/AUDIT.md.
use crate::{
    document::Definition,
    model_relation::{Behavior, InsertStage, Relation, SeriesInsert},
};

pub fn series_inserts() -> Vec<SeriesInsert> {
    // Manual pp. 13, 16 and block diagram. The channel tap is post-fader and post-EQ.
    (1..=8)
        .map(|channel| {
            let mut inputs = vec![format!("line{channel}")];
            if channel <= 6 {
                inputs.push(format!("mic{channel}"));
            }
            SeriesInsert {
                socket: format!("access{channel}"),
                stage: InsertStage::Channel { inputs },
            }
        })
        .chain(["L", "R"].map(|side| SeriesInsert {
            socket: format!("bus{side}"),
            stage: InsertStage::Bus {
                output: format!("main{side}"),
            },
        }))
        .collect()
}

pub fn declare_routes(model: &mut Definition) {
    model.series_inserts = series_inserts();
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
