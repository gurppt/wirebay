use super::{Cable, Definition, Document, End, NormalMode, PatchLabelOverride, Role};
use crate::instance::{BayWiring, Instance, Instrument, UnitId, UnitKind};
use std::collections::BTreeSet;

pub struct RemovedUnit {
    id: UnitId,
    instance: Instance,
    cables: Vec<(u32, Cable)>,
    modes: Vec<(usize, NormalMode)>,
    labels: Vec<(End, PatchLabelOverride)>,
}

impl RemovedUnit {
    pub fn cables(&self) -> impl Iterator<Item = &Cable> {
        self.cables.iter().map(|(_, cable)| cable)
    }
}

impl Definition {
    pub(super) fn trs_patchbay(name: &str, pairs: usize) -> Self {
        let mut definition = Self::new("Patchbay TRS");
        definition.name = name.into();
        for face in ["rear", "front"] {
            for (row, letter) in [("top", "T"), ("bottom", "B")] {
                for n in 1..=pairs {
                    definition.socket(
                        format!("{face}-{row}-{n}"),
                        format!("{letter}{n:02}"),
                        "TRS",
                        Role::Passive,
                    );
                }
            }
        }
        definition
    }
    pub(super) fn patchbay(name: &str, points: usize, wiring: BayWiring) -> Self {
        if wiring.switched() {
            let mut definition = Self::trs_patchbay(name, points);
            if wiring == BayWiring::Px2000 {
                for socket in &mut definition.sockets {
                    socket.connector = "TS".into();
                }
            }
            return definition;
        }
        let mut definition = Self::new("Patchbay XLR");
        definition.name = name.into();
        for (face, connector) in [("rear", "XLRM"), ("front", "XLRF")] {
            for n in 1..=points {
                definition.socket(
                    format!("{face}-top-{n}"),
                    format!("T{n:02}"),
                    connector,
                    Role::Passive,
                );
            }
        }
        definition
    }
}

impl Document {
    pub fn instrument(&self, id: UnitId) -> Option<Instrument> {
        match self.instance(id)?.kind {
            UnitKind::Source { instrument, .. } => Some(instrument),
            _ => None,
        }
    }

    pub fn front_source(&self, id: UnitId) -> bool {
        self.instance(id)
            .is_some_and(|instance| matches!(instance.kind, UnitKind::Source { front: true, .. }))
    }

    pub fn has_front_block(&self, id: UnitId) -> bool {
        self.device(id).is_some_and(|definition| {
            definition
                .sockets
                .iter()
                .any(|socket| socket.id.starts_with("front-"))
        })
    }

    pub fn install_source(
        &mut self,
        instrument: Instrument,
        name: String,
        front: bool,
    ) -> Result<UnitId, String> {
        self.validate_name(&name, None)?;
        let alias = self.next_hardware_alias()?;
        let mut definition = Definition::new(instrument.label());
        definition.add_series(
            "OUT",
            instrument.channels(),
            Role::Output,
            instrument.connector(),
        )?;
        if front {
            for socket in &mut definition.sockets {
                socket.id.insert_str(0, "front-");
            }
        }
        self.add_instance(Instance {
            alias,
            name,
            kind: UnitKind::Source { front, instrument },
            definition,
            library_key: String::new(),
        })
    }
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn units(&self) -> impl DoubleEndedIterator<Item = UnitId> + '_ {
        self.instances.keys().copied()
    }

    pub fn count(&self) -> usize {
        self.instances.len()
    }

    pub fn instance(&self, id: UnitId) -> Option<&Instance> {
        self.instances.get(&id)
    }

    pub fn device(&self, id: UnitId) -> Option<&Definition> {
        Some(&self.instance(id)?.definition)
    }

    pub fn alias(&self, id: UnitId) -> &str {
        self.instance(id).map_or("?", |instance| &instance.alias)
    }

    pub fn name(&self, id: UnitId) -> &str {
        self.instance(id)
            .map_or("Appareil absent", |instance| &instance.name)
    }

    pub fn find_alias(&self, alias: &str) -> Option<UnitId> {
        self.units()
            .find(|&id| self.alias(id).eq_ignore_ascii_case(alias))
    }

    pub fn patch_pairs(&self, id: UnitId) -> usize {
        match self.instance(id).map(|instance| instance.kind) {
            Some(UnitKind::Patchbay { pairs, .. }) => pairs,
            _ => 0,
        }
    }

    pub fn bay_wiring(&self, id: UnitId) -> Option<BayWiring> {
        match self.instance(id)?.kind {
            UnitKind::Patchbay { wiring, .. } => Some(wiring),
            _ => None,
        }
    }

    pub fn has_normalisation(&self, id: UnitId) -> bool {
        self.bay_wiring(id).is_some_and(|wiring| wiring.switched())
    }

    pub fn is_bay(&self, id: UnitId) -> bool {
        self.patch_pairs(id) > 0
    }

    pub(super) fn validate_name(&self, name: &str, except: Option<UnitId>) -> Result<(), String> {
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err("Nom d'appareil vide ou non affichable".into());
        }
        if self.units().any(|id| {
            Some(id) != except
                && (self.name(id).eq_ignore_ascii_case(name)
                    || self.alias(id).eq_ignore_ascii_case(name))
        }) {
            return Err("Ce nom est deja utilise dans le parc".into());
        }
        Ok(())
    }

    pub fn rename(&mut self, id: UnitId, name: &str) -> Result<(), String> {
        let name = name.trim();
        self.validate_name(name, Some(id))?;
        self.instances.get_mut(&id).ok_or("Appareil absent")?.name = name.into();
        Ok(())
    }

    pub(super) fn add_instance(&mut self, instance: Instance) -> Result<UnitId, String> {
        let serial = self.next_unit.checked_add(1).ok_or("Trop d'appareils")?;
        let id = UnitId(serial);
        self.instances.insert(id, instance);
        self.next_unit = serial;
        Ok(id)
    }

    fn next_hardware_alias(&self) -> Result<String, String> {
        let mut number = self.next_unit;
        loop {
            number = number.checked_add(1).ok_or("Trop d'appareils")?;
            let alias = format!("M-{number:02}");
            if self.validate_bay_alias(None, &alias).is_ok()
                && self.validate_name(&alias, None).is_ok()
            {
                return Ok(alias);
            }
        }
    }

    pub fn install(
        &mut self,
        library_key: &str,
        name: String,
        definition: Definition,
    ) -> Result<UnitId, String> {
        let name = name.trim();
        self.validate_name(name, None)?;
        definition.validate()?;
        let alias = self.next_hardware_alias()?;
        self.add_instance(Instance {
            alias,
            name: name.into(),
            kind: UnitKind::Hardware,
            definition,
            library_key: library_key.into(),
        })
    }

    pub fn install_patchbay(&mut self, pairs: usize) -> Result<UnitId, String> {
        if !(1..=256).contains(&pairs) {
            return Err("Choisir de 1 à 256 paires".into());
        }
        let (_, alias) = self.next_bay_alias()?;
        self.install_bay_config(super::bay::BayConfig::new(alias, pairs))
    }

    pub fn apply_definition(&mut self, id: UnitId, definition: Definition) -> Result<(), String> {
        if self.is_bay(id) || self.instrument(id).is_some() {
            return Err("Définition de patchbay ou de source réservée".into());
        }
        let current = self.device(id).ok_or("Appareil absent")?;
        definition.validate()?;
        for end in self
            .cables
            .values()
            .flat_map(Cable::ends)
            .filter(|end| end.unit == id)
        {
            let old = current
                .sockets
                .iter()
                .find(|socket| socket.id == end.socket)
                .ok_or("Prise cablee absente")?;
            if !definition
                .sockets
                .iter()
                .any(|s| s.id == old.id && s.role == old.role && s.connector == old.connector)
            {
                return Err(format!("Prise cablee a conserver : {}", old.label));
            }
        }
        self.instances.get_mut(&id).unwrap().definition = definition;
        Ok(())
    }

    pub fn remove_unit(&mut self, id: UnitId) -> Option<RemovedUnit> {
        let instance = self.instances.remove(&id)?;
        let cable_ids: Vec<_> = self
            .cables
            .iter()
            .filter(|(_, cable)| cable.ends().any(|end| end.unit == id))
            .map(|(&id, _)| id)
            .collect();
        let cables = cable_ids
            .into_iter()
            .map(|id| (id, self.cables.remove(&id).unwrap()))
            .collect();
        let mut modes = Vec::new();
        self.normal_modes.retain(|&(unit, pair), mode| {
            if unit == id {
                modes.push((pair, *mode));
            }
            unit != id
        });
        let mut labels = Vec::new();
        self.patch_label_overrides.retain(|end, label| {
            if end.unit == id {
                labels.push((end.clone(), label.clone()));
            }
            end.unit != id
        });
        Some(RemovedUnit {
            id,
            instance,
            cables,
            modes,
            labels,
        })
    }

    /// Validate the complete batch before removing anything. Undo restores it in reverse.
    pub fn remove_units(&mut self, units: &[UnitId]) -> Result<Vec<RemovedUnit>, &'static str> {
        let mut unique = BTreeSet::new();
        if units.is_empty()
            || units
                .iter()
                .any(|&unit| self.instance(unit).is_none() || !unique.insert(unit))
        {
            return Err("Sélection d’appareils absente ou répétée");
        }
        Ok(units
            .iter()
            .map(|&unit| self.remove_unit(unit).expect("validated batch"))
            .collect())
    }

    pub fn restore_unit(&mut self, value: RemovedUnit) -> Result<UnitId, Box<RemovedUnit>> {
        if self.instance(value.id).is_some()
            || self.find_alias(&value.instance.alias).is_some()
            || self.validate_name(&value.instance.name, None).is_err()
            || value.cables.iter().any(|(id, cable)| {
                self.cables.contains_key(id)
                    || cable.ends().any(|end| {
                        end.unit != value.id && (self.socket(end).is_none() || self.occupied(end))
                    })
            })
        {
            return Err(Box::new(value));
        }
        self.next_unit = self.next_unit.max(value.id.0);
        if let Some(last) = value.cables.iter().map(|(id, _)| *id).max() {
            self.next = self.next.max(last);
        }
        self.instances.insert(value.id, value.instance);
        self.cables.extend(value.cables);
        self.normal_modes.extend(
            value
                .modes
                .into_iter()
                .map(|(pair, mode)| ((value.id, pair), mode)),
        );
        self.patch_label_overrides.extend(value.labels);
        Ok(value.id)
    }

    /// Restore a batch in dependency order. A conflict hands the original batch back for retry.
    pub fn restore_units(
        &mut self,
        values: Vec<RemovedUnit>,
    ) -> Result<Vec<UnitId>, Vec<RemovedUnit>> {
        let counters = (self.next_unit, self.next);
        let mut values = values.into_iter();
        let mut restored = Vec::with_capacity(values.len());
        while let Some(value) = values.next() {
            match self.restore_unit(value) {
                Ok(unit) => restored.push(unit),
                Err(value) => {
                    // Remove in reverse, so each shared cable returns to its original record.
                    let mut retry: Vec<_> = restored
                        .into_iter()
                        .rev()
                        .map(|unit| self.remove_unit(unit).expect("unit just restored"))
                        .collect();
                    retry.reverse();
                    retry.push(*value);
                    retry.extend(values);
                    (self.next_unit, self.next) = counters;
                    return Err(retry);
                }
            }
        }
        Ok(restored)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::PatchColor;

    #[test]
    fn restoration_conflict_rolls_back_an_already_restored_unit() {
        let mut doc = Document::empty();
        let [a, b, c, d] = std::array::from_fn(|_| doc.install_patchbay(4).unwrap());
        let a_out = End::new(a, "rear-top-1");
        let b_in = End::new(b, "rear-bottom-1");
        let c_in = End::new(c, "rear-bottom-1");
        let shared = doc.connect(a_out.clone(), b_in).unwrap();
        let outer = doc
            .connect(End::new(a, "rear-top-2"), c_in.clone())
            .unwrap();
        let first = doc.remove_unit(a).unwrap();
        let second = doc.remove_unit(b).unwrap();
        let conflict = doc.connect(End::new(d, "rear-top-1"), c_in).unwrap();
        let Err(retry) = doc.restore_units(vec![second, first]) else {
            panic!("a conflicting cable must prevent restoration");
        };
        assert_eq!(doc.units().collect::<Vec<_>>(), vec![c, d]);
        assert_eq!(
            doc.cables.keys().copied().collect::<Vec<_>>(),
            vec![conflict]
        );
        doc.cables.remove(&conflict);
        assert_eq!(doc.restore_units(retry).ok(), Some(vec![b, a]));
        assert_eq!(doc.units().collect::<Vec<_>>(), vec![a, b, c, d]);
        assert_eq!(
            doc.cables.keys().copied().collect::<Vec<_>>(),
            vec![shared, outer]
        );
        assert_eq!(doc.attached(&a_out), Some(shared));
    }

    #[test]
    fn empty_document_accepts_independent_hardware_and_variable_bays() {
        let mut doc = Document::empty();
        assert!(doc.units().next().is_none());
        assert!(doc.device(UnitId(1)).is_none());
        assert!(doc.rename(UnitId(1), "Absent").is_err());
        assert!(doc
            .apply_definition(UnitId(1), Definition::new("Absent"))
            .is_err());
        assert!(!doc.set_normal_mode(UnitId(1), 1, Some(NormalMode::Thru)));
        assert!(doc.install_patchbay(0).is_err());
        let a = doc.install_patchbay(32).unwrap();
        let b = doc.install_patchbay(2).unwrap();
        let source = End::new(a, "rear-top-32");
        let target = End::new(b, "rear-bottom-2");
        assert_eq!(
            doc.resolve_patch_address("PB01T32", false),
            Ok(source.clone())
        );
        assert!(doc.resolve_patch_address("PB02T03", false).is_err());
        assert_eq!(doc.device(a).unwrap().sockets.len(), 128);
        assert_eq!(doc.device(b).unwrap().sockets.len(), 8);
        let ids = doc
            .connect_range(std::slice::from_ref(&source), &target, false)
            .unwrap();
        assert!(doc.set_normal_mode(a, 32, Some(NormalMode::Normal)));
        doc.rename(a, "Rack gauche").unwrap();
        assert_eq!(
            doc.resolve_patch_address("Rack gauche T32", false),
            Ok(source.clone())
        );
        assert_eq!(
            doc.resolve_patch_address("PB01T32", false),
            Ok(source.clone())
        );
        doc.patch_label_overrides.insert(
            source.clone(),
            PatchLabelOverride {
                label: "Retour gauche".into(),
                group: "Mix".into(),
                color: PatchColor::Blue,
            },
        );
        let previous = doc.remove_unit(a).unwrap();
        assert_eq!(doc.units().collect::<Vec<_>>(), [b]);
        assert!(!doc.occupied(&target));
        assert_eq!(doc.normal_mode(a, 32), None);
        assert!(doc.patch_label_overrides.is_empty());
        let next = doc.install_patchbay(12).unwrap();
        assert!(next.0 > b.0);
        assert_eq!(doc.alias(next), "PB03");
        assert!(matches!(doc.restore_unit(previous), Ok(id) if id == a));
        assert_eq!(doc.attached(&source), Some(ids[0]));
        assert_eq!(doc.normal_mode(a, 32), Some(NormalMode::Normal));
        assert_eq!(doc.patch_label(&source).unwrap().label, "Retour gauche");
    }

    #[test]
    fn a_range_cannot_plan_two_cords_through_the_same_jack() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(3).unwrap();
        let ports = [End::new(bay, "rear-top-1"), End::new(bay, "rear-top-2")];
        assert!(doc.connect_range(&ports, &ports[1], false).is_err());
        assert!(doc.cables.is_empty());
    }
}
