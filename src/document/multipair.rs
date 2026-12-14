//! Analog fan-outs with a shared length and an explicit lane order.
use super::{inventory::CableSpec, Cable, Document, End, Plug};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Multipair {
    pub name: String,
    pub length_mm: Option<u32>,
    pub left: Plug,
    pub right: Plug,
    pub color: Option<usize>,
    pub lanes: Vec<Option<Lane>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lane {
    pub cable: u32,
    pub reversed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugs: Option<(Plug, Plug)>,
}

impl Multipair {
    pub fn connected_lanes<'a>(
        &'a self,
        doc: &'a Document,
    ) -> impl Iterator<Item = (Lane, &'a Cable)> {
        self.lanes
            .iter()
            .flatten()
            .filter_map(|&lane| Some((lane, doc.cables.get(&lane.cable)?)))
    }

    pub fn connected(&self, doc: &Document) -> usize {
        self.lanes
            .iter()
            .flatten()
            .filter(|lane| doc.cables.contains_key(&lane.cable))
            .count()
    }

    pub fn member_ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.lanes.iter().flatten().map(|lane| lane.cable)
    }

    pub fn spec(&self) -> CableSpec {
        if self.lanes.iter().flatten().all(|lane| lane.plugs.is_none()) {
            return CableSpec::multipair(
                self.left,
                self.right,
                self.lanes.len() as u16,
                self.length_mm,
            );
        }
        CableSpec::multipair_profile(
            self.lanes.iter().map(|lane| self.lane_plugs(*lane)),
            self.length_mm,
        )
    }

    pub fn lane_plugs(&self, lane: Option<Lane>) -> (Plug, Plug) {
        lane.and_then(|lane| lane.plugs)
            .unwrap_or((self.left, self.right))
    }

    pub fn side_label(&self, left: bool) -> String {
        let mut counts = BTreeMap::<_, u16>::new();
        for &lane in &self.lanes {
            let (a, b) = self.lane_plugs(lane);
            *counts.entry(if left { a } else { b }).or_default() += 1;
        }
        if counts.len() == 1 {
            return counts.keys().next().unwrap().short().into();
        }
        counts
            .into_iter()
            .map(|(plug, count)| format!("{count}×{}", plug.short()))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

impl Lane {
    pub fn ends(self, cable: &Cable) -> [&End; 2] {
        if self.reversed {
            [&cable.b, &cable.a]
        } else {
            [&cable.a, &cable.b]
        }
    }
}

impl Document {
    pub fn physical_cable_length(&self, id: u32) -> Option<u32> {
        self.multipair_for(id).map_or_else(
            || self.cables.get(&id).and_then(|cable| cable.length_mm),
            |(_, pair)| pair.length_mm,
        )
    }

    pub fn multipairs(&self) -> &BTreeMap<u32, Multipair> {
        &self.multipairs
    }

    pub fn multipair_for(&self, cable: u32) -> Option<(u32, &Multipair)> {
        self.multipairs
            .iter()
            .find(|(_, pair)| pair.member_ids().any(|id| id == cable))
            .map(|(&id, pair)| (id, pair))
    }

    pub fn propose_multipair(&self, ids: &BTreeSet<u32>) -> Result<Multipair, String> {
        if !(2..=256).contains(&ids.len()) {
            return Err("Sélectionner de 2 à 256 câbles arrière simples".into());
        }
        let first = self
            .cables
            .get(ids.first().unwrap())
            .ok_or("Câble absent")?;
        let plugs = (first.plug_a.plug, first.plug_b.plug);
        if matches!(plugs, (Plug::Unknown, _) | (_, Plug::Unknown)) {
            return Err("Renseigner les fiches avant d’assembler les voies".into());
        }
        let mut lanes = Vec::with_capacity(ids.len());
        let mut length = first.length_mm;
        for &id in ids {
            let cable = self.cables.get(&id).ok_or("Câble absent")?;
            if cable.is_front() || cable.third_end().is_some() || self.multipair_for(id).is_some() {
                return Err("Choisir des câbles arrière simples et libres".into());
            }
            let ordered = (cable.plug_a.plug, cable.plug_b.plug);
            if matches!(ordered, (Plug::Unknown, _) | (_, Plug::Unknown)) {
                return Err(format!("Fiche non renseignée / C{id:03}"));
            }
            let direct =
                u8::from(cable.a.unit == first.a.unit) + u8::from(cable.b.unit == first.b.unit);
            let reverse =
                u8::from(cable.b.unit == first.a.unit) + u8::from(cable.a.unit == first.b.unit);
            let reversed = if direct == reverse {
                ordered != plugs && (ordered.1, ordered.0) == plugs
            } else {
                reverse > direct
            };
            if length != cable.length_mm {
                length = None;
            }
            let oriented = if reversed {
                (ordered.1, ordered.0)
            } else {
                ordered
            };
            lanes.push(Some(Lane {
                cable: id,
                reversed,
                plugs: (oriented != plugs).then_some(oriented),
            }));
        }
        let (left, right) = plugs;
        Ok(Multipair {
            name: String::new(),
            left,
            right,
            lanes,
            length_mm: length,
            color: None,
        })
    }

    pub fn next_multipair(&self) -> Result<u32, String> {
        self.last_multipair
            .checked_add(1)
            .ok_or_else(|| "Identifiants multipaires épuisés".into())
    }

    // Undo restores saved reservations even when their cable is currently disconnected.
    pub fn swap_multipair(
        &mut self,
        id: u32,
        pair: Option<Multipair>,
    ) -> Result<Option<Multipair>, String> {
        let Some(pair) = pair else {
            return Ok(self.multipairs.remove(&id));
        };
        if id == 0 || (id > self.last_multipair && id != self.next_multipair()?) {
            return Err("Identifiant de multipaire invalide".into());
        }
        let mut taken: BTreeSet<_> = self
            .multipairs
            .iter()
            .filter(|(&other, _)| other != id)
            .flat_map(|(_, pair)| pair.member_ids())
            .collect();
        self.check_multipair(&pair, &mut taken)?;
        self.last_multipair = self.last_multipair.max(id);
        Ok(self.multipairs.insert(id, pair))
    }

    pub(super) fn check_multipair(
        &self,
        pair: &Multipair,
        taken: &mut BTreeSet<u32>,
    ) -> Result<(), String> {
        if pair.name.trim().is_empty()
            || pair.name.chars().count() > 48
            || pair.name.chars().any(char::is_control)
            || !(2..=256).contains(&pair.lanes.len())
            || pair.length_mm == Some(0)
            || pair.left == Plug::Unknown
            || pair.right == Plug::Unknown
            || pair
                .color
                .is_some_and(|color| color >= super::Cable::COLOR_COUNT)
        {
            return Err("Propriétés de multipaire invalides".into());
        }
        for lane in pair.lanes.iter().flatten() {
            if !(1..=self.next).contains(&lane.cable) || !taken.insert(lane.cable) {
                return Err(format!(
                    "Voie déjà affectée ou invalide / C{:03}",
                    lane.cable
                ));
            }
            let plugs = pair.lane_plugs(Some(*lane));
            if matches!(plugs, (Plug::Unknown, _) | (_, Plug::Unknown)) {
                return Err(format!("Fiche non renseignée / C{:03}", lane.cable));
            }
            if let Some(cable) = self.cables.get(&lane.cable) {
                let (a, b) = if lane.reversed {
                    (cable.plug_b.plug, cable.plug_a.plug)
                } else {
                    (cable.plug_a.plug, cable.plug_b.plug)
                };
                if cable.is_front() || cable.third_end().is_some() || (a, b) != plugs {
                    return Err(format!("Voie incompatible / C{:03}", lane.cable));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{inventory::CableEnds, project::Project, End};

    #[test]
    fn mixed_lane_references_survive_a_disconnection_and_a_project_round_trip() {
        use crate::document::{Definition, Role};

        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let mut fx = Definition::new("Entrées mixtes");
        fx.add_series("IN TRS", 1, Role::Input, "TRS").unwrap();
        fx.add_series("IN XLR", 1, Role::Input, "XLRF").unwrap();
        let fx = doc.install("mix", "Mix".into(), fx).unwrap();
        let trs = doc
            .connect(End::new(bay, "rear-top-1"), End::new(fx, "user-1"))
            .unwrap();
        let xlr = doc
            .connect(End::new(fx, "user-2"), End::new(bay, "rear-top-2"))
            .unwrap();
        let mut pair = doc.propose_multipair(&BTreeSet::from([trs, xlr])).unwrap();
        pair.name = "Rack FX".into();
        pair.lanes.resize(4, None);
        assert!(pair.lanes[1].unwrap().reversed);
        assert_eq!(pair.lane_plugs(pair.lanes[1]), (Plug::Trs, Plug::XlrMale));
        let spec = pair.spec();
        assert!(matches!(spec.ends, CableEnds::MixedMultipair(_)));
        let id = doc.next_multipair().unwrap();
        doc.swap_multipair(id, Some(pair.clone())).unwrap();
        doc.set_stock(spec.clone(), 1).unwrap();
        assert_eq!(doc.inventory().rows[&spec].to_buy(false), 0);
        let cable = doc.cables.remove(&xlr).unwrap();
        assert_eq!(doc.inventory().rows[&spec].required(false), 1);
        assert!(doc.cable_csv().contains("XLR-M"));

        let path = std::env::temp_dir().join(format!("wirebay-mixed-{}.json", std::process::id()));
        Project {
            document: doc,
            sources: vec![],
            tests: vec![],
            layout: Default::default(),
        }
        .save(&path, true)
        .unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["schema_version"], 6);
        let mut restored = Project::load(&path).unwrap().document;
        std::fs::remove_file(path).unwrap();
        assert_eq!(restored.multipairs()[&id], pair);
        assert_eq!(restored.owned_stock(&spec), 1);
        restored.cables.insert(xlr, cable);
        restored.swap_multipair(id, None).unwrap();
        assert_eq!(restored.cables.len(), 2);
        assert_eq!(restored.inventory().rows[&spec].remaining(false), 1);
    }

    #[test]
    fn assemblies_keep_lane_order_and_replace_members_in_inventory() {
        let mut doc = Document::empty();
        let left = doc.install_patchbay(4).unwrap();
        let right = doc.install_patchbay(4).unwrap();
        let a = doc
            .connect(
                End::new(left, "rear-top-1"),
                End::new(right, "rear-bottom-1"),
            )
            .unwrap();
        let b = doc
            .connect(
                End::new(right, "rear-bottom-2"),
                End::new(left, "rear-top-2"),
            )
            .unwrap();
        doc.cables.get_mut(&a).unwrap().length_mm = Some(120);
        doc.cables.get_mut(&b).unwrap().length_mm = Some(150);
        let ids = BTreeSet::from([a, b]);
        let original = doc.cables.clone();
        let mut pair = doc.propose_multipair(&ids).unwrap();
        assert_eq!(pair.length_mm, None);
        assert!(!pair.lanes[0].unwrap().reversed);
        assert!(pair.lanes[1].unwrap().reversed);
        pair.name = "Rack, bleu".into();
        pair.length_mm = Some(3000);
        pair.lanes.resize(4, None);
        pair.lanes.swap(0, 3);
        let spec = pair.spec();
        let id = doc.next_multipair().unwrap();
        assert!(doc
            .swap_multipair(id, Some(pair.clone()))
            .unwrap()
            .is_none());
        assert_eq!(doc.cables, original);
        assert!(doc.swap_multipair(id + 1, Some(pair.clone())).is_err());
        assert_eq!(doc.inventory().rows.len(), 1);
        assert_eq!(doc.inventory().rows[&spec].required(false), 1);
        assert!(matches!(spec.ends, CableEnds::Multipair { lanes: 4, .. }));
        let csv = doc.cable_csv();
        assert_eq!(
            csv.lines().filter(|line| line.ends_with(",0,M001")).count(),
            2
        );
        assert_eq!(
            csv.lines()
                .filter(|line| line.starts_with("M001,Rear,multipaire"))
                .count(),
            1
        );
        doc.set_stock(spec.clone(), 2).unwrap();

        let path = std::env::temp_dir().join(format!("wirebay-fanout-{}.json", std::process::id()));
        Project {
            document: doc,
            sources: vec![],
            tests: vec![],
            layout: Default::default(),
        }
        .save(&path, true)
        .unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["schema_version"], 5);
        let mut doc = Project::load(&path).unwrap().document;
        std::fs::remove_file(path).unwrap();
        assert_eq!(doc.multipairs()[&id], pair);
        assert_eq!(doc.inventory().rows[&spec].remaining(false), 1);
        let removed = doc.cables.remove(&a).unwrap();
        assert_eq!(doc.multipairs()[&id].connected(&doc), 1);
        doc.cables.insert(a, removed);
        assert_eq!(doc.multipairs()[&id].connected(&doc), 2);
        assert_eq!(doc.swap_multipair(id, None).unwrap(), Some(pair));
        assert_eq!(doc.cables, original);
    }
}

#[cfg(test)]
#[test]
fn one_physical_multipair_can_fan_out_to_four_modules() {
    use crate::document::{Definition, End, Role};
    let mut doc = Document::empty();
    let bay = doc.install_patchbay(8).unwrap();
    let mut ports = Definition::new("Effect");
    ports.add_series("IN", 1, Role::Input, "TRS").unwrap();
    let mut ids = BTreeSet::new();
    for i in 1..=4 {
        let unit = doc
            .install("effects", format!("FX {i}"), ports.clone())
            .unwrap();
        let a = End::new(bay, format!("rear-bottom-{i}"));
        let b = End::new(unit, "user-1");
        let (a, b) = if i % 2 == 0 { (b, a) } else { (a, b) };
        ids.insert(doc.connect(a, b).unwrap());
    }
    let mut pair = doc.propose_multipair(&ids).unwrap();
    assert_eq!(pair.member_ids().collect::<BTreeSet<_>>(), ids);
    assert_eq!(
        pair.lanes
            .iter()
            .flatten()
            .map(|lane| lane.reversed)
            .collect::<Vec<_>>(),
        [false, true, false, true]
    );
    pair.name = "Rack FX".into();
    let key = doc.next_multipair().unwrap();
    let spec = pair.spec();
    doc.swap_multipair(key, Some(pair)).unwrap();
    assert_eq!(doc.inventory().rows[&spec].required(false), 1);
    assert_eq!(doc.cables.len(), 4);
}
