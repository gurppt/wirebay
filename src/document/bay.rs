//! A patchbay edit preserves physical socket addresses on both faces.
use super::{Cable, Definition, Document, End, NormalMode, PatchLabelOverride};
use crate::instance::{BayWiring, UnitId, UnitKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BayConfig {
    pub name: String,
    pub alias: String,
    pub manufacturer: String,
    pub model: String,
    pub modes: Vec<Option<NormalMode>>,
    #[serde(default, skip_serializing_if = "BayWiring::legacy")]
    pub wiring: BayWiring,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model_id: String,
    pub labels: BTreeMap<String, PatchLabelOverride>,
}

pub fn pair_number(socket: &str) -> Option<usize> {
    let (row, number) = socket.rsplit_once('-')?;
    if !matches!(
        row,
        "front-top" | "front-bottom" | "rear-top" | "rear-bottom"
    ) {
        return None;
    }
    number.parse().ok()
}

impl BayConfig {
    pub fn new(name: String, pairs: usize) -> Self {
        Self {
            alias: name.clone(),
            name,
            manufacturer: String::new(),
            model: "Patchbay TRS".into(),
            modes: vec![None; pairs],
            wiring: BayWiring::SwitchedTrs,
            model_id: String::new(),
            labels: BTreeMap::new(),
        }
    }

    pub fn reference_models() -> impl Iterator<Item = Self> {
        use BayWiring::*;
        use NormalMode::*;
        [
            ("art_p16", "ART", "P16", XlrFeedthrough, 16, None),
            ("art_p48", "ART", "P48", NormalHalfTrs, 24, None),
            ("behringer_px2000", "Behringer", "PX2000", Px2000, 24, None),
            (
                "behringer_px3000",
                "Behringer",
                "PX3000",
                SwitchedTrs,
                24,
                None,
            ),
            (
                "signex_cpj48",
                "Signex",
                "Isopatch CPJ48J",
                SwitchedTrs,
                24,
                Some(Thru),
            ),
            (
                "neutrik_spp_l1_1",
                "Neutrik",
                "NYS-SPP-L1-1",
                NeutrikTrs,
                24,
                Some(HalfNormal),
            ),
            (
                "samson_s_patch_plus",
                "Samson",
                "S-Patch Plus",
                SwitchedTrs,
                24,
                None,
            ),
            ("dbx_pb48", "dbx", "PB48", HalfThruTrs, 24, Some(HalfNormal)),
            (
                "black_lion_pbr_trs3",
                "Black Lion Audio",
                "PBR TRS3",
                SwitchedTrs,
                24,
                None,
            ),
            (
                "black_lion_pbr_trs",
                "Black Lion Audio",
                "PBR TRS",
                NormalHalfTrs,
                24,
                None,
            ),
        ]
        .into_iter()
        .map(|(key, make, model, wiring, points, default)| {
            let mut config = Self::new(format!("{make} {model}"), points);
            config.alias = "PB01".into();
            config.model_id = key.into();
            config.manufacturer = make.into();
            config.model = model.into();
            config.wiring = wiring;
            config.modes.fill(default);
            config
        })
    }

    pub fn definition(&self) -> Definition {
        let mut def = Definition::patchbay(&self.model, self.modes.len(), self.wiring);
        def.manufacturer = self.manufacturer.clone();
        def
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(1..=256).contains(&self.modes.len()) {
            return Err("Choisir de 1 à 256 paires".into());
        }
        let text = |s: &str| s.chars().count() <= 80 && !s.chars().any(char::is_control);
        let alias = self.alias.trim();
        if alias.len() > 24
            || !alias
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !alias.bytes().any(|b| b.is_ascii_alphanumeric())
        {
            return Err("Alias technique : 1 à 24 lettres, chiffres et tirets".into());
        }
        if self.model.trim().is_empty()
            || !text(&self.manufacturer)
            || !text(&self.model)
            || !text(&self.name)
        {
            return Err("Nom, fabricant ou modèle invalide".into());
        }
        if self
            .modes
            .iter()
            .flatten()
            .any(|mode| !self.wiring.normal_modes().contains(mode))
        {
            return Err("Mode de normalisation indisponible sur ce modèle".into());
        }
        if !self.wiring.switched()
            && (self.modes.iter().any(Option::is_some)
                || self.labels.keys().any(|id| id.starts_with("rear-bottom-")))
        {
            return Err("Traversée XLR : une seule rangée et aucune normalisation".into());
        }
        if self.labels.iter().any(|(id, label)| {
            !id.starts_with("rear-")
                || !pair_number(id).is_some_and(|pair| {
                    (1..=self.modes.len()).contains(&pair)
                        && id
                            .rsplit_once('-')
                            .is_some_and(|(_, digits)| digits == pair.to_string())
                })
                || !text(&label.label)
                || !text(&label.group)
        }) {
            return Err("Étiquette ou groupe de patchbay invalide".into());
        }
        Ok(())
    }
}

impl Document {
    pub fn bay_config(&self, id: UnitId) -> Option<BayConfig> {
        let pairs = self.patch_pairs(id);
        if pairs == 0 {
            return None;
        }
        let device = self.device(id)?;
        Some(BayConfig {
            name: self.name(id).into(),
            alias: self.alias(id).into(),
            manufacturer: device.manufacturer.clone(),
            model: device.name.clone(),
            modes: (1..=pairs).map(|pair| self.normal_mode(id, pair)).collect(),
            wiring: self.bay_wiring(id)?,
            model_id: self.instance(id)?.library_key.clone(),
            labels: self
                .patch_label_overrides
                .iter()
                .filter(|(end, _)| end.unit == id)
                .map(|(end, label)| (end.socket.clone(), label.clone()))
                .collect(),
        })
    }

    pub fn next_bay_alias(&self) -> Result<(u32, String), String> {
        let mut number = self.next_bay;
        loop {
            number = number.checked_add(1).ok_or("Trop de patchbays")?;
            let alias = format!("PB{number:02}");
            if self.validate_bay_alias(None, &alias).is_ok()
                && self.validate_name(&alias, None).is_ok()
            {
                return Ok((number, alias));
            }
        }
    }

    pub(super) fn validate_bay_alias(&self, id: Option<UnitId>, alias: &str) -> Result<(), String> {
        let key = super::address::compact(alias);
        if self
            .units()
            .any(|unit| Some(unit) != id && super::address::compact(self.alias(unit)) == key)
        {
            return Err("Alias technique déjà utilisé".into());
        }
        Ok(())
    }

    pub fn install_bay_config(&mut self, config: BayConfig) -> Result<UnitId, String> {
        config.validate()?;
        self.validate_bay_alias(None, &config.alias)?;
        self.validate_name(config.name.trim(), None)?;
        let (number, _) = self.next_bay_alias()?;
        let id = self.add_instance(crate::instance::Instance {
            alias: config.alias.trim().to_ascii_uppercase(),
            name: config.name.trim().into(),
            kind: UnitKind::Patchbay {
                pairs: config.modes.len(),
                wiring: config.wiring,
            },
            definition: config.definition(),
            library_key: config.model_id.clone(),
        })?;
        self.next_bay = number;
        self.write_bay_labels(id, config);
        Ok(id)
    }

    pub fn validate_bay_edit(&self, id: UnitId, config: &BayConfig) -> Result<(), String> {
        config.validate()?;
        self.validate_name(config.name.trim(), Some(id))?;
        self.validate_bay_alias(Some(id), &config.alias)?;
        if self.bay_wiring(id) != Some(config.wiring) {
            return Err("Le type de traversée d’une patchbay installée est fixe".into());
        }
        let pairs = config.modes.len();
        let previous = self.patch_pairs(id);
        if pairs >= previous {
            return Ok(());
        }
        let removed = |end: &&End| {
            end.unit == id
                && pair_number(&end.socket)
                    .is_some_and(|pair| (pairs + 1..=previous).contains(&pair))
        };
        if let Some(end) = self.cables.values().flat_map(Cable::ends).find(removed) {
            return Err(format!(
                "Réduction impossible, prise câblée {}",
                self.cable_address(end)
            ));
        }
        for (name, preset) in &self.presets {
            if let Some(end) = preset.front_cords().flat_map(Cable::ends).find(removed) {
                return Err(format!(
                    "Prise {} utilisée dans le preset {name}",
                    self.cable_address(end)
                ));
            }
            if let Some(pair) = preset.mode_in(id, pairs + 1..=previous) {
                return Err(format!("Paire {pair:02} utilisée dans le preset {name}"));
            }
        }
        Ok(())
    }

    pub fn swap_bay_config(&mut self, id: UnitId, config: BayConfig) -> Result<BayConfig, String> {
        let previous = self.bay_config(id).ok_or("Patchbay absente")?;
        self.validate_bay_edit(id, &config)?;
        let device = self.instances.get_mut(&id).unwrap();
        let mut definition = config.definition();
        let sockets: BTreeMap<_, _> = device
            .definition
            .sockets
            .iter()
            .map(|socket| (socket.id.as_str(), socket))
            .collect();
        for socket in &mut definition.sockets {
            if let Some(old) = sockets.get(socket.id.as_str()) {
                socket.label.clone_from(&old.label);
                socket.group.clone_from(&old.group);
            }
        }
        device.definition = definition;
        device.name = config.name.trim().into();
        device.library_key.clone_from(&config.model_id);
        device.alias = config.alias.trim().to_ascii_uppercase();
        device.kind = UnitKind::Patchbay {
            pairs: config.modes.len(),
            wiring: config.wiring,
        };
        self.write_bay_labels(id, config);
        Ok(previous)
    }

    fn write_bay_labels(&mut self, id: UnitId, config: BayConfig) {
        self.normal_modes.retain(|(unit, _), _| *unit != id);
        self.normal_modes.extend(
            config
                .modes
                .into_iter()
                .enumerate()
                .filter_map(|(i, mode)| Some(((id, i + 1), mode?))),
        );
        self.patch_label_overrides.retain(|end, _| end.unit != id);
        self.patch_label_overrides.extend(
            config
                .labels
                .into_iter()
                .map(|(socket, label)| (End::new(id, socket), label)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{project::Project, PatchColor};

    #[test]
    fn archived_and_live_connections_block_shrink_and_edits_preserve_port_ids() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(8).unwrap();
        let other = doc.install_patchbay(8).unwrap();
        let occupied = End::new(bay, "rear-bottom-7");
        let archive = End::new(bay, "front-top-6");
        let cord = doc
            .connect(archive, End::new(other, "front-bottom-1"))
            .unwrap();
        doc.swap_preset("Retour".into(), Some(doc.capture_patch()));
        doc.cables.remove(&cord);
        let id = doc
            .connect(occupied.clone(), End::new(other, "rear-top-1"))
            .unwrap();
        let original = doc.cables.clone();
        let mut config = doc.bay_config(bay).unwrap();
        config.alias = "FX Rack".into();
        assert!(doc.swap_bay_config(bay, config.clone()).is_err());
        config.alias = "FX01".into();
        config.manufacturer = "Wirebay".into();
        config.model = "FX Rack".into();
        config.modes[6] = Some(NormalMode::HalfNormal);
        config.labels.insert(
            "rear-bottom-7".into(),
            PatchLabelOverride {
                label: "Retour G".into(),
                group: "FX".into(),
                color: PatchColor::Palette(2),
            },
        );
        let previous = doc.swap_bay_config(bay, config.clone()).unwrap();
        assert_eq!(doc.patch_address(&occupied).as_deref(), Some("FX01_B07"));
        assert_eq!(doc.cables, original);
        let mut less = config.clone();
        less.labels.clear();
        less.modes.truncate(5);
        assert!(doc
            .swap_bay_config(bay, less.clone())
            .unwrap_err()
            .contains("câblée"));
        doc.cables.remove(&id);
        assert!(doc
            .swap_bay_config(bay, less)
            .unwrap_err()
            .contains("Retour"));
        let mut collision = config.clone();
        collision.alias = "PB-02".into();
        assert!(doc.swap_bay_config(bay, collision).is_err());
        let path =
            std::env::temp_dir().join(format!("wirebay-bay-revision-{}.json", std::process::id()));
        Project {
            document: doc,
            layout: Default::default(),
            sources: vec![],
            tests: vec![],
        }
        .save(&path, true)
        .unwrap();
        let mut saved = Project::load(&path).unwrap().document;
        std::fs::remove_file(path).unwrap();
        assert_eq!(saved.bay_config(bay).unwrap(), config);
        saved.swap_bay_config(bay, previous.clone()).unwrap();
        assert_eq!(saved.bay_config(bay).unwrap(), previous);
    }
}

#[test]
fn the_ten_reference_models_roundtrip_with_distinct_wiring_profiles() {
    use crate::{
        document::{project::Project, ConnectorKind},
        simulation::{simulate, Contact, Terminal},
    };
    let mut doc = Document::empty();
    let mut expected = Vec::new();
    for model in BayConfig::reference_models() {
        let key = model.model_id.clone();
        let wiring = model.wiring;
        let points = model.modes.len();
        let id = doc
            .install_bay_config(model_with_alias(model, expected.len() + 1))
            .unwrap();
        assert_eq!(doc.patch_pairs(id), points);
        assert_eq!(doc.bay_wiring(id), Some(wiring));
        assert_eq!(
            doc.device(id).unwrap().sockets.len(),
            points * if wiring.switched() { 4 } else { 2 }
        );
        for mode in [
            NormalMode::Thru,
            NormalMode::HalfNormal,
            NormalMode::Normal,
            NormalMode::Parallel,
            NormalMode::RearSplit,
        ] {
            assert_eq!(
                doc.set_normal_mode(id, 1, Some(mode)),
                wiring.normal_modes().contains(&mode),
                "{key} {mode:?}"
            );
        }
        let output: serde_json::Value =
            serde_json::from_str(&doc.stikbay_json(id, |_| None).unwrap()).unwrap();
        assert_eq!(output["patchbay_model"], key);
        expected.push((id, wiring, points));
    }
    assert_eq!(expected.len(), 10);
    let p16 = expected[0].0;
    let front = End::new(p16, "front-top-1");
    let rear = End::new(p16, "rear-top-1");
    assert_eq!(
        doc.socket(&front).unwrap().connector_kind(),
        ConnectorKind::XlrFemale
    );
    assert_eq!(
        doc.socket(&rear).unwrap().connector_kind(),
        ConnectorKind::XlrMale
    );
    assert!(doc.socket(&End::new(p16, "front-bottom-1")).is_none());
    let mic = doc
        .install_source(crate::instance::Instrument::Mic, "Mic".into(), true)
        .unwrap();
    let output = End::new(mic, "front-user-1");
    doc.connect(output.clone(), front).unwrap();
    let sources = vec![Terminal::jack(output)];
    let project = Project {
        document: doc,
        sources,
        tests: Vec::new(),
        layout: Default::default(),
    };
    let path = std::env::temp_dir().join(format!("wirebay-bay-models-{}.json", std::process::id()));
    project.save(&path, true).unwrap();
    let restored = Project::load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    for (id, wiring, points) in expected {
        assert_eq!(restored.document.bay_wiring(id), Some(wiring));
        assert_eq!(restored.document.patch_pairs(id), points);
    }
    let signal = simulate(&restored.document, &restored.sources);
    assert!(signal
        .contact(&rear, Contact::Jack)
        .unwrap()
        .confirmed
        .contains(&0));
    assert!(signal
        .contact(&End::new(p16, "rear-top-2"), Contact::Jack)
        .unwrap()
        .confirmed
        .is_empty());
}

#[cfg(test)]
fn model_with_alias(mut model: BayConfig, number: usize) -> BayConfig {
    model.alias = format!("PB{number:02}");
    model
}

#[test]
fn parallel_and_rear_split_use_their_own_contacts() {
    use NormalMode::*;
    let px = BayWiring::Px2000;
    assert_eq!(
        px.rear_contact(Some(Parallel), true, true, true),
        Some(true)
    );
    assert_eq!(
        px.rear_contact(Some(Normal), true, false, false),
        Some(false)
    );
    assert_eq!(px.rear_contact(None, true, true, false), None);
    let neutrik = BayWiring::NeutrikTrs;
    assert_eq!(
        neutrik.rear_contact(Some(RearSplit), true, true, false),
        Some(true)
    );
    assert_eq!(
        neutrik.rear_contact(Some(RearSplit), false, false, true),
        Some(false)
    );
    assert_eq!(
        neutrik.rear_contact(Some(HalfNormal), false, false, true),
        Some(true)
    );
}
