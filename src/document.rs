//! Physical identities. Positions, selection and X11 resources live elsewhere.
mod address;
pub mod bay;
mod definition;
mod fixtures;
pub mod inventory;
pub mod multipair;
mod presets;
pub mod project;
mod rows;
mod stikbay;
mod units;
use crate::instance::{Instance, UnitId};
pub use address::canonical_patch_alias;
pub use fixtures::reference_unit;
pub use presets::PatchState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
pub use units::RemovedUnit;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Role {
    Input,
    Output,
    Passive,
    Insert,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Socket {
    pub group: String,
    pub id: String,
    pub label: String,
    pub connector: String,
    pub role: Role,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectorKind {
    Trs,
    Ts,
    XlrFemale,
    XlrMale,
    Rca,
    Unknown,
}
impl ConnectorKind {
    pub fn from_name(name: &str) -> Self {
        match name.to_ascii_uppercase().as_str() {
            "TRS" => Self::Trs,
            "TS" => Self::Ts,
            "XLRF" => Self::XlrFemale,
            "XLRM" => Self::XlrMale,
            name if name.starts_with("RCA") => Self::Rca,
            _ => Self::Unknown,
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Self::Trs => "TRS",
            Self::Ts => "TS",
            Self::XlrFemale => "XLR-F",
            Self::XlrMale => "XLR-M",
            Self::Rca => "RCA",
            Self::Unknown => "?",
        }
    }
}
impl Socket {
    pub fn connector_kind(&self) -> ConnectorKind {
        ConnectorKind::from_name(&self.connector)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Definition {
    #[serde(default)]
    pub last_socket_serial: u32,
    #[serde(default)]
    pub relations: Vec<crate::model_relation::Relation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series_inserts: Vec<crate::model_relation::SeriesInsert>,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub manufacturer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_units: Option<u8>,
    pub sockets: Vec<Socket>,
}
impl Definition {
    pub fn new(name: &'static str) -> Self {
        Self {
            last_socket_serial: 0,
            name: name.into(),
            manufacturer: String::new(),
            panel_units: None,
            relations: vec![],
            series_inserts: vec![],
            sockets: Vec::new(),
        }
    }
    fn socket(
        &mut self,
        id: impl Into<String>,
        label: impl Into<String>,
        connector: &str,
        role: Role,
    ) -> &mut Socket {
        self.sockets.push(Socket {
            group: match role {
                Role::Input => "Entrees",
                Role::Output => "Sorties",
                Role::Insert => "Inserts",
                Role::Passive => "Jacks",
            }
            .into(),
            id: id.into(),
            label: label.into(),
            connector: connector.into(),
            role,
        });
        self.sockets.last_mut().unwrap()
    }
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Serialize, Deserialize)]
pub struct End {
    pub unit: UnitId,
    pub socket: String,
}
impl End {
    pub fn is_front(&self) -> bool {
        self.socket.starts_with("front-")
    }

    pub fn new(unit: impl Into<UnitId>, socket: impl Into<String>) -> Self {
        Self {
            unit: unit.into(),
            socket: socket.into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Studio,
    Demo,
    Stress,
    Session,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Plug {
    XlrMale,
    XlrFemale,
    Trs,
    Ts,
    Rca,
    Unknown,
}
impl Plug {
    pub fn balanced(self) -> bool {
        matches!(self, Self::Trs | Self::XlrFemale | Self::XlrMale)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::XlrMale => "XLR male",
            Self::XlrFemale => "XLR femelle",
            Self::Trs => "Jack TRS",
            Self::Ts => "Jack TS",
            Self::Rca => "RCA",
            Self::Unknown => "Fiche inconnue",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Evidence {
    Confirmed,
    Inferred,
    Unknown,
}
impl Evidence {
    pub fn label(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmee",
            Self::Inferred => "deduite",
            Self::Unknown => "a verifier",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Termination {
    pub plug: Plug,
    pub evidence: Evidence,
}
impl Termination {
    fn inferred(socket: &Socket) -> Self {
        let (plug, evidence) = match socket.connector_kind() {
            ConnectorKind::XlrFemale => (Plug::XlrMale, Evidence::Inferred),
            ConnectorKind::XlrMale => (Plug::XlrFemale, Evidence::Inferred),
            ConnectorKind::Trs => (Plug::Trs, Evidence::Inferred),
            ConnectorKind::Ts => (Plug::Ts, Evidence::Inferred),
            ConnectorKind::Rca => (Plug::Rca, Evidence::Unknown),
            ConnectorKind::Unknown => (Plug::Unknown, Evidence::Unknown),
        };
        Self { plug, evidence }
    }
    fn fits(self, socket: &Socket) -> bool {
        let required = Self::inferred(socket).plug;
        self.plug == Plug::Unknown
            || required == Plug::Unknown
            || self.plug == required
            || self.mono_in_trs(socket)
    }
    pub fn mono_in_trs(self, socket: &Socket) -> bool {
        self.plug == Plug::Ts
            && socket.connector_kind() == ConnectorKind::Trs
            && socket.role != Role::Insert
    }
    pub fn label(self) -> String {
        format!("{} / {}", self.plug.label(), self.evidence.label())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InsertY {
    pub return_end: End,
    pub return_plug: Termination,
}
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum DistributionPinout {
    BalancedMono,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistributionY {
    pub branch: End,
    pub plug: Termination,
    pub pinout: DistributionPinout,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertConductor {
    TipSend,
    RingReturn,
}
#[derive(Clone, Copy)]
pub enum InsertTerminal {
    Insert,
    Send,
    Return,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalPath<'a> {
    pub from: &'a End,
    pub to: &'a End,
    pub conductor: InsertConductor,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    pub group: String,
    pub length_mm: Option<u32>,
    pub origin: Origin,
    pub color: Option<usize>,
    pub a: End,
    pub b: End,
    pub plug_a: Termination,
    pub plug_b: Termination,
    pub insert_y: Option<InsertY>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distribution_y: Option<DistributionY>,
}
impl Cable {
    pub const COLOR_COUNT: usize = 4;
    pub fn is_front(&self) -> bool {
        self.a.is_front() || self.b.is_front()
    }

    pub fn is_cross_face(&self) -> bool {
        self.a.is_front() != self.b.is_front()
    }

    pub fn ends(&self) -> impl Iterator<Item = &End> {
        [Some(&self.a), Some(&self.b), self.third_end()]
            .into_iter()
            .flatten()
    }
    pub fn third_end(&self) -> Option<&End> {
        self.insert_y
            .as_ref()
            .map(|y| &y.return_end)
            .or_else(|| self.distribution_y.as_ref().map(|y| &y.branch))
    }

    pub fn insert_paths(&self) -> Option<[LogicalPath<'_>; 2]> {
        let y = self.insert_y.as_ref()?;
        Some([
            LogicalPath {
                from: &self.a,
                to: &self.b,
                conductor: InsertConductor::TipSend,
            },
            LogicalPath {
                from: &y.return_end,
                to: &self.a,
                conductor: InsertConductor::RingReturn,
            },
        ])
    }
    pub fn termination_at(&self, end: &End) -> Option<Termination> {
        if self.a == *end {
            Some(self.plug_a)
        } else if self.b == *end {
            Some(self.plug_b)
        } else {
            self.insert_y
                .as_ref()
                .filter(|y| y.return_end == *end)
                .map(|y| y.return_plug)
                .or_else(|| {
                    self.distribution_y
                        .as_ref()
                        .filter(|y| y.branch == *end)
                        .map(|y| y.plug)
                })
        }
    }
    fn replace_end(&mut self, from: &End, to: End) {
        if self.a == *from {
            self.a = to;
        } else if self.b == *from {
            self.b = to;
        } else if let Some(y) = &mut self.insert_y {
            if y.return_end == *from {
                y.return_end = to;
            }
        } else if let Some(y) = &mut self.distribution_y {
            if y.branch == *from {
                y.branch = to;
            }
        }
    }
}
pub const BAYS: [&str; 3] = ["PB-01", "PB-02", "PB-03"];
const SAMSON_PAIRS: usize = 24;
const HARDWARE: [(&str, &str); 13] = [
    ("CR1604", "Mackie CR1604"),
    ("UMC1820", "Behringer UMC1820"),
    ("OCTOPRE", "Focusrite OctoPre"),
    ("DL241", "Drawmer DL241"),
    ("DPR404", "BSS DPR404"),
    ("DPR504", "BSS DPR504"),
    ("3630", "Alesis 3630"),
    ("PRE73", "Golden Age PRE-73"),
    ("MICROVERB", "Alesis MicroVerb"),
    ("5050", "TL Audio 5050"),
    ("231SP", "SCV 231SP"),
    ("112MK2", "Tascam 112 MKII"),
    ("SVP01", "Audolici SVP-01"),
];
#[derive(Clone, Default)]
pub struct Document {
    instances: BTreeMap<UnitId, Instance>,
    presets: BTreeMap<String, PatchState>,
    stock: BTreeMap<inventory::CableSpec, u32>,
    multipairs: BTreeMap<u32, multipair::Multipair>,
    last_multipair: u32,
    next_unit: u32,
    next_bay: u32,
    pub cables: BTreeMap<u32, Cable>,
    pub patch_label_overrides: BTreeMap<End, PatchLabelOverride>,
    normal_modes: BTreeMap<(UnitId, usize), NormalMode>,
    next: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NormalMode {
    Thru,
    HalfNormal,
    Normal,
    Parallel,
    RearSplit,
}

impl NormalMode {
    pub fn abbreviation(self) -> &'static str {
        match self {
            Self::Thru => "T",
            Self::HalfNormal => "HN",
            Self::Normal => "N",
            Self::Parallel => "P",
            Self::RearSplit => "S",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Thru => "Thru",
            Self::HalfNormal => "Half-normal",
            Self::Normal => "Normal",
            Self::Parallel => "Parallèle",
            Self::RearSplit => "Split arrière",
        }
    }
}

impl crate::instance::BayWiring {
    pub fn normal_modes(self) -> &'static [NormalMode] {
        use NormalMode::*;
        match self {
            Self::SwitchedTrs => &[Thru, HalfNormal, Normal],
            Self::NormalHalfTrs => &[HalfNormal, Normal],
            Self::HalfThruTrs => &[Thru, HalfNormal],
            Self::Px2000 => &[Thru, HalfNormal, Normal, Parallel],
            Self::NeutrikTrs => &[HalfNormal, RearSplit],
            Self::XlrFeedthrough => &[],
        }
    }

    /// The physical rear-row contact. Unknown modes only yield a confirmed state
    /// if every hardware-supported setting has the same continuity.
    pub fn rear_contact(
        self,
        mode: Option<NormalMode>,
        ft: bool,
        fb: bool,
        rt: bool,
    ) -> Option<bool> {
        let state = |mode| match mode {
            NormalMode::Thru => false,
            NormalMode::HalfNormal => !fb,
            NormalMode::Normal => !ft && !fb,
            NormalMode::Parallel => true,
            NormalMode::RearSplit => !rt,
        };
        let modes = self.normal_modes();
        if let Some(mode) = mode {
            return modes.contains(&mode).then(|| state(mode));
        }
        let first = state(*modes.first()?);
        modes
            .iter()
            .all(|&mode| state(mode) == first)
            .then_some(first)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchColor {
    Teal,
    Amber,
    Violet,
    Blue,
    Palette(u8),
}
impl PatchColor {
    pub fn rgb(self) -> u32 {
        match self {
            Self::Teal => 0x8dd3c1,
            Self::Amber => 0xffbc66,
            Self::Violet => 0xc6abcd,
            Self::Blue => 0x9ebde3,
            Self::Palette(n) => [0x8dd3c1, 0xffbc66, 0xc6abcd, 0x9ebde3]
                .get(n as usize)
                .copied()
                .unwrap_or(0x8dd3c1),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchLabelOverride {
    pub label: String,
    pub group: String,
    pub color: PatchColor,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchLabel {
    pub label: String,
    pub group: String,
    pub color: PatchColor,
    pub peer: UnitId,
    pub automatic: bool,
}
pub struct PatchBadge<'a> {
    pub role: &'a str,
    pub group: &'a str,
    pub color: PatchColor,
    pub peer: UnitId,
    pub automatic: bool,
}

pub struct CabledPorts<'a> {
    document: &'a Document,
    cords: HashMap<&'a End, (u32, &'a Cable)>,
}

impl CabledPorts<'_> {
    pub fn occupied(&self, end: &End) -> bool {
        self.cords.contains_key(end)
    }

    pub fn attached(&self, end: &End) -> Option<u32> {
        self.cords.get(end).map(|&(id, _)| id)
    }

    pub fn normal_continuity(&self, unit: UnitId, pair: usize) -> Option<bool> {
        self.document
            .resolve_normal_contact(unit, pair, |end| self.occupied(end))
    }

    pub fn patch_badge(&self, end: &End) -> Option<PatchBadge<'_>> {
        if !self.document.is_bay(end.unit) {
            return None;
        }
        let rear;
        let end = if let Some(position) = end.socket.strip_prefix("front-") {
            rear = End::new(end.unit, format!("rear-{position}"));
            &rear
        } else {
            end
        };
        self.document
            .badge_from(end, self.cords.get(end).map(|&(_, cable)| cable))
    }
}

impl Document {
    pub fn cabled_ports(&self) -> CabledPorts<'_> {
        let mut cords = HashMap::with_capacity(self.cables.len().saturating_mul(2));
        for (&id, cable) in &self.cables {
            cords.extend(cable.ends().map(|end| (end, (id, cable))));
        }
        CabledPorts {
            document: self,
            cords,
        }
    }

    pub fn normal_mode(&self, unit: UnitId, pair: usize) -> Option<NormalMode> {
        self.normal_modes.get(&(unit, pair)).copied()
    }

    pub fn set_normal_mode(&mut self, unit: UnitId, pair: usize, mode: Option<NormalMode>) -> bool {
        if !(1..=self.patch_pairs(unit)).contains(&pair)
            || self.bay_wiring(unit).is_none_or(|wiring| {
                !wiring.switched()
                    || mode.is_some_and(|mode| !wiring.normal_modes().contains(&mode))
            })
        {
            return false;
        }
        if let Some(mode) = mode {
            self.normal_modes.insert((unit, pair), mode);
        } else {
            self.normal_modes.remove(&(unit, pair));
        }
        true
    }

    /// Continuity from Rear Top to Rear Bottom. Insertion alone opens the
    /// contact, even if the other end of the front cord carries no signal.
    pub fn normal_continuity(&self, unit: UnitId, pair: usize) -> Option<bool> {
        self.resolve_normal_contact(unit, pair, |end| self.occupied(end))
    }

    fn resolve_normal_contact(
        &self,
        unit: UnitId,
        pair: usize,
        plugged: impl Fn(&End) -> bool,
    ) -> Option<bool> {
        if !self.has_normalisation(unit) || !(1..=self.patch_pairs(unit)).contains(&pair) {
            return None;
        }
        let wiring = self.bay_wiring(unit)?;
        let occupied = |id| plugged(&End::new(unit, format!("{id}-{pair}")));
        wiring.rear_contact(
            self.normal_mode(unit, pair),
            occupied("front-top"),
            occupied("front-bottom"),
            wiring == crate::instance::BayWiring::NeutrikTrs && occupied("rear-top"),
        )
    }

    pub fn unit_patch_color(&self, unit: UnitId) -> PatchColor {
        match self.alias(unit) {
            "CR1604" | "DPR404" => PatchColor::Teal,
            "DL241" | "OCTOPRE" => PatchColor::Amber,
            "3630" | "UMC1820" => PatchColor::Violet,
            _ => PatchColor::Blue,
        }
    }
    pub fn patch_label(&self, end: &End) -> Option<PatchLabel> {
        if !self.is_bay(end.unit) || self.socket(end).is_none() {
            return None;
        }
        if let Some(position) = end.socket.strip_prefix("front-") {
            return self.patch_label(&End::new(end.unit, format!("rear-{position}")));
        }
        let badge = self.badge_from(end, self.attached(end).map(|id| &self.cables[&id]))?;
        Some(self.label_from_badge(badge))
    }

    pub fn automatic_patch_label(&self, end: &End) -> Option<PatchLabel> {
        let cable = &self.cables[&self.attached(end)?];
        self.automatic_badge(end, cable)
            .map(|badge| self.label_from_badge(badge))
    }

    pub fn automatic_patch_badge<'a>(
        &'a self,
        end: &End,
        cabled: &'a CabledPorts<'a>,
    ) -> Option<PatchBadge<'a>> {
        self.automatic_badge(end, cabled.cords.get(end)?.1)
    }

    fn label_from_badge(&self, badge: PatchBadge<'_>) -> PatchLabel {
        PatchLabel {
            label: if badge.automatic {
                format!("{} {}", self.alias(badge.peer), badge.role)
            } else {
                badge.role.into()
            },
            group: badge.group.into(),
            color: badge.color,
            peer: badge.peer,
            automatic: badge.automatic,
        }
    }

    fn badge_from(&self, end: &End, cable: Option<&Cable>) -> Option<PatchBadge<'_>> {
        let peer = cable.and_then(|cable| cable.ends().find(|candidate| *candidate != end));
        if let Some(value) = self.patch_label_overrides.get(end) {
            return Some(PatchBadge {
                role: &value.label,
                group: &value.group,
                color: value.color,
                peer: peer.map_or(end.unit, |peer| peer.unit),
                automatic: false,
            });
        }
        self.automatic_badge(end, cable?)
    }

    fn automatic_badge(&self, end: &End, cable: &Cable) -> Option<PatchBadge<'_>> {
        let peer = cable.ends().find(|candidate| *candidate != end)?;
        let socket = self.socket(peer)?;
        Some(PatchBadge {
            role: &socket.label,
            group: &socket.group,
            color: self.unit_patch_color(peer.unit),
            peer: peer.unit,
            automatic: true,
        })
    }
    pub fn socket(&self, end: &End) -> Option<&Socket> {
        self.device(end.unit)?
            .sockets
            .iter()
            .find(|p| p.id == end.socket)
    }
    pub fn occupied(&self, end: &End) -> bool {
        self.cables
            .values()
            .any(|c| c.ends().any(|candidate| candidate == end))
    }
    pub fn connect(&mut self, a: End, b: End) -> Result<u32, &'static str> {
        self.validate_link(&a, &b, None)?;
        self.ensure_cable_ids(1)?;
        Ok(self.insert(a, b))
    }

    fn ensure_cable_ids(&self, count: usize) -> Result<(), &'static str> {
        u32::try_from(count)
            .ok()
            .and_then(|n| self.next.checked_add(n))
            .map(|_| ())
            .ok_or("Numerotation des cordons epuisee")
    }
    fn insert(&mut self, a: End, b: End) -> u32 {
        let plug_a = Termination::inferred(self.socket(&a).unwrap());
        let plug_b = Termination::inferred(self.socket(&b).unwrap());
        self.next += 1;
        self.cables.insert(
            self.next,
            Cable {
                group: String::new(),
                length_mm: None,
                a,
                b,
                plug_a,
                plug_b,
                insert_y: None,
                distribution_y: None,
                color: None,
                origin: Origin::Session,
            },
        );
        self.next
    }
    pub fn attached(&self, e: &End) -> Option<u32> {
        self.cables
            .iter()
            .find(|(_, c)| c.ends().any(|candidate| candidate == e))
            .map(|(&id, _)| id)
    }
    fn validate_link(&self, a: &End, b: &End, except: Option<u32>) -> Result<(), &'static str> {
        self.validate_link_shape(a, b)?;
        if [a, b]
            .iter()
            .any(|e| self.attached(e).is_some_and(|id| Some(id) != except))
        {
            return Err("Prise occupee");
        }
        Ok(())
    }

    fn validate_link_shape(&self, a: &End, b: &End) -> Result<(), &'static str> {
        let first = self.socket(a).ok_or("Prise inconnue")?;
        let second = self.socket(b).ok_or("Prise inconnue")?;
        if a == b {
            return Err("Meme prise");
        }
        if first.role == second.role && matches!(first.role, Role::Input | Role::Output) {
            return Err("Roles incompatibles");
        }
        Ok(())
    }
    pub fn cable_color_owner(&self, cable: &Cable) -> UnitId {
        let a = &cable.a;
        let b = &cable.b;
        let output = |end: &End| {
            self.socket(end)
                .is_some_and(|socket| socket.role == Role::Output)
        };
        match (self.is_bay(a.unit), self.is_bay(b.unit)) {
            (false, true) => a.unit,
            (true, false) => b.unit,
            (false, false) if output(a) != output(b) => {
                if output(a) {
                    a.unit
                } else {
                    b.unit
                }
            }
            _ => a.unit.min(b.unit),
        }
    }

    pub fn validate_drop(&self, from: &End, to: &End) -> Result<(), &'static str> {
        if let Some(id) = self.attached(from) {
            if from != to && self.occupied(to) {
                return Err("Prise occupee");
            }
            self.validate_repatch_shape(id, from, to)
        } else {
            self.validate_link(from, to, None)
        }
    }

    fn validate_repatch_shape(&self, id: u32, from: &End, to: &End) -> Result<(), &'static str> {
        let cable = &self.cables[&id];
        if to.is_front() && self.multipair_for(id).is_some() {
            return Err("Les voies de multipaire restent à l’arrière");
        }
        if from == to {
            return Err("Prise d'origine");
        }
        if cable.insert_y.is_some() {
            let position = if &cable.a == from {
                InsertTerminal::Insert
            } else if &cable.b == from {
                InsertTerminal::Send
            } else {
                InsertTerminal::Return
            };
            self.validate_insert_terminal(to, position)?;
        } else if let Some(y) = &cable.distribution_y {
            self.validate_distribution_terminal(to, y.pinout)?;
        } else {
            let other = if cable.a == *from { &cable.b } else { &cable.a };
            self.validate_link_shape(other, to)?;
        }
        if !cable
            .termination_at(from)
            .unwrap()
            .fits(self.socket(to).unwrap())
        {
            return Err("Fiche differente");
        }
        Ok(())
    }

    pub fn repatch_ordered(&mut self, moves: &[(End, End)]) -> Result<Vec<u32>, &'static str> {
        use std::collections::BTreeSet;

        let current = self.cabled_ports();
        let sources: BTreeSet<_> = moves.iter().map(|(from, _)| from).collect();
        let mut ids = BTreeSet::new();
        let mut dests = BTreeSet::new();
        let mut plan = Vec::with_capacity(moves.len());
        for (from, to) in moves {
            let id = current.attached(from).ok_or("Cordon absent")?;
            if !ids.insert(id) || !dests.insert(to) {
                return Err("Prise ou cordon répété dans le déplacement");
            }
            if current.occupied(to) && !sources.contains(to) {
                return Err("Prise occupée");
            }
            self.validate_repatch_shape(id, from, to)?;
            plan.push(id);
        }
        for ((from, to), id) in moves.iter().zip(&plan) {
            self.cables
                .get_mut(id)
                .unwrap()
                .replace_end(from, to.clone());
        }
        Ok(plan)
    }
    pub fn drop_end(&mut self, from: &End, to: End) -> Result<u32, &'static str> {
        self.validate_drop(from, &to)?;
        if let Some(id) = self.attached(from) {
            self.cables.get_mut(&id).unwrap().replace_end(from, to);

            Ok(id)
        } else {
            self.ensure_cable_ids(1)?;
            Ok(self.insert(from.clone(), to))
        }
    }
    pub fn connect_insert_y(
        &mut self,
        insert: End,
        send: End,
        return_end: End,
    ) -> Result<u32, &'static str> {
        self.validate_insert_terminal(&insert, InsertTerminal::Insert)?;
        self.validate_insert_terminal(&send, InsertTerminal::Send)?;
        self.validate_insert_terminal(&return_end, InsertTerminal::Return)?;
        if insert == send || insert == return_end || send == return_end {
            return Err("Prises distinctes requises");
        }
        if [&insert, &send, &return_end]
            .into_iter()
            .any(|end| self.occupied(end))
        {
            return Err("Prise occupee");
        }
        self.ensure_cable_ids(1)?;
        self.next += 1;
        let confirmed = |plug| Termination {
            plug,
            evidence: Evidence::Confirmed,
        };
        self.cables.insert(
            self.next,
            Cable {
                group: String::new(),
                length_mm: None,
                origin: Origin::Session,
                color: None,
                a: insert,
                b: send,
                plug_a: confirmed(Plug::Trs),
                plug_b: confirmed(Plug::Ts),
                insert_y: Some(InsertY {
                    return_end,
                    return_plug: confirmed(Plug::Ts),
                }),
                distribution_y: None,
            },
        );
        Ok(self.next)
    }
    pub fn validate_distribution_terminal(
        &self,
        end: &End,
        pinout: DistributionPinout,
    ) -> Result<Termination, &'static str> {
        if end.is_front() {
            return Err("Distribution Y réservée aux prises arrière");
        }
        let socket = self.socket(end).ok_or("Prise inconnue")?;
        if socket.role == Role::Insert {
            return Err("Utiliser un Y d’insert pour cette prise");
        }
        let plug = Termination::inferred(socket);
        if pinout == DistributionPinout::BalancedMono && !plug.plug.balanced() {
            return Err("Le Y symétrique mono exige une fiche TRS ou XLR");
        }
        Ok(plug)
    }

    pub fn connect_distribution_y(
        &mut self,
        [a, b, branch]: [End; 3],
        pinout: DistributionPinout,
    ) -> Result<u32, &'static str> {
        if a == b || a == branch || b == branch {
            return Err("Trois prises distinctes requises");
        }
        if [&a, &b, &branch].into_iter().any(|end| self.occupied(end)) {
            return Err("Prise occupée");
        }
        let plug_a = self.validate_distribution_terminal(&a, pinout)?;
        let plug_b = self.validate_distribution_terminal(&b, pinout)?;
        let plug = self.validate_distribution_terminal(&branch, pinout)?;
        self.ensure_cable_ids(1)?;
        self.next += 1;
        self.cables.insert(
            self.next,
            Cable {
                group: String::new(),
                length_mm: None,
                origin: Origin::Session,
                color: None,
                a,
                b,
                plug_a,
                plug_b,
                insert_y: None,
                distribution_y: Some(DistributionY {
                    branch,
                    plug,
                    pinout,
                }),
            },
        );
        Ok(self.next)
    }
    pub fn validate_insert_terminal(
        &self,
        end: &End,
        position: InsertTerminal,
    ) -> Result<(), &'static str> {
        if end.is_front() {
            return Err("Insert Y reserve aux prises arriere");
        }
        let socket = self.socket(end).ok_or("Prise inconnue")?;
        let kind = socket.connector_kind();
        if matches!(position, InsertTerminal::Insert) {
            return if socket.role == Role::Insert && kind == ConnectorKind::Trs {
                Ok(())
            } else {
                Err("Insert TRS requis")
            };
        }
        if !matches!(kind, ConnectorKind::Ts | ConnectorKind::Trs) {
            return Err("Fiche TS incompatible");
        }
        match (position, socket.role) {
            (_, Role::Passive)
            | (InsertTerminal::Send, Role::Input)
            | (InsertTerminal::Return, Role::Output) => Ok(()),
            (InsertTerminal::Send, _) => Err("Send : choisir une entree ou une prise passive"),
            _ => Err("Return : choisir une sortie ou une prise passive"),
        }
    }

    pub fn jack_warning(&self, id: u32) -> bool {
        self.cables.get(&id).is_some_and(|cable| {
            cable.ends().any(|end| {
                cable
                    .termination_at(end)
                    .zip(self.socket(end))
                    .is_some_and(|(plug, socket)| plug.mono_in_trs(socket))
            })
        })
    }
    pub fn plan_range(
        &self,
        src: &[End],
        start: &End,
        skip: bool,
    ) -> Result<(Vec<End>, usize), &'static str> {
        let pairs = self.patch_pairs(start.unit);
        if src.is_empty() || pairs == 0 {
            return Err("Choisir une rangee de patchbay");
        }
        let (row, n) = start
            .socket
            .rsplit_once('-')
            .ok_or("Prise arriere requise")?;
        if !matches!(row, "rear-top" | "rear-bottom") {
            return Err("Rangee arriere requise");
        }
        let first: usize = n.parse().map_err(|_| "Numero de prise invalide")?;
        if !(1..=pairs).contains(&first) {
            return Err("Numero de prise invalide");
        }
        if src.iter().any(End::is_front) {
            return Err("Prises arriere requises");
        }
        let cabled = self.cabled_ports();
        let mut dest = Vec::new();
        let mut skipped = 0;
        for i in first..=pairs {
            let e = End::new(start.unit, format!("{row}-{i}"));
            if cabled.occupied(&e) && skip {
                skipped += 1;
                continue;
            }
            dest.push(e);
            if dest.len() == src.len() {
                self.validate_ordered_connections(src, &dest)?;
                return Ok((dest, skipped));
            }
        }
        Err("Pas assez de points disponibles dans la rangee")
    }
    pub fn connect_range(
        &mut self,
        src: &[End],
        start: &End,
        skip: bool,
    ) -> Result<Vec<u32>, &'static str> {
        let (dest, _) = self.plan_range(src, start, skip)?;
        self.connect_ordered(src, &dest)
    }

    pub fn validate_ordered_connections(
        &self,
        src: &[End],
        dest: &[End],
    ) -> Result<(), &'static str> {
        if src.is_empty() || src.len() != dest.len() {
            return Err("Nombre de départs et d’arrivées différent");
        }
        let cabled = self.cabled_ports();
        let mut seen = std::collections::BTreeSet::new();
        for (a, b) in src.iter().zip(dest) {
            self.validate_link_shape(a, b)?;
            for end in [a, b] {
                if !seen.insert(end) {
                    return Err("Prise répétée dans le câblage");
                }
                if cabled.occupied(end) {
                    return Err("Prise occupée");
                }
            }
        }
        self.ensure_cable_ids(src.len())
    }

    pub fn connect_ordered(&mut self, src: &[End], dest: &[End]) -> Result<Vec<u32>, &'static str> {
        self.validate_ordered_connections(src, dest)?;
        Ok(src
            .iter()
            .cloned()
            .zip(dest.iter().cloned())
            .map(|(a, b)| self.insert(a, b))
            .collect())
    }
}

#[cfg(test)]
#[test]
fn samson_normal_continuity_follows_front_occupancy() {
    let bay = crate::document::reference_unit("PB-01");
    for (mode, expected) in [
        (NormalMode::Thru, [false, false, false, false]),
        (NormalMode::HalfNormal, [true, true, false, false]),
        (NormalMode::Normal, [true, false, false, false]),
    ] {
        for (mask, continuity) in expected.into_iter().enumerate() {
            let mut doc = Document::studio();
            assert_eq!(doc.normal_continuity(bay, 1), None);
            doc.set_normal_mode(bay, 1, Some(mode));
            for (bit, row) in ["top", "bottom"].into_iter().enumerate() {
                if mask & (1 << bit) != 0 {
                    doc.connect(
                        End::new(bay, format!("front-{row}-1")),
                        End::new(
                            crate::document::reference_unit("PB-02"),
                            format!("front-{row}-24"),
                        ),
                    )
                    .unwrap();
                }
            }
            assert_eq!(doc.normal_continuity(bay, 1), Some(continuity));
            assert_eq!(doc.normal_continuity(bay, 2), None);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn studio_integrity() {
        let mut d = Document::studio();
        assert_eq!(d.cables.len(), 82);
        for u in d.units() {
            let dev = d.device(u).unwrap();
            assert_eq!(
                dev.sockets.len(),
                dev.sockets
                    .iter()
                    .map(|s| &s.id)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            );
        }
        assert_eq!(
            d.device(crate::document::reference_unit("PB-01"))
                .unwrap()
                .sockets
                .len(),
            96
        );
        let cr = d.device(crate::document::reference_unit("CR1604")).unwrap();
        assert_eq!(cr.sockets.len(), 53);
        assert_eq!(cr.relations.len(), 96);
        assert!(cr
            .relations
            .iter()
            .all(|r| !r.enabled && !r.condition.is_empty()));
        assert!(cr
            .relations
            .iter()
            .any(|r| r.from == "mic6" && r.to == "alt4"));
        assert!(!cr
            .relations
            .iter()
            .any(|r| r.from == "return4L" && r.to == "mainR"));
        cr.validate().unwrap();
        let a = End::new(crate::document::reference_unit("PB-01"), "rear-top-2");
        let id = d
            .connect(
                a.clone(),
                End::new(crate::document::reference_unit("CR1604"), "return1L"),
            )
            .unwrap();
        assert!(d
            .connect(
                a.clone(),
                End::new(crate::document::reference_unit("CR1604"), "return1R")
            )
            .is_err());
        d.cables.remove(&id);
        assert!(
            d.connect(
                a,
                End::new(crate::document::reference_unit("CR1604"), "return1R")
            )
            .unwrap()
                > id
        );
    }

    #[test]
    fn physical_plugs_keep_gender_evidence_and_guard_repatch() {
        let mut d = Document::studio();
        assert_eq!(ConnectorKind::from_name("TRS"), ConnectorKind::Trs);
        assert_eq!(ConnectorKind::from_name("TS"), ConnectorKind::Ts);
        assert_eq!(ConnectorKind::from_name("XLRF"), ConnectorKind::XlrFemale);
        assert_eq!(ConnectorKind::from_name("XLRM"), ConnectorKind::XlrMale);
        assert_eq!(
            ConnectorKind::from_name("RCA (genre a verifier)"),
            ConnectorKind::Rca
        );
        assert_eq!(ConnectorKind::from_name("Jack 1/4"), ConnectorKind::Unknown);
        let socket = |unit: &str, id: &str| d.socket(&End::new(reference_unit(unit), id)).unwrap();
        assert_eq!(
            Termination::inferred(socket("DL241", "in1")),
            Termination {
                plug: Plug::XlrMale,
                evidence: Evidence::Inferred
            }
        );
        assert_eq!(
            Termination::inferred(socket("DL241", "out1")).plug,
            Plug::XlrFemale
        );
        assert_eq!(
            Termination::inferred(socket("OCTOPRE", "in1")).plug,
            Plug::Trs
        );
        assert_eq!(
            Termination::inferred(socket("MICROVERB", "in1")).plug,
            Plug::Ts
        );
        let rca = d
            .units()
            .flat_map(|unit| d.device(unit).unwrap().sockets.iter())
            .find(|socket| socket.connector.starts_with("RCA"))
            .unwrap();
        assert_eq!(
            Termination::inferred(rca),
            Termination {
                plug: Plug::Rca,
                evidence: Evidence::Unknown
            }
        );
        assert_eq!(
            Termination {
                plug: Plug::Trs,
                evidence: Evidence::Confirmed
            }
            .evidence,
            Evidence::Confirmed
        );

        let from = End::new(crate::document::reference_unit("DL241"), "in1");
        let id = d.attached(&from).unwrap();
        let compatible = End::new(crate::document::reference_unit("PRE73"), "in2");
        assert!(d.validate_drop(&from, &compatible).is_ok());
        let incompatible = d
            .units()
            .flat_map(|unit| {
                d.device(unit)
                    .unwrap()
                    .sockets
                    .iter()
                    .filter(|socket| socket.connector == "XLRM")
                    .map(move |socket| End::new(unit, &socket.id))
            })
            .find(|end| !d.occupied(end))
            .unwrap();
        let before = d.cables.clone();
        assert_eq!(d.drop_end(&from, incompatible), Err("Fiche differente"));
        assert_eq!(d.cables, before);
        assert_eq!(d.attached(&from), Some(id));
        d.drop_end(&from, compatible.clone()).unwrap();
        assert_eq!(d.attached(&compatible), Some(id));
        assert_eq!(d.cables[&id].plug_a.evidence, Evidence::Inferred);
    }

    #[test]
    fn insert_y_is_one_physical_cable_with_two_logical_paths() {
        let mut d = Document::studio();
        let insert = End::new(crate::document::reference_unit("CR1604"), "busL");
        let send = End::new(crate::document::reference_unit("MICROVERB"), "in1");
        let return_end = End::new(crate::document::reference_unit("MICROVERB"), "out1");
        let id = d
            .connect_insert_y(insert.clone(), send.clone(), return_end.clone())
            .unwrap();
        assert_eq!(d.cables.len(), 83);
        assert_eq!(d.attached(&insert), Some(id));
        assert_eq!(d.attached(&send), Some(id));
        assert_eq!(d.attached(&return_end), Some(id));
        let cable = &d.cables[&id];
        assert_eq!(cable.plug_a.plug, Plug::Trs);
        assert_eq!(cable.plug_b.plug, Plug::Ts);
        assert_eq!(cable.insert_y.as_ref().unwrap().return_plug.plug, Plug::Ts);
        assert!(cable.ends().all(|end| d.occupied(end)));
        let paths = cable.insert_paths().unwrap();
        assert_eq!(paths[0].from, &insert);
        assert_eq!(paths[0].to, &send);
        assert_eq!(paths[0].conductor, InsertConductor::TipSend);
        assert_eq!(paths[1].from, &return_end);
        assert_eq!(paths[1].to, &insert);
        assert_eq!(paths[1].conductor, InsertConductor::RingReturn);

        let replacement = End::new(crate::document::reference_unit("MICROVERB"), "out2");
        d.drop_end(&return_end, replacement.clone()).unwrap();
        assert_eq!(d.attached(&replacement), Some(id));
        d.drop_end(
            &replacement,
            End::new(crate::document::reference_unit("PRE73"), "out1"),
        )
        .unwrap();
        assert!(d.jack_warning(id));
        let before = d.cables.clone();
        assert!(d
            .drop_end(
                &send,
                End::new(crate::document::reference_unit("MICROVERB"), "out2")
            )
            .is_err());
        assert_eq!(d.cables, before);
    }

    #[test]
    fn patch_labels_are_derived_per_row_and_can_be_overridden() {
        let mut d = Document::studio();
        let end = d
            .cables
            .values()
            .flat_map(|cable| cable.ends())
            .find(|end| d.is_bay(end.unit))
            .unwrap()
            .clone();
        let automatic = d.patch_label(&end).unwrap();
        assert!(automatic.automatic);
        assert!(automatic.label.starts_with(d.alias(automatic.peer)));
        assert!(!automatic.group.is_empty());
        d.patch_label_overrides.insert(
            end.clone(),
            PatchLabelOverride {
                label: "COMP 1 IN".into(),
                group: "DYNAMICS".into(),
                color: PatchColor::Amber,
            },
        );
        let custom = d.patch_label(&end).unwrap();
        assert_eq!(custom.label, "COMP 1 IN");
        assert_eq!(custom.group, "DYNAMICS");
        assert_eq!(custom.color, PatchColor::Amber);
        assert!(!custom.automatic);
    }
}
