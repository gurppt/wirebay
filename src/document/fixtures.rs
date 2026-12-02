//! Built-in installations, reference definitions and explicitly marked stress connections.
use super::*;
impl Document {
    pub fn dense_console() -> Self {
        let mut doc = Self::demo();
        for (group, start) in [("Aux Return", 9), ("Mic", 19)] {
            let sockets: Vec<_> = doc
                .device("CR1604")
                .sockets
                .iter()
                .filter(|s| s.group == group)
                .map(|s| End::new("CR1604", &s.id))
                .collect();
            let ids = doc
                .connect_range(
                    &sockets,
                    &End::new("PB-01", format!("rear-bottom-{start}")),
                    true,
                )
                .expect("Invalid console stress fixture");
            for id in ids {
                doc.cables.get_mut(&id).unwrap().origin = Origin::Stress;
            }
        }
        doc
    }
    pub fn demo() -> Self {
        let mut doc = Self::studio();
        for row in include_str!("../../fixtures/demo.ports")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let values: Vec<_> = row.split('|').collect();
            let [unit, socket, side, num] = values[..] else {
                panic!("Invalid demo row")
            };
            let id = doc
                .connect(
                    End::new(unit, socket),
                    End::new("PB-01", format!("rear-{side}-{num}")),
                )
                .expect("Invalid demo connection");
            doc.cables.get_mut(&id).unwrap().origin = Origin::Demo;
        }
        doc
    }
    pub fn studio() -> Self {
        let mut definitions: BTreeMap<_, _> = HARDWARE
            .iter()
            .map(|&(id, name)| (id, Definition::new(name)))
            .collect();
        let mut pb = Definition::new("Samson S-Patch Plus");
        for face in ["rear", "front"] {
            for (side, letter) in [("top", "T"), ("bottom", "B")] {
                for n in 1..=PATCH_PAIRS {
                    pb.socket(
                        format!("{face}-{side}-{n}"),
                        format!("{letter}{n:02}"),
                        "TRS",
                        Role::Passive,
                    );
                }
            }
        }
        definitions.insert("samson", pb);
        let cr = definitions.get_mut("CR1604").unwrap();
        let mut links = Vec::new();
        for n in 1..=16 {
            cr.socket(
                format!("line{n}"),
                format!("LINE {n:02}"),
                if n <= 6 { "TRS" } else { "TS" },
                Role::Input,
            )
            .group = "Line".into();
            links.push((
                End::new("PB-03", format!("rear-bottom-{n}")),
                End::new("CR1604", format!("line{n}")),
            ));
        }
        for n in 1..=4 {
            for side in ["L", "R"] {
                cr.socket(
                    format!("return{n}{side}"),
                    format!("RET {n} {side}"),
                    "Jack 1/4",
                    Role::Input,
                )
                .group = "Aux Return".into();
            }
        }
        for n in 1..=6 {
            cr.socket(
                format!("mic{n}"),
                format!("MIC {n:02}"),
                "XLRF",
                Role::Input,
            )
            .group = "Mic".into();
        }
        for n in 1..=8 {
            // The rebuilt ODS names these CA1..CA8. Insertion depth and plugs are unknown.
            links.push((
                End::new("CR1604", format!("access{n}")),
                End::new("PB-03", format!("rear-top-{}", 16 + n)),
            ));
            cr.socket(
                format!("access{n}"),
                format!("ACCESS {n:02}"),
                "TRS",
                Role::Insert,
            )
            .group = "Channel Access".into();
        }
        for side in ["L", "R"] {
            cr.socket(
                format!("bus{side}"),
                format!("BUS INS {side}"),
                "TRS",
                Role::Insert,
            )
            .group = "Bus Insert".into();
        }
        for n in 1..=6 {
            cr.socket(format!("aux{n}"), format!("AUX {n}"), "TS", Role::Output)
                .group = "Aux Send".into();
        }
        for (id, label, kind, group) in [
            ("monitor", "MONITOR", "TS", "Monitor"),
            ("alt3", "ALT 3", "TS", "Alt"),
            ("alt4", "ALT 4", "TS", "Alt"),
            ("mainL", "MAIN L", "TRS", "Main"),
            ("mainR", "MAIN R", "TRS", "Main"),
            ("mono", "MAIN MONO", "TRS", "Main"),
            ("phones", "PHONES", "TRS", "Phones"),
        ] {
            cr.socket(id, label, kind, Role::Output).group = group.into();
        }
        crate::mackie::declare_routes(cr);
        for line in include_str!("../../fixtures/studio.ports")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let fields: Vec<_> = line.split('|').collect();
            let [unit, id, side, label, kind, point] = fields[..] else {
                panic!("Invalid fixture row {line}")
            };
            let phones = unit == "112MK2" && id == "in5";
            let kind = if kind.starts_with("RCA") {
                "RCA (genre a verifier)"
            } else {
                kind
            };
            let role = if side == "IN" && !phones {
                Role::Input
            } else {
                Role::Output
            };
            definitions.get_mut(unit).unwrap().socket(
                id,
                if phones {
                    String::from("PHONES ?")
                } else {
                    format!("{side} {label}")
                },
                kind,
                role,
            );
            if let Some((bay, number)) = point.split_once('.') {
                let n: usize = number.parse().unwrap();
                let unit_id = BAYS[bay[2..].parse::<usize>().unwrap() - 1];
                let row = if n <= 24 { "top" } else { "bottom" };
                links.push((
                    End::new(unit, id),
                    End::new(unit_id, format!("rear-{row}-{}", (n - 1) % 24 + 1)),
                ));
            }
        }
        let mut doc = Self {
            definitions,
            instances: Vec::new(),
            names: BTreeMap::new(),
            library_keys: BTreeMap::new(),
            overrides: BTreeMap::new(),
            cables: BTreeMap::new(),
            patch_label_overrides: BTreeMap::new(),
            normal_modes: BTreeMap::new(),
            next: 0,
        };
        for (a, b) in links {
            let id = doc.connect(a, b).expect("Invalid studio connection");
            doc.cables.get_mut(&id).unwrap().origin = Origin::Studio;
        }
        doc
    }
}
