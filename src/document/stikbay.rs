//! Intermediate label exchange with Stikbay. Port order is physical.
use super::{Document, End, NormalMode};
use crate::instance::UnitId;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct Export<'a> {
    schema_version: u32,
    patchbay_model: &'a str,
    instance_name: &'a str,
    channels: Vec<Channel>,
}

#[derive(Serialize)]
struct Channel {
    index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<&'static str>,
    top: Option<Label>,
    bottom: Option<Label>,
}

#[derive(Serialize)]
struct Label {
    label: String,
    color: String,
    group: String,
}

impl Document {
    pub fn stikbay_json(
        &self,
        unit: UnitId,
        automatic_color: impl Fn(UnitId) -> Option<u32>,
    ) -> Result<String, String> {
        self.stikbay_json_with_palette(unit, automatic_color, super::PatchColor::rgb)
    }

    fn stikbay_json_with_palette(
        &self,
        unit: UnitId,
        automatic_color: impl Fn(UnitId) -> Option<u32>,
        label_color: impl Fn(super::PatchColor) -> u32,
    ) -> Result<String, String> {
        let pairs = self.patch_pairs(unit);
        if pairs == 0 {
            return Err("Sélectionner une patchbay".into());
        }
        let definition = self.device(unit).unwrap();
        let label = |row: &str, index| {
            let end = End::new(unit, format!("rear-{row}-{index}"));
            self.patch_label(&end).map(|p| Label {
                label: p.label,
                color: format!(
                    "#{:06X}",
                    if p.automatic {
                        automatic_color(p.peer).unwrap_or(p.color.rgb())
                    } else {
                        label_color(p.color)
                    }
                ),
                group: p.group,
            })
        };
        let instance = self.instance(unit).unwrap();
        let canonical = super::bay::BayConfig::reference_models().any(|model| {
            model.model_id == instance.library_key
                && model.modes.len() == pairs
                && Some(model.wiring) == self.bay_wiring(unit)
        });
        let export = Export {
            schema_version: 1,
            patchbay_model: if canonical {
                &instance.library_key
            } else if !self.has_normalisation(unit) {
                if pairs == 16
                    && definition.manufacturer.eq_ignore_ascii_case("ART")
                    && definition.name.eq_ignore_ascii_case("P16")
                {
                    "art_p16"
                } else {
                    "generic_xlr"
                }
            } else if pairs == 24
                && (definition.name == "Samson S-Patch Plus"
                    || (definition.manufacturer.eq_ignore_ascii_case("Samson")
                        && definition.name.eq_ignore_ascii_case("S-Patch Plus")))
            {
                "samson_s_patch_plus"
            } else {
                "generic_trs"
            },
            instance_name: self.name(unit),
            channels: (1..=pairs)
                .map(|index| Channel {
                    index,
                    mode: self.normal_mode(unit, index).map(|mode| match mode {
                        NormalMode::Thru => "thru",
                        NormalMode::HalfNormal => "half_normal",
                        NormalMode::Normal => "normal",
                        NormalMode::Parallel => "parallel",
                        NormalMode::RearSplit => "rear_split",
                    }),
                    top: label("top", index),
                    bottom: label("bottom", index),
                })
                .collect(),
        };
        let mut json = serde_json::to_string_pretty(&export).map_err(|error| error.to_string())?;
        json.push('\n');
        Ok(json)
    }

    pub fn save_stikbay(
        &self,
        unit: UnitId,
        path: &Path,
        replace: bool,
        automatic_color: impl Fn(UnitId) -> Option<u32>,
        label_color: impl Fn(super::PatchColor) -> u32,
    ) -> Result<(), String> {
        let data = self.stikbay_json_with_palette(unit, automatic_color, label_color)?;
        super::project::atomic_write(path, data.as_bytes(), replace)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{reference_unit, PatchColor, PatchLabelOverride};

    #[test]
    fn etikettes_follow_rear_order_and_use_independent_overrides() {
        let mut doc = Document::dense_console();
        let bay = reference_unit("PB-01");
        let top = End::new(bay, "rear-top-1");
        assert!(doc.patch_label(&top).is_some());
        doc.set_normal_mode(bay, 1, Some(NormalMode::HalfNormal));
        doc.patch_label_overrides.insert(
            End::new(bay, "rear-bottom-1"),
            PatchLabelOverride {
                label: "Retour G".into(),
                group: "Magnéto".into(),
                color: PatchColor::Violet,
            },
        );
        let output = doc.stikbay_json(bay, |_| Some(0x123456)).unwrap();
        doc.connect(
            End::new(bay, "front-top-1"),
            End::new(bay, "front-bottom-2"),
        )
        .unwrap();
        assert_eq!(doc.stikbay_json(bay, |_| Some(0x123456)).unwrap(), output);
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["patchbay_model"], "samson_s_patch_plus");
        assert_eq!(parsed["channels"][0]["mode"], "half_normal");
        assert_eq!(parsed["channels"][0]["top"]["color"], "#123456");
        assert_eq!(parsed["channels"][0]["bottom"]["label"], "Retour G");
        assert_eq!(parsed["channels"][0]["bottom"]["color"], "#C6ABCD");
        assert_eq!(parsed["channels"][23]["index"], 24);
        assert!(doc
            .stikbay_json(reference_unit("CR1604"), |_| None)
            .is_err());
    }
}
