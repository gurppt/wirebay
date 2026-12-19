use super::{Cable, Definition, Document, Role, Socket};
use crate::instance::UnitId;
use std::collections::BTreeSet;

impl Definition {
    pub fn preserves_cable(&self, document: &Document, unit: UnitId, cable: &Cable) -> bool {
        cable.ends().filter(|end| end.unit == unit).all(|end| {
            document.socket(end).is_some_and(|old| {
                self.sockets.iter().any(|socket| {
                    socket.id == old.id
                        && socket.role == old.role
                        && socket.connector == old.connector
                })
            })
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_ports(None)
    }

    pub(super) fn validate_ports(&self, source_front: Option<bool>) -> Result<(), String> {
        let text = |s: &str| !s.trim().is_empty() && !s.chars().any(char::is_control);
        if !text(&self.name) {
            return Err("Nom de modele vide ou non affichable".into());
        }
        if self
            .panel_units
            .is_some_and(|units| !(1..=16).contains(&units))
        {
            return Err("Hauteur de panneau : 1 à 16 U".into());
        }
        let mut ids = BTreeSet::new();
        for p in &self.sockets {
            if !text(&p.id)
                || !p.id.is_ascii()
                || source_front.is_some_and(|front| p.id.starts_with("front-") != front)
                || !ids.insert(&p.id)
            {
                return Err("Identifiant de prise invalide ou duplique".into());
            }
            if ![&p.group, &p.label, &p.connector]
                .into_iter()
                .all(|s| text(s))
            {
                return Err("Groupe, label ou connecteur invalide".into());
            }
        }
        let mut paths = BTreeSet::new();
        for r in &self.relations {
            self.check_relation(r)?;
            if !paths.insert((&r.from, &r.to)) {
                return Err("Chemin interne duplique".into());
            }
        }
        self.validate_series_inserts(&self.series_inserts)
    }
    pub fn add_series(
        &mut self,
        group: &str,
        count: usize,
        role: Role,
        connector: &str,
    ) -> Result<(), String> {
        if group.trim().is_empty() || count == 0 || count > 256 {
            return Err("Saisir un groupe et 1 a 256 prises par operation".into());
        }
        let last = self
            .sockets
            .iter()
            .filter_map(|s| s.id.strip_prefix("user-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            .max(self.last_socket_serial);
        let end = last
            .checked_add(count as u32)
            .ok_or("Numerotation des prises epuisee")?;
        for i in 1..=count {
            let id = format!("user-{}", last + i as u32);
            self.sockets.push(Socket {
                id,
                label: format!("{group} {i:02}"),
                group: group.into(),
                connector: connector.into(),
                role,
            });
        }
        self.last_socket_serial = end;
        Ok(())
    }
}
