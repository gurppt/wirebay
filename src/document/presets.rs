//! Presets carry a front patch and settings for one shared installation.
use super::{rows, Cable, Definition, Document, End, NormalMode};
use crate::{
    instance::UnitId,
    model_relation::{Behavior, Relation},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

type RouteKey = (UnitId, String, String);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchState {
    #[serde(with = "rows")]
    cords: BTreeMap<u32, Cable>,
    #[serde(with = "rows")]
    modes: BTreeMap<(UnitId, usize), NormalMode>,
    #[serde(with = "rows")]
    routes: BTreeMap<RouteKey, RouteState>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteState {
    behavior: Behavior,
    condition: String,
    enabled: bool,
}

impl RouteState {
    fn matches(&self, route: &Relation, from: &str, to: &str) -> bool {
        route.from == from
            && route.to == to
            && route.behavior == self.behavior
            && route.condition == self.condition
    }
}

impl PatchState {
    pub fn valid_name(name: &str) -> bool {
        !name.is_empty()
            && name == name.trim()
            && name.chars().count() <= 48
            && !name.chars().any(char::is_control)
    }

    pub(super) fn front_cords(&self) -> impl Iterator<Item = &Cable> {
        self.cords.values()
    }

    pub(super) fn mode_in(
        &self,
        unit: UnitId,
        pairs: std::ops::RangeInclusive<usize>,
    ) -> Option<usize> {
        self.modes
            .keys()
            .find_map(|&(id, pair)| (unit == id && pairs.contains(&pair)).then_some(pair))
    }

    pub fn cord_count(&self) -> usize {
        self.cords.len()
    }

    pub fn compatible_routes(&self, unit: UnitId, definition: &Definition) -> bool {
        self.routes.iter().all(|((id, from, to), state)| {
            *id != unit
                || definition
                    .relations
                    .iter()
                    .any(|route| state.matches(route, from, to))
        })
    }

    pub(super) fn check_structure(&self, doc: &Document) -> Result<(), String> {
        let issued = |unit: UnitId| (1..=doc.next_unit).contains(&unit.0);
        let port_id =
            |id: &str| !id.trim().is_empty() && id.is_ascii() && !id.chars().any(char::is_control);
        let mut occupied = BTreeSet::new();
        for (&id, cable) in &self.cords {
            doc.validate_cable_properties(id, cable)?;
            if cable.third_end().is_some()
                || !cable.is_front()
                || cable
                    .ends()
                    .any(|end| !issued(end.unit) || !port_id(&end.socket) || !occupied.insert(end))
            {
                return Err(format!("Positions invalides pour C{id:03}"));
            }
        }
        for &(unit, pair) in self.modes.keys() {
            if !issued(unit) || !(1..=256).contains(&pair) {
                return Err("Paire de normalisation invalide".into());
            }
        }
        for (unit, from, to) in self.routes.keys() {
            if !issued(*unit) || from == to || !port_id(from) || !port_id(to) {
                return Err("Identifiant de route interne invalide".into());
            }
        }
        Ok(())
    }

    pub fn check(&self, doc: &Document) -> Result<(), String> {
        self.check_structure(doc)?;
        let permanent: BTreeSet<_> = doc
            .cables
            .values()
            .filter(|cable| !cable.is_front())
            .flat_map(Cable::ends)
            .collect();
        for (&id, cable) in &self.cords {
            if doc.multipair_for(id).is_some() {
                return Err(format!("C{id:03} est réservé par un multipaire"));
            }
            if doc.cables.get(&id).is_some_and(|cable| !cable.is_front()) {
                return Err(format!("C{id:03} est utilisé à l’arrière"));
            }
            for end in [&cable.a, &cable.b] {
                if permanent.contains(end) {
                    return Err(format!(
                        "Prise occupée par un câble permanent / {}",
                        port_name(doc, end)
                    ));
                }
                let socket = doc
                    .socket(end)
                    .ok_or_else(|| format!("Prise absente / {}", port_name(doc, end)))?;
                if !cable
                    .termination_at(end)
                    .is_some_and(|plug| plug.fits(socket))
                {
                    return Err(format!("Fiche incompatible / {}", port_name(doc, end)));
                }
            }
            doc.validate_link_shape(&cable.a, &cable.b)
                .map_err(|error| format!("C{id:03} / {error}"))?;
        }
        for (&(unit, pair), mode) in &self.modes {
            if doc
                .bay_wiring(unit)
                .is_none_or(|wiring| !wiring.normal_modes().contains(mode))
                || !(1..=doc.patch_pairs(unit)).contains(&pair)
            {
                return Err(format!(
                    "Paire absente / {} {pair:02}",
                    unit_name(doc, unit)
                ));
            }
        }
        for ((unit, from, to), state) in &self.routes {
            if !doc.device(*unit).is_some_and(|definition| {
                definition
                    .relations
                    .iter()
                    .any(|route| state.matches(route, from, to))
            }) {
                return Err(format!(
                    "Route interne absente ou modifiée / {} {from} > {to}",
                    unit_name(doc, *unit)
                ));
            }
        }
        Ok(())
    }
}

fn unit_name(doc: &Document, unit: UnitId) -> String {
    doc.instance(unit)
        .map_or_else(|| format!("#{}", unit.0), |instance| instance.alias.clone())
}

fn port_name(doc: &Document, end: &End) -> String {
    format!("{} {}", unit_name(doc, end.unit), end.socket)
}

impl Document {
    pub fn presets(&self) -> &BTreeMap<String, PatchState> {
        &self.presets
    }

    /// Swap a library entry. Used for capture, deletion and their history.
    pub fn swap_preset(&mut self, name: String, state: Option<PatchState>) -> Option<PatchState> {
        if let Some(state) = state {
            self.presets.insert(name, state)
        } else {
            self.presets.remove(&name)
        }
    }

    pub fn capture_patch(&self) -> PatchState {
        let routes = self
            .instances
            .iter()
            .flat_map(|(&unit, instance)| {
                instance.definition.relations.iter().map(move |route| {
                    (
                        (unit, route.from.clone(), route.to.clone()),
                        RouteState {
                            behavior: route.behavior,
                            condition: route.condition.clone(),
                            enabled: route.enabled,
                        },
                    )
                })
            })
            .collect();
        PatchState {
            cords: self.front_cords(),
            modes: self.normal_modes.clone(),
            routes,
        }
    }

    fn front_cords(&self) -> BTreeMap<u32, Cable> {
        self.cables
            .iter()
            .filter(|(_, cable)| cable.is_front())
            .map(|(&id, cable)| (id, cable.clone()))
            .collect()
    }

    /// Validate first, then replace the front cords and modes and apply the captured route flags.
    /// The inverse stores only affected settings.
    pub fn apply_patch(&mut self, mut state: PatchState) -> Result<Option<PatchState>, String> {
        state.check(self)?;
        let mut previous_cords = self.front_cords();
        let mut changed = state.cords != previous_cords || state.modes != self.normal_modes;
        for ((unit, from, to), saved) in &mut state.routes {
            let route = self
                .instances
                .get_mut(unit)
                .unwrap()
                .definition
                .relations
                .iter_mut()
                .find(|route| saved.matches(route, from, to))
                .unwrap();
            changed |= saved.enabled != route.enabled;
            std::mem::swap(&mut saved.enabled, &mut route.enabled);
        }
        if !changed {
            return Ok(None);
        }
        self.cables.retain(|_, cable| !cable.is_front());
        self.cables.append(&mut state.cords);
        std::mem::swap(&mut state.cords, &mut previous_cords);
        std::mem::swap(&mut self.normal_modes, &mut state.modes);
        Ok(Some(state))
    }

    pub(super) fn validate_cable_properties(&self, id: u32, cable: &Cable) -> Result<(), String> {
        if !(1..=self.next).contains(&id)
            || cable.color.is_some_and(|color| color >= Cable::COLOR_COUNT)
            || cable.length_mm == Some(0)
            || cable.insert_y.is_some() && cable.distribution_y.is_some()
        {
            return Err(format!("Propriétés invalides pour C{id:03}"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{project::Project, reference_unit};

    #[test]
    fn recall_restores_front_and_route_flags_with_an_inverse() {
        let mut doc = Document::dense_console();
        let working = doc.install_patchbay(4).unwrap();
        let console = reference_unit("CR1604");
        let rear = doc.cables.clone();
        let cord = doc
            .connect(
                End::new(working, "front-top-1"),
                End::new(working, "front-bottom-2"),
            )
            .unwrap();
        doc.cables.get_mut(&cord).unwrap().length_mm = Some(750);
        doc.set_normal_mode(working, 1, Some(NormalMode::HalfNormal));
        let capture = doc.capture_patch();
        assert_eq!(capture.cord_count(), 1);
        doc.swap_preset("Mix".into(), Some(capture.clone()));

        doc.cables.remove(&cord);
        let other_cord = doc
            .connect(
                End::new(working, "front-top-2"),
                End::new(working, "front-bottom-1"),
            )
            .unwrap();
        doc.set_normal_mode(working, 1, Some(NormalMode::Normal));
        doc.set_normal_mode(working, 4, Some(NormalMode::Thru));
        doc.instances
            .get_mut(&console)
            .unwrap()
            .definition
            .relations[0]
            .enabled = true;
        let before = doc.capture_patch();
        doc.swap_preset("Enregistrement".into(), Some(before.clone()));

        let inverse = doc.apply_patch(capture.clone()).unwrap().unwrap();
        assert_eq!(inverse, before);
        assert_eq!(doc.capture_patch(), capture);
        assert_eq!(doc.cables[&cord].length_mm, Some(750));
        assert_eq!(doc.normal_mode(working, 4), None);
        assert!(!doc.device(console).unwrap().relations[0].enabled);
        assert!(doc.apply_patch(capture.clone()).unwrap().is_none());
        assert_eq!(doc.apply_patch(inverse).unwrap(), Some(capture));
        assert_eq!(doc.capture_patch(), before);
        assert!(doc.cables.contains_key(&other_cord));
        assert!(rear
            .iter()
            .all(|(id, cable)| doc.cables.get(id) == Some(cable)));
        assert_eq!(doc.presets().len(), 2);

        let next = doc
            .connect(
                End::new(working, "front-top-4"),
                End::new(working, "front-bottom-4"),
            )
            .unwrap();
        assert!(next > other_cord);
    }

    #[test]
    fn unavailable_preset_survives_reload_and_fails_atomically() {
        let mut doc = Document::dense_console();
        let working = doc.install_patchbay(4).unwrap();
        let console = reference_unit("CR1604");
        doc.connect(
            End::new(working, "front-top-1"),
            End::new(working, "front-bottom-2"),
        )
        .unwrap();
        doc.set_normal_mode(working, 1, Some(NormalMode::HalfNormal));
        let capture = doc.capture_patch();
        doc.swap_preset("Avant".into(), Some(capture.clone()));
        let removed = doc.remove_unit(working).unwrap();
        let other_bay = reference_unit("PB-02");
        doc.set_normal_mode(other_bay, 3, Some(NormalMode::Normal));
        doc.instances
            .get_mut(&console)
            .unwrap()
            .definition
            .relations[0]
            .enabled = true;
        let before = doc.capture_patch();

        let path =
            std::env::temp_dir().join(format!("wirebay-presets-{}.json", std::process::id()));
        Project {
            document: doc,
            sources: Vec::new(),
            tests: Vec::new(),
            layout: Default::default(),
        }
        .save(&path, true)
        .unwrap();
        let mut doc = Project::load(&path).unwrap().document;
        std::fs::remove_file(path).unwrap();

        let saved = doc.presets()["Avant"].clone();
        assert_eq!(saved, capture);
        assert!(doc
            .apply_patch(saved.clone())
            .unwrap_err()
            .contains("Prise absente"));
        assert_eq!(doc.capture_patch(), before);

        assert!(doc.restore_unit(removed).is_ok());
        let mut revised = doc.device(console).unwrap().clone();
        revised.relations[0].condition.push_str(" modifiée");
        doc.apply_definition(console, revised).unwrap();
        let before = doc.capture_patch();
        assert!(doc
            .apply_patch(saved.clone())
            .unwrap_err()
            .contains("Route interne"));
        assert_eq!(doc.capture_patch(), before);

        let mut malformed = saved;
        let mut entry = malformed.cords.first_entry().unwrap();
        entry.get_mut().a.socket = "rear-top-1".into();
        entry.get_mut().b.socket = "rear-bottom-2".into();
        assert!(malformed
            .check_structure(&doc)
            .unwrap_err()
            .contains("Positions invalides"));
    }

    #[test]
    fn mixed_cord_is_a_single_front_patch_and_recall_preserves_permanent_wiring() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let other = doc.install_patchbay(4).unwrap();
        let rear = End::new(bay, "rear-top-1");
        let front = End::new(other, "front-bottom-1");
        let id = doc.connect(rear.clone(), front.clone()).unwrap();
        assert!(doc.cables[&id].is_cross_face());
        assert!(doc.cables[&id].is_front());
        let saved = doc.capture_patch();
        doc.cables.remove(&id);
        let fixed = doc.connect(rear, End::new(other, "rear-top-1")).unwrap();
        let before = doc.cables.clone();
        assert!(doc
            .apply_patch(saved.clone())
            .unwrap_err()
            .contains("permanent"));
        assert_eq!(doc.cables, before);
        doc.cables.remove(&fixed);
        let inverse = doc.apply_patch(saved).unwrap().unwrap();
        assert_eq!(doc.cables[&id].b, front);
        doc.apply_patch(inverse).unwrap();
        assert!(doc.cables.is_empty());
    }

    #[test]
    fn recall_does_not_restore_a_front_cord_in_a_reserved_multipair_lane() {
        let mut doc = Document::empty();
        let a = doc.install_patchbay(4).unwrap();
        let b = doc.install_patchbay(4).unwrap();
        let front = End::new(b, "front-bottom-1");
        let id = doc
            .connect(End::new(a, "rear-top-1"), front.clone())
            .unwrap();
        let saved = doc.capture_patch();
        doc.drop_end(&front, End::new(b, "rear-bottom-1")).unwrap();
        let other = doc
            .connect(End::new(a, "rear-top-2"), End::new(b, "rear-bottom-2"))
            .unwrap();
        let mut pair = doc.propose_multipair(&BTreeSet::from([id, other])).unwrap();
        pair.name = "Multipaire de recette".into();
        let pair_id = doc.next_multipair().unwrap();
        doc.swap_multipair(pair_id, Some(pair)).unwrap();
        doc.cables.remove(&id);
        assert!(doc.apply_patch(saved).unwrap_err().contains("multipaire"));
        assert!(doc.cables.contains_key(&other));
        assert!(!doc.cables.contains_key(&id));
    }
}
