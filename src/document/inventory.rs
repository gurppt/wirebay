//! Inventory of physical cords. Owned quantities include the installed stock.
use super::{Cable, DistributionPinout, Document, End, Plug};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableSpec {
    pub ends: CableEnds,
    pub length_mm: Option<u32>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum CableEnds {
    Pair(Plug, Plug),
    Insert {
        insert: Plug,
        send: Plug,
        ret: Plug,
    },
    Distribution {
        common: Plug,
        branches: [Plug; 2],
        pinout: DistributionPinout,
    },
    Multipair {
        a: Plug,
        b: Plug,
        lanes: u16,
    },
    MixedMultipair(Box<[(Plug, Plug, u16)]>),
}

impl From<&Cable> for CableSpec {
    fn from(cable: &Cable) -> Self {
        let a = cable.plug_a.plug;
        let b = cable.plug_b.plug;
        let ends = if let Some(y) = &cable.insert_y {
            CableEnds::Insert {
                insert: a,
                send: b,
                ret: y.return_plug.plug,
            }
        } else if let Some(y) = &cable.distribution_y {
            let mut branches = [b, y.plug.plug];
            branches.sort_unstable();
            CableEnds::Distribution {
                common: a,
                branches,
                pinout: y.pinout,
            }
        } else {
            CableEnds::Pair(a.min(b), a.max(b))
        };
        Self {
            ends,
            length_mm: cable.length_mm,
        }
    }
}

impl CableSpec {
    pub fn multipair(a: Plug, b: Plug, lanes: u16, length_mm: Option<u32>) -> Self {
        Self {
            ends: CableEnds::Multipair {
                a: a.min(b),
                b: a.max(b),
                lanes,
            },
            length_mm,
        }
    }

    pub(super) fn multipair_profile(
        plugs: impl Iterator<Item = (Plug, Plug)>,
        length_mm: Option<u32>,
    ) -> Self {
        let mut counts = BTreeMap::<_, u16>::new();
        for ends in plugs {
            *counts.entry(ends).or_default() += 1;
        }
        let profile: Vec<_> = counts.into_iter().map(|((a, b), n)| (a, b, n)).collect();
        if let [(a, b, n)] = profile.as_slice() {
            return Self::multipair(*a, *b, *n, length_mm);
        }
        let mirrored = Self::mirrored(&profile);
        Self {
            ends: CableEnds::MixedMultipair(profile.min(mirrored).into()),
            length_mm,
        }
    }

    fn mirrored(profile: &[(Plug, Plug, u16)]) -> Vec<(Plug, Plug, u16)> {
        let mut mirrored: Vec<_> = profile.iter().map(|&(a, b, n)| (b, a, n)).collect();
        mirrored.sort_unstable();
        mirrored
    }

    pub(super) fn valid(&self) -> bool {
        self.length_mm != Some(0)
            && match &self.ends {
                CableEnds::Pair(a, b) => a <= b,
                CableEnds::Insert { .. } => true,
                CableEnds::Distribution {
                    common,
                    branches,
                    pinout,
                } => {
                    branches[0] <= branches[1]
                        && (*pinout == DistributionPinout::Unknown
                            || [*common, branches[0], branches[1]]
                                .into_iter()
                                .all(Plug::balanced))
                }
                CableEnds::Multipair { a, b, lanes } => {
                    a <= b && *b != Plug::Unknown && (2..=256).contains(lanes)
                }
                CableEnds::MixedMultipair(profile) => {
                    (2..=25).contains(&profile.len())
                        && profile
                            .iter()
                            .all(|&(a, b, n)| a != Plug::Unknown && b != Plug::Unknown && n > 0)
                        && profile
                            .windows(2)
                            .all(|p| (p[0].0, p[0].1) < (p[1].0, p[1].1))
                        && (2..=256).contains(&profile.iter().map(|p| u32::from(p.2)).sum::<u32>())
                        && profile.as_ref() <= Self::mirrored(profile).as_slice()
                }
            }
    }

    pub fn label(&self) -> String {
        match &self.ends {
            CableEnds::Pair(a, b) => format!("{} / {}", a.short(), b.short()),
            CableEnds::Insert { insert, send, ret } => {
                format!("Y {} / {} + {}", insert.short(), send.short(), ret.short())
            }
            CableEnds::Distribution {
                common,
                branches,
                pinout,
            } => format!(
                "Y {} / {} + {} ({})",
                common.short(),
                branches[0].short(),
                branches[1].short(),
                if *pinout == DistributionPinout::BalancedMono {
                    "symétrique"
                } else {
                    "brochage inconnu"
                }
            ),
            CableEnds::Multipair { a, b, lanes } => {
                format!("{lanes} × {} / {}", a.short(), b.short())
            }
            CableEnds::MixedMultipair(profile) => profile
                .iter()
                .map(|(a, b, n)| format!("{n} × {} / {}", a.short(), b.short()))
                .collect::<Vec<_>>()
                .join(" + "),
        }
    }
}

impl Plug {
    pub fn short(self) -> &'static str {
        match self {
            Self::XlrMale => "XLR-M",
            Self::XlrFemale => "XLR-F",
            Self::Trs => "TRS",
            Self::Ts => "TS",
            Self::Rca => "RCA",
            Self::Unknown => "?",
        }
    }
}

#[derive(Default)]
pub struct Inventory {
    pub rows: BTreeMap<CableSpec, Quantities>,
    pub unavailable_presets: usize,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Quantities {
    pub rear: u32,
    pub front: u32,
    pub peak_front: u32,
    pub owned: u32,
}

impl Quantities {
    pub fn required(&self, cover_presets: bool) -> u32 {
        self.rear
            + if cover_presets {
                self.peak_front
            } else {
                self.front
            }
    }

    pub fn to_buy(&self, cover_presets: bool) -> u32 {
        self.required(cover_presets).saturating_sub(self.owned)
    }

    pub fn remaining(&self, cover_presets: bool) -> u32 {
        self.owned.saturating_sub(self.required(cover_presets))
    }
}

pub fn metres(mm: u32) -> String {
    format!("{} m", metres_value(mm))
}

pub fn metres_value(mm: u32) -> String {
    let fraction = mm % 1000;
    if fraction == 0 {
        (mm / 1000).to_string()
    } else {
        format!(
            "{},{:}",
            mm / 1000,
            format!("{fraction:03}").trim_end_matches('0')
        )
    }
}

/// A length typed in metres. Convert once, without a floating-point rounding step.
pub fn parse_metres(input: &str) -> Option<u32> {
    let input = input.trim();
    let (whole, fraction) = input.split_once([',', '.']).unwrap_or((input, ""));
    if !whole.bytes().all(|v| v.is_ascii_digit())
        || !fraction.bytes().all(|v| v.is_ascii_digit())
        || fraction.len() > 3
        || whole.is_empty() && fraction.is_empty()
    {
        return None;
    }
    let whole = if whole.is_empty() {
        0
    } else {
        whole.parse::<u32>().ok()?
    };
    let fraction_mm = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u32>().ok()? * 10u32.pow(3 - fraction.len() as u32)
    };
    whole
        .checked_mul(1000)?
        .checked_add(fraction_mm)
        .filter(|mm| *mm > 0)
}

impl Inventory {
    pub fn purchases_csv(&self, cover_presets: bool) -> String {
        let mut out = String::new();
        csv_row(
            &mut out,
            ["connectique", "longueur", "requis", "en_stock", "a_acheter"],
        );
        for (spec, q) in self
            .rows
            .iter()
            .filter(|(_, q)| q.to_buy(cover_presets) > 0)
        {
            csv_row(
                &mut out,
                [
                    &spec.label(),
                    &spec.length_mm.map_or_else(|| "À mesurer".into(), metres),
                    &q.required(cover_presets).to_string(),
                    &q.owned.to_string(),
                    &q.to_buy(cover_presets).to_string(),
                ],
            );
        }
        out
    }
}

impl Document {
    pub fn owned_stock(&self, spec: &CableSpec) -> u32 {
        self.stock.get(spec).copied().unwrap_or(0)
    }

    pub fn set_stock(&mut self, spec: CableSpec, owned: u32) -> Result<(), &'static str> {
        if !spec.valid() {
            return Err("Référence de stock invalide");
        }
        if owned == 0 {
            self.stock.remove(&spec);
        } else {
            self.stock.insert(spec, owned);
        }
        Ok(())
    }

    pub fn inventory(&self) -> Inventory {
        let mut inventory = Inventory::default();
        for (spec, &owned) in &self.stock {
            inventory.rows.entry(spec.clone()).or_default().owned = owned;
        }
        let members = self.multipair_members();
        for pair in self.multipairs.values() {
            inventory.rows.entry(pair.spec()).or_default().rear += 1;
        }
        for (&id, cable) in &self.cables {
            if members.contains_key(&id) {
                continue;
            }
            let item = inventory.rows.entry(CableSpec::from(cable)).or_default();
            if cable.is_front() {
                item.front += 1;
                item.peak_front = item.front;
            } else {
                item.rear += 1;
            }
        }
        for state in self.presets.values() {
            if state.check(self).is_err() {
                inventory.unavailable_presets += 1;
                continue;
            }
            let mut front = BTreeMap::<CableSpec, u32>::new();
            for cable in state.front_cords() {
                *front.entry(cable.into()).or_default() += 1;
            }
            for (spec, count) in front {
                let item = inventory.rows.entry(spec).or_default();
                item.peak_front = item.peak_front.max(count);
            }
        }
        inventory
    }

    pub fn cable_address(&self, end: &End) -> String {
        let label = self
            .socket(end)
            .map_or(end.socket.as_str(), |socket| &socket.label);
        format!("{} {label}", self.alias(end.unit))
    }

    pub fn cable_csv(&self) -> String {
        let members = self.multipair_members();
        let mut out = String::new();
        csv_row(
            &mut out,
            [
                "id",
                "face",
                "type",
                "depart",
                "fiche_depart",
                "arrivee",
                "fiche_arrivee",
                "branche_3_ou_retour",
                "fiche_branche_3_ou_retour",
                "longueur_mm",
                "quantite",
                "multipaire",
            ],
        );
        for (&id, cable) in &self.cables {
            let assembly = members
                .get(&id)
                .map_or_else(String::new, |id| format!("M{id:03}"));
            let (ret, ret_plug) = cable.third_end().map_or_else(
                || (String::new(), ""),
                |end| {
                    (
                        self.cable_address(end),
                        cable.termination_at(end).unwrap().plug.short(),
                    )
                },
            );
            csv_row(
                &mut out,
                [
                    &format!("C{id:03}"),
                    if cable.is_front() { "Front" } else { "Rear" },
                    if !assembly.is_empty() {
                        "voie_multipaire"
                    } else if cable.insert_y.is_some() {
                        "insert_y"
                    } else if let Some(y) = &cable.distribution_y {
                        match y.pinout {
                            DistributionPinout::BalancedMono => "distribution_y_symetrique",
                            DistributionPinout::Unknown => "distribution_y_brochage_inconnu",
                        }
                    } else {
                        "simple"
                    },
                    &self.cable_address(&cable.a),
                    cable.plug_a.plug.short(),
                    &self.cable_address(&cable.b),
                    cable.plug_b.plug.short(),
                    &ret,
                    ret_plug,
                    &if assembly.is_empty() {
                        cable.length_mm.map(|mm| mm.to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    },
                    if assembly.is_empty() { "1" } else { "0" },
                    &assembly,
                ],
            );
        }
        for (&id, pair) in &self.multipairs {
            csv_row(
                &mut out,
                [
                    &format!("M{id:03}"),
                    "Rear",
                    "multipaire",
                    &pair.name,
                    &pair.side_label(true),
                    &format!("{} voies", pair.lanes.len()),
                    &pair.side_label(false),
                    "",
                    "",
                    &pair.length_mm.map(|mm| mm.to_string()).unwrap_or_default(),
                    "1",
                    "",
                ],
            );
        }
        out
    }

    fn multipair_members(&self) -> BTreeMap<u32, u32> {
        self.multipairs
            .iter()
            .flat_map(|(&id, pair)| pair.member_ids().map(move |member| (member, id)))
            .collect()
    }

    pub fn save_cable_csv(&self, path: &Path, replace: bool) -> io::Result<()> {
        super::project::atomic_write(path, self.cable_csv().as_bytes(), replace)
    }
}

fn csv_row<const N: usize>(out: &mut String, fields: [&str; N]) {
    for (index, field) in fields.into_iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        if field.contains([',', '"', '\r', '\n']) {
            out.push('"');
            for ch in field.chars() {
                if ch == '"' {
                    out.push('"');
                }
                out.push(ch);
            }
            out.push('"');
        } else {
            out.push_str(field);
        }
    }
    out.push_str("\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{project::Project, reference_unit};

    #[test]
    fn exclusive_presets_and_persistent_stock_use_peak_front() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(6).unwrap();
        let wire = |doc: &mut Document, face, index| {
            doc.connect(
                End::new(bay, format!("{face}-top-{index}")),
                End::new(bay, format!("{face}-bottom-{index}")),
            )
            .unwrap()
        };
        let rear = wire(&mut doc, "rear", 1);
        let spec = CableSpec::from(&doc.cables[&rear]);
        wire(&mut doc, "front", 1);
        wire(&mut doc, "front", 2);
        let earlier = doc.capture_patch();
        doc.swap_preset("Mix".into(), Some(earlier.clone()));
        doc.swap_preset("Copie de mix".into(), Some(earlier));
        let current = wire(&mut doc, "front", 3);
        doc.cables.retain(|&id, _| id == current || id == rear);
        doc.set_stock(spec.clone(), 2).unwrap();

        let inventory = doc.inventory();
        let row = &inventory.rows[&spec];
        assert_eq!(
            (row.rear, row.front, row.peak_front, row.owned),
            (1, 1, 2, 2)
        );
        assert_eq!(
            (row.required(false), row.remaining(false), row.to_buy(false)),
            (2, 0, 0)
        );
        assert_eq!((row.required(true), row.to_buy(true)), (3, 1));
        assert!(spec.length_mm.is_none());

        doc.remove_unit(bay).unwrap();
        let project = Project {
            document: doc,
            sources: vec![],
            tests: vec![],
            layout: Default::default(),
        };
        let path = std::env::temp_dir().join(format!("wirebay-stock-{}.json", std::process::id()));
        project.save(&path, true).unwrap();
        let inventory = Project::load(&path).unwrap().document.inventory();
        std::fs::remove_file(path).unwrap();
        assert_eq!(inventory.unavailable_presets, 2);
        assert_eq!(inventory.rows[&spec].remaining(true), 2);
    }

    #[test]
    fn insert_is_one_physical_row_and_pair_order_is_irrelevant() {
        let mut doc = Document::dense_console();
        let bay = doc.install_patchbay(4).unwrap();
        let id = doc
            .connect_insert_y(
                End::new(reference_unit("CR1604"), "busL"),
                End::new(bay, "rear-top-2"),
                End::new(bay, "rear-bottom-2"),
            )
            .unwrap();
        let y = &doc.cables[&id];
        let spec = CableSpec::from(y);
        assert_eq!(
            spec.ends,
            CableEnds::Insert {
                insert: Plug::Trs,
                send: Plug::Ts,
                ret: Plug::Ts
            }
        );
        assert_eq!(doc.inventory().rows[&spec].rear, 1);
        let mut cable = y.clone();
        cable.insert_y = None;
        cable.plug_a.plug = Plug::XlrMale;
        cable.plug_b.plug = Plug::XlrFemale;
        let sku = CableSpec::from(&cable);
        std::mem::swap(&mut cable.plug_a, &mut cable.plug_b);
        assert_eq!(CableSpec::from(&cable), sku);
        assert_ne!(sku.ends, CableEnds::Pair(Plug::Trs, Plug::Trs));

        let csv = doc.cable_csv();
        let line = csv
            .lines()
            .find(|line| line.starts_with(&format!("C{id:03},")))
            .unwrap();
        assert!(line.contains(",Rear,insert_y,"));
        assert!(line.ends_with(",TS,,1,"));
        assert_eq!(csv.lines().count(), doc.cables.len() + 1);
        let mut escaped = String::new();
        csv_row(&mut escaped, ["Port \"1\", gauche", ""]);
        assert_eq!(escaped, "\"Port \"\"1\"\", gauche\",\r\n");
    }
}

#[test]
fn purchase_export_uses_exact_references_and_global_stock() {
    let a = CableSpec {
        ends: CableEnds::Pair(Plug::Trs, Plug::Trs),
        length_mm: Some(1500),
    };
    let b = CableSpec {
        length_mm: Some(3000),
        ..a.clone()
    };
    let c = CableSpec {
        length_mm: None,
        ..a.clone()
    };
    let inventory = Inventory {
        rows: [
            (
                a,
                Quantities {
                    rear: 1,
                    front: 2,
                    peak_front: 2,
                    owned: 1,
                },
            ),
            (
                b,
                Quantities {
                    rear: 1,
                    front: 0,
                    peak_front: 0,
                    owned: 1,
                },
            ),
            (
                c.clone(),
                Quantities {
                    rear: 1,
                    front: 0,
                    peak_front: 0,
                    owned: 2,
                },
            ),
        ]
        .into(),
        ..Inventory::default()
    };
    let csv = inventory.purchases_csv(false);
    assert_eq!(csv.lines().count(), 2);
    assert!(csv.contains("\"1,5 m\",3,1,2"));
    assert_eq!(inventory.rows[&c].remaining(false), 1);
}

#[test]
fn user_metres_roundtrip_without_rounding_or_locale_loss() {
    for value in [1, 120, 500, 1010, 1500, 6125, u32::MAX] {
        assert_eq!(parse_metres(&metres_value(value)), Some(value));
    }
    assert_eq!(parse_metres(" 1.5 "), Some(1500));
    assert_eq!(parse_metres(",25"), Some(250));
    for input in ["", "0", "-1", "1.2345", "1,23.5", "x", "4294968"] {
        assert_eq!(parse_metres(input), None);
    }
}
