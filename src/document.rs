//! Physical identities. Positions, selection and X11 resources live elsewhere.
mod fixtures;
use crate::instance::{Instance, UnitId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Role {
    Input,
    Output,
    Passive,
    Insert,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Definition {
    #[serde(default)]
    pub last_socket_serial: u32,
    #[serde(default)]
    pub relations: Vec<crate::relations::Relation>,
    pub name: String,
    pub sockets: Vec<Socket>,
}
impl Definition {
    pub fn new(name: &'static str) -> Self {
        Self {
            last_socket_serial: 0,
            name: name.into(),
            relations: vec![],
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
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct End {
    pub unit: UnitId,
    pub socket: String,
}
impl End {
    pub fn is_front(&self) -> bool {
        self.unit.is_bay() && self.socket.starts_with("front-")
    }

    pub fn new(unit: impl Into<UnitId>, socket: impl Into<String>) -> Self {
        Self {
            unit: unit.into(),
            socket: socket.into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Studio,
    Demo,
    Stress,
    Session,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Plug {
    XlrMale,
    XlrFemale,
    Trs,
    Ts,
    Rca,
    Unknown,
}
impl Plug {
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
        self.plug == Plug::Unknown || required == Plug::Unknown || self.plug == required
    }
    pub fn label(self) -> String {
        format!("{} / {}", self.plug.label(), self.evidence.label())
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct InsertY {
    pub return_end: End,
    pub return_plug: Termination,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertConductor {
    TipSend,
    RingReturn,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogicalPath<'a> {
    pub from: &'a End,
    pub to: &'a End,
    pub conductor: InsertConductor,
}
#[derive(Clone, Debug, PartialEq)]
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
}
impl Cable {
    pub fn is_front(&self) -> bool {
        self.a.is_front()
    }

    pub fn ends(&self) -> impl Iterator<Item = &End> {
        [
            Some(&self.a),
            Some(&self.b),
            self.insert_y.as_ref().map(|y| &y.return_end),
        ]
        .into_iter()
        .flatten()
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
    fn termination_at(&self, end: &End) -> Option<Termination> {
        if self.a == *end {
            Some(self.plug_a)
        } else if self.b == *end {
            Some(self.plug_b)
        } else {
            self.insert_y
                .as_ref()
                .filter(|y| y.return_end == *end)
                .map(|y| y.return_plug)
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
        }
    }
}
pub const BAYS: [&str; 3] = ["PB-01", "PB-02", "PB-03"];
pub const PATCH_PAIRS: usize = 24;
pub const HARDWARE: [(&str, &str); 13] = [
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
fn stock_units() -> impl DoubleEndedIterator<Item = &'static str> {
    BAYS.into_iter().chain(HARDWARE.iter().map(|x| x.0))
}
pub struct Document {
    instances: Vec<Instance>,
    pub names: BTreeMap<UnitId, String>,
    pub library_keys: BTreeMap<UnitId, String>,
    pub overrides: BTreeMap<UnitId, Definition>,
    definitions: BTreeMap<&'static str, Definition>,
    pub cables: BTreeMap<u32, Cable>,
    pub patch_label_overrides: BTreeMap<End, PatchLabelOverride>,
    normal_modes: BTreeMap<(UnitId, usize), NormalMode>,
    next: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormalMode {
    Thru,
    HalfNormal,
    Normal,
}

impl NormalMode {
    pub fn abbreviation(self) -> &'static str {
        match self {
            Self::Thru => "T",
            Self::HalfNormal => "HN",
            Self::Normal => "N",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Thru => "Thru",
            Self::HalfNormal => "Half-normal",
            Self::Normal => "Normal",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchColor {
    Teal,
    Amber,
    Violet,
    Blue,
}
impl PatchColor {
    pub fn rgb(self) -> u32 {
        match self {
            Self::Teal => 0x8dd3c1,
            Self::Amber => 0xffbc66,
            Self::Violet => 0xc6abcd,
            Self::Blue => 0x9ebde3,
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
impl Document {
    pub fn normal_mode(&self, unit: UnitId, pair: usize) -> Option<NormalMode> {
        self.normal_modes.get(&(unit, pair)).copied()
    }

    pub fn set_normal_mode(&mut self, unit: UnitId, pair: usize, mode: Option<NormalMode>) {
        assert!(unit.is_bay() && unit.serial == 0 && (1..=PATCH_PAIRS).contains(&pair));
        if let Some(mode) = mode {
            self.normal_modes.insert((unit, pair), mode);
        } else {
            self.normal_modes.remove(&(unit, pair));
        }
    }

    /// Continuity from Rear Top to Rear Bottom. Insertion alone opens the
    /// contact, even if the other end of the front cord carries no signal.
    pub fn normal_continuity(&self, unit: UnitId, pair: usize) -> Option<bool> {
        let front = |row| self.occupied(&End::new(unit, format!("front-{row}-{pair}")));
        Some(match self.normal_mode(unit, pair)? {
            NormalMode::Thru => false,
            NormalMode::HalfNormal => !front("bottom"),
            NormalMode::Normal => !front("top") && !front("bottom"),
        })
    }

    pub fn unit_patch_color(unit: UnitId) -> PatchColor {
        match unit.model {
            "CR1604" | "DPR404" => PatchColor::Teal,
            "DL241" | "OCTOPRE" => PatchColor::Amber,
            "3630" | "UMC1820" => PatchColor::Violet,
            _ => PatchColor::Blue,
        }
    }
    pub fn patch_label(&self, end: &End) -> Option<PatchLabel> {
        if !end.unit.is_bay() {
            return None;
        }
        if let Some(position) = end.socket.strip_prefix("front-") {
            return self.patch_label(&End::new(end.unit, format!("rear-{position}")));
        }
        let id = self.attached(end)?;
        let cable = &self.cables[&id];
        let peer = cable.ends().find(|candidate| *candidate != end)?;
        if let Some(value) = self.patch_label_overrides.get(end) {
            return Some(PatchLabel {
                label: value.label.clone(),
                group: value.group.clone(),
                color: value.color,
                peer: peer.unit,
                automatic: false,
            });
        }
        let socket = self.socket(peer)?;
        Some(PatchLabel {
            label: format!("{} {}", peer.unit, socket.label),
            group: socket.group.clone(),
            color: Self::unit_patch_color(peer.unit),
            peer: peer.unit,
            automatic: true,
        })
    }
    pub fn units(&self) -> impl DoubleEndedIterator<Item = UnitId> + '_ {
        stock_units()
            .map(UnitId::from)
            .chain(self.instances.iter().map(|i| i.id))
    }
    pub fn count(&self) -> usize {
        BAYS.len() + HARDWARE.len() + self.instances.len()
    }
    pub fn device(&self, unit: impl Into<UnitId>) -> &Definition {
        let u = unit.into();
        self.overrides
            .get(&u)
            .unwrap_or_else(|| &self.definitions[if u.is_bay() { "samson" } else { u.model }])
    }
    pub fn name(&self, u: UnitId) -> &str {
        if let Some(name) = self.names.get(&u) {
            return name;
        }
        if u.serial == 0 {
            &self.device(u).name
        } else {
            &self.instances[u.serial as usize - 1].name
        }
    }
    pub fn rename(&mut self, unit: UnitId, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || !name.bytes().all(|b| (32..127).contains(&b)) {
            return Err("Nom d'appareil vide ou non affichable".into());
        }
        if self
            .units()
            .any(|other| other != unit && self.name(other).eq_ignore_ascii_case(name))
        {
            return Err("Ce nom est deja utilise dans le parc".into());
        }
        self.names.insert(unit, name.into());
        if unit.serial != 0 {
            self.instances[unit.serial as usize - 1].name = name.into();
        }
        Ok(())
    }
    pub fn install(
        &mut self,
        model: UnitId,
        name: String,
        def: Definition,
    ) -> Result<UnitId, String> {
        if model.is_bay() {
            return Err("Choisir un modele hardware".into());
        }
        if name.trim().is_empty() || !name.bytes().all(|b| (32..127).contains(&b)) {
            return Err("Nom d'appareil vide ou non affichable".into());
        }
        if self
            .units()
            .any(|u| self.name(u).eq_ignore_ascii_case(name.trim()))
        {
            return Err("Ce nom est deja utilise dans le parc".into());
        }
        def.validate()?;
        let id = UnitId {
            model: model.model,
            serial: u32::try_from(self.instances.len() + 1).map_err(|_| "Trop d'appareils")?,
        };
        self.instances.push(Instance {
            id,
            name: name.trim().into(),
        });
        self.overrides.insert(id, def);
        Ok(id)
    }
    pub fn apply_definition(
        &mut self,
        unit: impl Into<UnitId>,
        def: Definition,
    ) -> Result<(), String> {
        let unit = unit.into();
        if unit.is_bay() {
            return Err("Definition de patchbay reservee".into());
        }
        def.validate()?;
        for c in self.cables.values() {
            for end in c.ends() {
                if end.unit != unit {
                    continue;
                }
                let old = self.socket(end).unwrap();
                let compatible = def
                    .sockets
                    .iter()
                    .any(|s| s.id == old.id && s.role == old.role && s.connector == old.connector);
                if !compatible {
                    return Err(format!("Prise cablee a conserver : {}", old.label));
                }
            }
        }
        self.overrides.insert(unit, def);
        Ok(())
    }
    pub fn socket(&self, end: &End) -> Option<&Socket> {
        self.overrides
            .get(&end.unit)
            .or_else(|| {
                if end.unit.serial != 0 {
                    return None;
                }
                self.definitions.get(if end.unit.is_bay() {
                    "samson"
                } else {
                    end.unit.model
                })
            })?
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
        Ok(self.insert(a, b))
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
        let first = self.socket(a).ok_or("Prise inconnue")?;
        let second = self.socket(b).ok_or("Prise inconnue")?;
        if a.is_front() != b.is_front() {
            return Err("Relier deux prises de la meme face");
        }
        if a == b {
            return Err("Meme prise");
        }
        if [a, b]
            .iter()
            .any(|e| self.attached(e).is_some_and(|id| Some(id) != except))
        {
            return Err("Prise occupee");
        }
        if first.role == second.role && matches!(first.role, Role::Input | Role::Output) {
            return Err("Roles incompatibles");
        }
        Ok(())
    }
    pub fn validate_drop(&self, from: &End, to: &End) -> Result<(), &'static str> {
        if from.is_front() != to.is_front() {
            return Err("Conserver la face du cordon");
        }
        if let Some(id) = self.attached(from) {
            let c = &self.cables[&id];
            let other = if c.a == *from { &c.b } else { &c.a };
            let termination = c.termination_at(from).unwrap();
            if from == to {
                return Err("Prise d'origine");
            }
            self.validate_link(other, to, Some(id))?;
            if !termination.fits(self.socket(to).unwrap()) {
                return Err("Fiche differente");
            }
            Ok(())
        } else {
            self.validate_link(from, to, None)
        }
    }
    pub fn drop_end(&mut self, from: &End, to: End) -> Result<u32, &'static str> {
        self.validate_drop(from, &to)?;
        if let Some(id) = self.attached(from) {
            self.cables.get_mut(&id).unwrap().replace_end(from, to);

            Ok(id)
        } else {
            Ok(self.insert(from.clone(), to))
        }
    }
    pub fn connect_insert_y(
        &mut self,
        insert: End,
        send: End,
        return_end: End,
    ) -> Result<u32, &'static str> {
        let insert_socket = self.socket(&insert).ok_or("Prise inconnue")?;
        let send_socket = self.socket(&send).ok_or("Prise inconnue")?;
        let return_socket = self.socket(&return_end).ok_or("Prise inconnue")?;
        if insert_socket.role != Role::Insert
            || insert_socket.connector_kind() != ConnectorKind::Trs
        {
            return Err("Insert TRS requis");
        }
        if send_socket.role != Role::Input || return_socket.role != Role::Output {
            return Err("Send vers entree et Return depuis sortie requis");
        }
        if [Plug::Ts, Plug::Ts]
            .into_iter()
            .zip([send_socket, return_socket])
            .any(|(plug, socket)| {
                !Termination {
                    plug,
                    evidence: Evidence::Confirmed,
                }
                .fits(socket)
            })
        {
            return Err("Fiche TS incompatible");
        }
        if insert == send || insert == return_end || send == return_end {
            return Err("Prises distinctes requises");
        }
        if [&insert, &send, &return_end]
            .into_iter()
            .any(|end| self.occupied(end))
        {
            return Err("Prise occupee");
        }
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
            },
        );
        Ok(self.next)
    }
    pub fn plan_range(
        &self,
        src: &[End],
        start: &End,
        skip: bool,
    ) -> Result<(Vec<End>, usize), &'static str> {
        if src.is_empty() || !start.unit.is_bay() {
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
        if !(1..=24).contains(&first) {
            return Err("Numero de prise invalide");
        }
        let origin = &src[0];
        let first_source = self.socket(origin).ok_or("Prise inconnue")?;
        if origin.unit.is_bay() {
            return Err("Choisir un groupe hardware");
        }
        let mut ordered = self
            .device(origin.unit)
            .sockets
            .iter()
            .filter(|s| s.group == first_source.group && s.role == first_source.role);
        for source in src {
            if source.unit != origin.unit || !ordered.any(|s| s.id == source.socket) {
                return Err("Selectionner un groupe dans son ordre physique");
            }
        }
        let mut dest = Vec::new();
        let mut skipped = 0;
        for i in first..=24 {
            let e = End::new(start.unit, format!("{row}-{i}"));
            if self.occupied(&e) && skip {
                skipped += 1;
                continue;
            }
            let source = &src[dest.len()];
            self.validate_link(source, &e, None)?;
            dest.push(e);
            if dest.len() == src.len() {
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
        Ok(src
            .iter()
            .cloned()
            .zip(dest)
            .map(|(a, b)| self.insert(a, b))
            .collect())
    }
}

#[cfg(test)]
#[test]
fn samson_normal_continuity_follows_front_occupancy() {
    let bay = UnitId::from("PB-01");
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
                        End::new("PB-02", format!("front-{row}-24")),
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
            let dev = d.device(u);
            assert_eq!(
                dev.sockets.len(),
                dev.sockets
                    .iter()
                    .map(|s| &s.id)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
            );
        }
        assert_eq!(d.device("PB-01").sockets.len(), 96);
        let cr = d.device("CR1604");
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
        let a = End::new("PB-01", "rear-top-2");
        let id = d
            .connect(a.clone(), End::new("CR1604", "return1L"))
            .unwrap();
        assert!(d
            .connect(a.clone(), End::new("CR1604", "return1R"))
            .is_err());
        d.cables.remove(&id);
        assert!(d.connect(a, End::new("CR1604", "return1R")).unwrap() > id);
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
        let socket = |unit: &'static str, id: &str| d.socket(&End::new(unit, id)).unwrap();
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
            .flat_map(|unit| d.device(unit).sockets.iter())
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

        let from = End::new("DL241", "in1");
        let id = d.attached(&from).unwrap();
        let compatible = End::new("PRE73", "in2");
        assert!(d.validate_drop(&from, &compatible).is_ok());
        let incompatible = d
            .units()
            .flat_map(|unit| {
                d.device(unit)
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
        let insert = End::new("CR1604", "busL");
        let send = End::new("MICROVERB", "in1");
        let return_end = End::new("MICROVERB", "out1");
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

        let replacement = End::new("MICROVERB", "out2");
        d.drop_end(&return_end, replacement.clone()).unwrap();
        assert_eq!(d.attached(&replacement), Some(id));
        let before = d.cables.clone();
        assert_eq!(
            d.drop_end(&replacement, End::new("PRE73", "out1")),
            Err("Fiche differente")
        );
        assert_eq!(d.cables, before);
    }

    #[test]
    fn patch_labels_are_derived_per_row_and_can_be_overridden() {
        let mut d = Document::studio();
        let end = d
            .cables
            .values()
            .flat_map(|cable| cable.ends())
            .find(|end| end.unit.is_bay())
            .unwrap()
            .clone();
        let automatic = d.patch_label(&end).unwrap();
        assert!(automatic.automatic);
        assert!(automatic.label.starts_with(automatic.peer.model));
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
