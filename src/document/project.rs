//! A versioned studio snapshot. File data is validated before it becomes a document.
pub mod cable_edits;
mod removal;
use super::{
    inventory::{CableEnds, CableSpec},
    multipair::Multipair,
    rows, Cable, Document, End, InsertTerminal, NormalMode, PatchLabelOverride, PatchState, Role,
};
use crate::{
    instance::{Instance, UnitId, UnitKind},
    simulation::{PathTest, Terminal},
};
pub use removal::RemovedModules;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    hash::{DefaultHasher, Hasher},
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

const PALETTE_VERSION: u32 = 13;
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
static TEMP_ID: AtomicU64 = AtomicU64::new(0);
pub const MODULE_COLOR_COUNT: usize = 10;
pub const MAX_ROUTE_GUIDES: usize = 12;

pub struct Project {
    pub document: Document,
    pub sources: Vec<Terminal>,
    pub tests: Vec<PathTest>,
    pub layout: ProjectLayout,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Placement {
    pub position: [f64; 2],
    pub horizontal: bool,
    pub color: Option<usize>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct CameraState {
    pub origin: [f64; 2],
    pub zoom: f64,
    pub auto_fit: bool,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub enum ProjectFace {
    #[default]
    Rear,
    Front,
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub enum ProjectSplit {
    #[default]
    SideBySide,
    Stacked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudioFrame {
    #[serde(default)]
    pub folded: bool,
    pub name: String,
    pub members: BTreeSet<UnitId>,
    pub color: usize,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack: Option<RackPlacement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RackPlacement {
    pub origin: [i32; 2],
    pub order: Vec<UnitId>,
}

/// A branch belongs to the drawing. The cable and its endpoints live in Document.
pub type RouteKey = (u32, bool);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RouteDrawing {
    /// World coordinates snapped by the desktop. true selects the vertical rail.
    pub guides: Vec<([f64; 2], bool)>,
    pub label: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockTab {
    #[default]
    View,
    Studio,
    Colors,
    Item,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DockState {
    pub open: bool,
    pub tab: DockTab,
    pub left: bool,
    pub width: i32,
    pub grid: bool,
    pub ids: bool,
    pub bridges: bool,
    pub front_focus: bool,
    pub studio: [String; 4],
}
impl Default for DockState {
    fn default() -> Self {
        Self {
            open: false,
            tab: DockTab::View,
            left: true,
            width: 188,
            grid: true,
            ids: true,
            bridges: true,
            front_focus: false,
            studio: Default::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectLayout {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_palette: Option<[u32; MODULE_COLOR_COUNT]>,
    /// Resolve old palette indices against the desktop's historical preferences.
    #[serde(skip)]
    pub legacy_device_palette: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    pub frames: BTreeMap<u32, StudioFrame>,
    pub dock: DockState,
    #[serde(with = "rows")]
    pub rear: BTreeMap<UnitId, Placement>,
    #[serde(with = "rows")]
    pub front: BTreeMap<UnitId, [f64; 2]>,
    pub face: ProjectFace,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pane_faces: Option<[ProjectFace; 2]>,
    pub active_pane: usize,
    pub split: Option<ProjectSplit>,
    pub last_split: ProjectSplit,
    pub split_ratio: f64,
    pub rear_camera: Option<CameraState>,
    pub front_camera: Option<CameraState>,
    /// Read legacy files that saved the retired global link visibility toggle.
    #[serde(skip_serializing)]
    pub show_rear_links: bool,
    #[serde(default, skip_serializing)]
    pub open_relations: BTreeSet<(UnitId, UnitId)>,
    #[serde(default, skip_serializing)]
    pub suspended_relations: Option<BTreeSet<(UnitId, UnitId)>>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub unfolded: BTreeSet<UnitId>,
    pub show_connector_icons: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    pub routes: BTreeMap<RouteKey, RouteDrawing>,
}

impl Default for ProjectLayout {
    fn default() -> Self {
        Self {
            device_palette: None,
            legacy_device_palette: false,
            frames: Default::default(),
            dock: Default::default(),
            rear: BTreeMap::new(),
            front: BTreeMap::new(),
            face: ProjectFace::Rear,
            pane_faces: None,
            active_pane: 0,
            split: None,
            last_split: ProjectSplit::default(),
            split_ratio: 0.5,
            rear_camera: None,
            front_camera: None,
            show_rear_links: true,
            open_relations: Default::default(),
            suspended_relations: None,
            unfolded: Default::default(),
            show_connector_icons: true,
            routes: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    schema_version: u32,
    #[serde(with = "rows")]
    instances: BTreeMap<UnitId, Instance>,
    #[serde(with = "rows")]
    cables: BTreeMap<u32, Cable>,
    #[serde(with = "rows")]
    normal_modes: BTreeMap<(UnitId, usize), NormalMode>,
    #[serde(with = "rows")]
    labels: BTreeMap<End, PatchLabelOverride>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    presets: BTreeMap<String, PatchState>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    stock: BTreeMap<CableSpec, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    multipairs: BTreeMap<u32, Multipair>,
    #[serde(default)]
    last_multipair: u32,
    last_instance: u32,
    last_patchbay: u32,
    last_cable: u32,
    sources: Vec<Terminal>,
    tests: Vec<PathTest>,
    #[serde(default)]
    layout: ProjectLayout,
}

impl From<&Project> for Stored {
    fn from(project: &Project) -> Self {
        let doc = &project.document;
        let version_six = doc
            .multipairs
            .values()
            .any(|pair| pair.lanes.iter().flatten().any(|lane| lane.plugs.is_some()))
            || doc
                .stock
                .keys()
                .any(|spec| matches!(spec.ends, CableEnds::MixedMultipair(_)))
            || doc.instances.values().any(|instance| {
                matches!(
                    instance.kind,
                    UnitKind::Source {
                        instrument: crate::instance::Instrument::StereoSynth,
                        ..
                    }
                )
            });
        let version_eight = doc
            .units()
            .any(|id| doc.bay_wiring(id).is_some_and(|wiring| !wiring.legacy()))
            || project.layout.dock.studio[3].contains('\n')
            || project.layout.dock.studio[3].chars().count() > 120;
        let version_seven = doc
            .cables
            .values()
            .any(|cable| cable.distribution_y.is_some())
            || doc
                .stock
                .keys()
                .any(|spec| matches!(spec.ends, CableEnds::Distribution { .. }));
        Self {
            schema_version: if project.layout.device_palette.is_some() {
                PALETTE_VERSION
            } else if !project.layout.unfolded.is_empty()
                || doc
                    .instances
                    .values()
                    .any(|instance| instance.definition.panel_units.is_some())
            {
                12
            } else if project
                .layout
                .frames
                .values()
                .any(|frame| frame.rack.is_some())
                || doc.instances.values().any(|instance| {
                    matches!(instance.kind, UnitKind::Hardware)
                        && instance
                            .definition
                            .sockets
                            .iter()
                            .any(|socket| socket.id.starts_with("front-"))
                })
                || doc
                    .cables
                    .values()
                    .chain(doc.presets.values().flat_map(|preset| preset.front_cords()))
                    .any(Cable::is_cross_face)
                || project
                    .layout
                    .routes
                    .keys()
                    .any(|&(id, _)| doc.cables.get(&id).is_some_and(Cable::is_front))
            {
                9
            } else if version_eight {
                8
            } else if version_seven {
                7
            } else if version_six {
                6
            } else {
                5
            },
            instances: doc.instances.clone(),
            cables: doc.cables.clone(),
            normal_modes: doc.normal_modes.clone(),
            labels: doc.patch_label_overrides.clone(),
            presets: doc.presets.clone(),
            stock: doc.stock.clone(),
            multipairs: doc.multipairs.clone(),
            last_multipair: doc.last_multipair,
            last_instance: doc.next_unit,
            last_patchbay: doc.next_bay,
            last_cable: doc.next,
            sources: project.sources.clone(),
            tests: project.tests.clone(),
            layout: project.layout.clone(),
        }
    }
}

impl Project {
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err("Fichier d’installation trop volumineux".into());
        }
        let mut data: Stored = serde_json::from_slice(&bytes)
            .map_err(|error| format!("JSON d’installation illisible ({error})"))?;
        if !(1..=PALETTE_VERSION).contains(&data.schema_version) {
            return Err(format!(
                "Version d’installation non prise en charge ({})",
                data.schema_version
            ));
        }
        if data.schema_version < PALETTE_VERSION && data.layout.device_palette.is_some() {
            return Err("La palette d’installation nécessite la version 13".into());
        }
        for instance in data.instances.values_mut() {
            if instance.kind == UnitKind::Hardware {
                instance.definition.upgrade_original_inserts();
            }
        }
        let mut project = Self {
            document: Document {
                instances: data.instances,
                presets: data.presets,
                stock: data.stock,
                multipairs: data.multipairs,
                last_multipair: data.last_multipair,
                next_unit: data.last_instance,
                next_bay: data.last_patchbay,
                cables: data.cables,
                patch_label_overrides: data.labels,
                normal_modes: data.normal_modes,
                next: data.last_cable,
            },
            sources: data.sources,
            tests: data.tests,
            layout: data.layout,
        };
        project.validate()?;
        project.layout.legacy_device_palette =
            data.schema_version < PALETTE_VERSION && project.has_indexed_device_colors();
        // Legacy projects opened individual pairs. Carry their active endpoints
        // forward; globally suspended relations were already folded.
        let layout = &mut project.layout;
        if data.schema_version < 12 {
            layout.unfolded.extend(
                std::mem::take(&mut layout.open_relations)
                    .into_iter()
                    .flat_map(|(a, b)| [a, b]),
            );
        }
        layout.open_relations.clear();
        layout.suspended_relations = None;
        Ok(project)
    }

    pub fn save(&self, path: &Path, replace: bool) -> Result<(), String> {
        self.validate()?;
        let mut bytes =
            serde_json::to_vec_pretty(&Stored::from(self)).map_err(|error| error.to_string())?;
        bytes.push(b'\n');
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err("Fichier d’installation trop volumineux".into());
        }
        atomic_write(path, &bytes, replace).map_err(|error| error.to_string())
    }

    pub fn has_indexed_device_colors(&self) -> bool {
        self.layout
            .rear
            .values()
            .any(|placement| placement.color.is_some())
            || !self.layout.frames.is_empty()
            || self
                .document
                .multipairs
                .values()
                .any(|pair| pair.color.is_some())
    }

    pub fn revision(&self) -> Result<u64, serde_json::Error> {
        // The camera is persisted as a convenience, but navigation alone isn't a document edit.
        let mut saved = Stored::from(self);
        saved.layout.rear_camera = None;
        saved.layout.front_camera = None;
        let mut hash = DefaultHasher::new();
        hash.write(&serde_json::to_vec(&saved)?);
        Ok(hash.finish())
    }

    fn validate(&self) -> Result<(), String> {
        let doc = &self.document;
        let text = |value: &str| !value.trim().is_empty() && !value.chars().any(char::is_control);
        let mut aliases = BTreeSet::new();
        let mut patch_aliases = BTreeSet::new();
        for (&id, instance) in &doc.instances {
            if !(1..=doc.next_unit).contains(&id.0)
                || !text(&instance.alias)
                || !text(&instance.name)
                || !aliases.insert(instance.alias.to_ascii_lowercase())
            {
                return Err(format!("Identité d’appareil invalide ({})", id.0));
            }
            match instance.kind {
                UnitKind::Hardware => instance.definition.validate()?,
                UnitKind::Source { front, instrument } => {
                    let model = &instance.definition;
                    model.validate_ports(Some(front))?;
                    if model.sockets.len() != instrument.channels()
                        || !model.relations.is_empty()
                        || !model.series_inserts.is_empty()
                        || model
                            .sockets
                            .iter()
                            .any(|socket| socket.role != Role::Output)
                    {
                        return Err("Source factice invalide".into());
                    }
                }
                UnitKind::Patchbay { pairs, wiring } => {
                    if !patch_aliases.insert(super::address::compact(&instance.alias))
                        || !(1..=256).contains(&pairs)
                        || !text(&instance.definition.name)
                        || !instance.definition.relations.is_empty()
                        || !instance.definition.series_inserts.is_empty()
                    {
                        return Err(format!("Modèle de patchbay invalide ({})", instance.alias));
                    }
                    let standard = super::Definition::patchbay("Patchbay", pairs, wiring);
                    let sockets = &instance.definition.sockets;
                    if sockets.len() != standard.sockets.len()
                        || sockets
                            .iter()
                            .zip(&standard.sockets)
                            .any(|(actual, expected)| {
                                actual.id != expected.id
                                    || actual.role != Role::Passive
                                    || actual.connector_kind() != expected.connector_kind()
                                    || !text(&actual.label)
                                    || !text(&actual.group)
                            })
                    {
                        return Err(format!("Prises de patchbay invalides ({})", instance.alias));
                    }
                }
            }
        }
        let mut occupied = BTreeSet::new();
        for (&id, cable) in &doc.cables {
            doc.validate_cable_properties(id, cable)?;
            if let Some(y) = &cable.insert_y {
                for (port, leg) in [
                    (&cable.a, InsertTerminal::Insert),
                    (&cable.b, InsertTerminal::Send),
                    (&y.return_end, InsertTerminal::Return),
                ] {
                    doc.validate_insert_terminal(port, leg)
                        .map_err(|error| format!("C{id:03} / {error}"))?;
                }
            } else if let Some(y) = &cable.distribution_y {
                for port in cable.ends() {
                    doc.validate_distribution_terminal(port, y.pinout)
                        .map_err(|error| format!("C{id:03} / {error}"))?;
                    if y.pinout != super::DistributionPinout::Unknown
                        && !cable.termination_at(port).unwrap().plug.balanced()
                    {
                        return Err(format!("Fiche de distribution incompatible / C{id:03}"));
                    }
                }
            } else {
                doc.validate_link_shape(&cable.a, &cable.b)
                    .map_err(|error| format!("C{id:03} / {error}"))?;
            }
            for end in cable.ends() {
                if !occupied.insert(end) {
                    return Err(format!("Prise occupée plusieurs fois (C{id:03})"));
                }
                if !cable
                    .termination_at(end)
                    .zip(doc.socket(end))
                    .is_some_and(|(plug, socket)| plug.fits(socket))
                {
                    return Err(format!("Fiche incompatible (C{id:03})"));
                }
            }
        }
        for (&(unit, pair), mode) in &doc.normal_modes {
            if doc
                .bay_wiring(unit)
                .is_none_or(|wiring| !wiring.normal_modes().contains(mode))
                || !(1..=doc.patch_pairs(unit)).contains(&pair)
            {
                return Err(format!("Paire inexistante pour la normalisation ({pair})"));
            }
        }
        for end in doc.patch_label_overrides.keys() {
            if !doc.is_bay(end.unit) || end.is_front() || doc.socket(end).is_none() {
                return Err("Étiquette associée à une prise de patchbay invalide".into());
            }
        }
        if doc
            .stock
            .iter()
            .any(|(spec, &count)| !spec.valid() || count == 0)
        {
            return Err("Référence de stock invalide".into());
        }
        let mut members = BTreeSet::new();
        for (&id, pair) in doc.multipairs() {
            if !(1..=doc.last_multipair).contains(&id) {
                return Err("Identifiant de multipaire invalide".into());
            }
            doc.check_multipair(pair, &mut members)?;
        }
        for (name, state) in doc.presets() {
            if !PatchState::valid_name(name) {
                return Err("Nom de preset invalide".into());
            }
            state
                .check_structure(doc)
                .map_err(|error| format!("{name} / {error}"))?;
        }
        for test in &self.tests {
            if !text(&test.name) {
                return Err("Nom de test de trajet invalide".into());
            }
        }
        let terminals = self
            .tests
            .iter()
            .flat_map(|test| {
                std::iter::once(&test.source)
                    .chain(&test.via)
                    .chain(std::iter::once(&test.destination))
            })
            .chain(&self.sources);
        for terminal in terminals {
            // A previously issued port can have been deleted. Keep the named test and its diagnostic.
            if !(1..=doc.next_unit).contains(&terminal.end.unit.0)
                || !text(&terminal.end.socket)
                || !terminal.end.socket.is_ascii()
            {
                return Err("Terminal de simulation invalide".into());
            }
        }
        self.layout.validate(doc)
    }
}

impl ProjectLayout {
    fn validate(&self, doc: &Document) -> Result<(), String> {
        if self
            .device_palette
            .iter()
            .flatten()
            .any(|&color| color > 0xffffff)
        {
            return Err("Couleur RGB de palette d’installation invalide".into());
        }
        let point = |coords: [f64; 2]| coords.iter().all(|v| v.abs() <= f64::from(i32::MAX) / 4.);
        if self.rear.iter().any(|(&id, placement)| {
            doc.instance(id).is_none()
                || doc.front_source(id)
                || !point(placement.position)
                || placement
                    .color
                    .is_some_and(|color| color >= MODULE_COLOR_COUNT)
        }) || self
            .front
            .iter()
            .any(|(&id, &pos)| !doc.has_front_block(id) || !point(pos))
        {
            return Err("Placement ou couleur d’appareil invalide".into());
        }
        if !(138..=340).contains(&self.dock.width)
            || self.dock.studio.iter().enumerate().any(|(i, s)| {
                let multiline = i == 3;
                s.chars().count() > if multiline { 4096 } else { 120 }
                    || s.chars()
                        .any(|ch| ch.is_control() && !(multiline && ch == '\n'))
            })
        {
            return Err("Panneau ou métadonnées studio invalides".into());
        }
        let mut members = BTreeSet::new();
        if self.frames.iter().any(|(&id, frame)| {
            id == 0
                || frame.name.trim().is_empty()
                || frame.name.chars().count() > 48
                || frame.name.chars().any(char::is_control)
                || frame.color >= MODULE_COLOR_COUNT
                || match &frame.rack {
                    Some(rack) => {
                        !point(rack.origin.map(f64::from))
                            || rack.order.len() != frame.members.len()
                            || rack.order.iter().copied().collect::<BTreeSet<_>>() != frame.members
                    }
                    None => frame.members.is_empty(),
                }
                || frame.members.iter().any(|&u| {
                    doc.instance(u).is_none()
                        || frame.rack.is_none() && doc.front_source(u)
                        || !members.insert(u)
                })
        }) {
            return Err("Conteneur ou appartenance invalide".into());
        }
        let mut valid_pairs = BTreeSet::new();
        for cable in doc.cables.values().filter(|c| !c.is_front()) {
            for peer in cable.ends().skip(1) {
                let (a, b) = (cable.a.unit, peer.unit);
                if a != b {
                    valid_pairs.insert((a.min(b), a.max(b)));
                }
            }
        }
        if self
            .open_relations
            .iter()
            .chain(self.suspended_relations.iter().flatten())
            .any(|pair| !valid_pairs.contains(pair))
        {
            return Err("Relation d’affichage sans câble associé".into());
        }
        if self
            .unfolded
            .iter()
            .any(|unit| doc.instance(*unit).is_none())
        {
            return Err("Appareil déplié inconnu".into());
        }
        if self.routes.iter().any(|(&(id, ret), route)| {
            doc.cables
                .get(&id)
                .is_none_or(|c| ret && c.third_end().is_none())
                || route.guides.len() > MAX_ROUTE_GUIDES
                || route.guides.iter().any(|&(pos, _)| !point(pos))
                || route.label.is_some_and(|t| !(0.0..=1.0).contains(&t))
        }) {
            return Err("Poignée ou étiquette de câble invalide".into());
        }
        if !(0. ..=1.).contains(&self.split_ratio)
            || self.active_pane > 1
            || [self.rear_camera, self.front_camera]
                .into_iter()
                .flatten()
                .any(|camera| !point(camera.origin) || !(0.06..=3.).contains(&camera.zoom))
        {
            return Err("Cadrage invalide".into());
        }
        Ok(())
    }
}

pub fn atomic_write(path: &Path, data: &[u8], replace: bool) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let (mut file, temporary) = loop {
        let n = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".wirebay-{}-{n}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (file, temporary),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
            Err(error) => return Err(error),
        }
    };
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| {
        if replace {
            fs::rename(&temporary, path)
        } else {
            fs::hard_link(&temporary, path)
        }
    });
    if result.is_err() || !replace {
        let _ = fs::remove_file(&temporary);
    }
    result?;
    File::open(parent)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        document::{reference_unit, PatchColor},
        simulation::Contact,
    };

    fn test_directory() -> std::path::PathBuf {
        let serial = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("wirebay-project-{}-{serial}", std::process::id()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn indexed_colors_trigger_legacy_resolution_and_round_trip_with_v13_palette() {
        let directory = test_directory();
        let path = directory.join("palette.wirebay.json");
        let mut project = Project {
            document: Document::empty(),
            sources: Vec::new(),
            tests: Vec::new(),
            layout: ProjectLayout::default(),
        };
        let bay = project.document.install_patchbay(4).unwrap();
        project.save(&path, false).unwrap();
        assert!(!Project::load(&path).unwrap().layout.legacy_device_palette);

        let placement = Placement {
            position: [10., 20.],
            horizontal: true,
            color: Some(5),
        };
        project.layout.rear.insert(bay, placement);
        project.save(&path, true).unwrap();
        assert!(Project::load(&path).unwrap().layout.legacy_device_palette);
        project.layout.rear.clear();

        let mut frame = StudioFrame {
            folded: false,
            name: "Régie".into(),
            members: [bay].into_iter().collect(),
            color: 7,
            locked: false,
            rack: None,
        };
        project.layout.frames.insert(1, frame.clone());
        project.save(&path, true).unwrap();
        assert!(Project::load(&path).unwrap().layout.legacy_device_palette);
        frame.rack = Some(RackPlacement {
            origin: [0, 0],
            order: vec![bay],
        });
        project.layout.frames.insert(1, frame.clone());
        project.save(&path, true).unwrap();
        assert!(Project::load(&path).unwrap().layout.legacy_device_palette);
        project.layout.frames.clear();

        let pair = Multipair {
            name: "Lignes".into(),
            length_mm: None,
            left: crate::document::Plug::Trs,
            right: crate::document::Plug::Trs,
            color: Some(2),
            lanes: vec![None; 2],
        };
        project.document.swap_multipair(1, Some(pair)).unwrap();
        project.save(&path, true).unwrap();
        let legacy = Project::load(&path).unwrap();
        assert!(legacy.layout.legacy_device_palette);
        assert_eq!(legacy.layout.device_palette, None);
        assert_eq!(legacy.revision().unwrap(), project.revision().unwrap());

        project.layout.rear.insert(bay, placement);
        project.layout.frames.insert(1, frame);
        project.layout.device_palette = Some([0x123456; MODULE_COLOR_COUNT]);
        project.save(&path, true).unwrap();
        let mut json: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["schema_version"], 13);
        assert!(json["layout"].get("legacy_device_palette").is_none());
        let saved = Project::load(&path).unwrap();
        assert!(!saved.layout.legacy_device_palette);
        assert_eq!(saved.layout.device_palette, project.layout.device_palette);
        assert_eq!(saved.layout.rear[&bay].color, Some(5));
        assert_eq!(saved.layout.frames[&1].color, 7);
        assert_eq!(saved.document.multipairs[&1].color, Some(2));

        json["layout"]["device_palette"][0] = 0x1000000.into();
        fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
        assert!(Project::load(&path).is_err());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn standalone_round_trip_preserves_the_dense_studio_and_identifier_counters() {
        let mut document = Document::dense_console();
        let bay = document.install_patchbay(4).unwrap();
        let bus = End::new(reference_unit("CR1604"), "busL");
        let send = End::new(bay, "rear-top-2");
        let receive = End::new(bay, "rear-bottom-3");
        let y = document
            .connect_insert_y(bus.clone(), send.clone(), receive)
            .unwrap();
        document.cables.get_mut(&y).unwrap().length_mm = Some(1200);
        document.cables.get_mut(&y).unwrap().group = "Insert bus".into();
        let top = End::new(bay, "front-top-1");
        let bottom = End::new(bay, "front-bottom-4");
        let front = document.connect(top.clone(), bottom.clone()).unwrap();
        let retired = document
            .connect(End::new(bay, "rear-top-1"), End::new(bay, "rear-bottom-4"))
            .unwrap();
        document.cables.remove(&retired);
        let retired_unit = document.install_patchbay(8).unwrap();
        document.remove_unit(retired_unit).unwrap();
        document.set_normal_mode(bay, 3, Some(NormalMode::HalfNormal));
        document.patch_label_overrides.insert(
            send.clone(),
            PatchLabelOverride {
                label: "Départ insert".into(),
                group: "Mix".into(),
                color: PatchColor::Blue,
            },
        );
        let source = Terminal {
            end: bus,
            contact: Contact::Send,
        };
        let project = Project {
            document,
            sources: vec![source.clone()],
            tests: vec![PathTest {
                name: "Essai d’écoute".into(),
                source,
                via: vec![Terminal::jack(send.clone())],
                destination: Terminal::jack(bottom.clone()),
            }],
            layout: ProjectLayout {
                rear: [(
                    bay,
                    Placement {
                        position: [-72., 144.],
                        horizontal: false,
                        color: Some(5),
                    },
                )]
                .into_iter()
                .collect(),
                front: [(bay, [4., 640.])].into_iter().collect(),
                face: ProjectFace::Front,
                split: Some(ProjectSplit::Stacked),
                ..ProjectLayout::default()
            },
        };
        let directory = test_directory();
        let path = directory.join("atelier.wirebay.json");
        project.save(&path, false).unwrap();
        let mut read = Project::load(&path).unwrap();
        assert_eq!(read.revision().unwrap(), project.revision().unwrap());
        assert_eq!(read.document.cables, project.document.cables);
        assert_eq!(read.document.attached(&top), Some(front));
        assert_eq!(
            read.document.normal_mode(bay, 3),
            Some(NormalMode::HalfNormal)
        );
        assert_eq!(
            read.document.patch_label(&send).unwrap().label,
            "Départ insert"
        );
        assert_eq!(read.sources, project.sources);
        assert_eq!(read.tests[0].name, "Essai d’écoute");
        assert_eq!(read.tests[0].via[0].end, send);
        assert!(read.document.install_patchbay(1).unwrap() > retired_unit);
        assert!(
            read.document
                .connect(End::new(bay, "rear-top-1"), End::new(bay, "rear-bottom-4"))
                .unwrap()
                > retired
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_replacement_and_tampered_files_preserve_integrity() {
        let project = Project {
            document: Document::studio(),
            sources: Vec::new(),
            tests: Vec::new(),
            layout: ProjectLayout::default(),
        };
        let directory = test_directory();
        let path = directory.join("atelier.wirebay.json");
        project.save(&path, false).unwrap();
        let original = fs::read(&path).unwrap();
        assert!(project.save(&path, false).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        let corrupted_path = directory.join("corrompu.json");
        let original: serde_json::Value = serde_json::from_slice(&original).unwrap();

        let mut legacy = original.clone();
        legacy["schema_version"] = 1.into();
        let console = reference_unit("CR1604");
        let instances = legacy["instances"].as_array_mut().unwrap();
        let old_model = instances
            .iter_mut()
            .find(|row| row[0] == console.0)
            .unwrap();
        old_model[1]["definition"]
            .as_object_mut()
            .unwrap()
            .remove("series_inserts");
        fs::write(&corrupted_path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let migrated = Project::load(&corrupted_path).unwrap();
        assert!(migrated.document.presets().is_empty());
        assert!(migrated.document.stock.is_empty());
        assert_eq!(migrated.document.cables.len(), 82);
        assert_eq!(
            migrated
                .document
                .device(console)
                .unwrap()
                .series_inserts
                .len(),
            10
        );

        let mut bad = original.clone();
        bad["schema_version"] = 99.into();
        fs::write(&corrupted_path, serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(Project::load(&corrupted_path)
            .err()
            .unwrap()
            .contains("Version"));

        let mut bad = original.clone();
        bad["cables"][1] = bad["cables"][0].clone();
        fs::write(&corrupted_path, serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(Project::load(&corrupted_path)
            .err()
            .unwrap()
            .contains("double"));

        let mut bad = original.clone();
        bad["cables"][0][1]["a"]["socket"] = "fantôme".into();
        fs::write(&corrupted_path, serde_json::to_vec(&bad).unwrap()).unwrap();
        assert!(Project::load(&corrupted_path)
            .err()
            .unwrap()
            .contains("Prise inconnue"));

        let mut invalid = project;
        invalid.document.cables.get_mut(&1).unwrap().color = Some(usize::MAX);
        assert!(invalid.save(&path, true).is_err());
        assert_eq!(Project::load(&path).unwrap().document.cables.len(), 82);
        fs::remove_dir_all(directory).unwrap();
    }
}
