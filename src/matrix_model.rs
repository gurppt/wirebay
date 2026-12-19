//! Matrix rows, physical column addressing and cell validation for both desktops.
use crate::{
    document::{Document, End},
    instance::UnitId,
};
use std::collections::BTreeSet;

pub enum MatrixRow {
    Device(UnitId, usize),
    Port(End),
}

impl MatrixRow {
    pub fn port(&self) -> Option<&End> {
        match self {
            Self::Device(..) => None,
            Self::Port(end) => Some(end),
        }
    }
}

pub fn rows(doc: &Document, filter: &str, folded: &BTreeSet<UnitId>) -> Vec<MatrixRow> {
    let filter = filter.to_lowercase();
    let mut rows = Vec::new();
    for id in doc
        .units()
        .filter(|&id| !doc.is_bay(id) && !doc.front_source(id))
    {
        let all = doc.name(id).to_lowercase().contains(&filter);
        let Some(device) = doc.device(id) else {
            continue;
        };
        let ports: Vec<_> = device
            .sockets
            .iter()
            .filter(|s| all || s.label.to_lowercase().contains(&filter))
            .collect();
        if !ports.is_empty() {
            rows.push(MatrixRow::Device(id, ports.len()));
            if !folded.contains(&id) || !filter.is_empty() {
                rows.extend(
                    ports
                        .into_iter()
                        .map(|s| MatrixRow::Port(End::new(id, &s.id))),
                );
            }
        }
    }
    rows
}

pub fn end(doc: &Document, bay: UnitId, bottom: bool, column: usize) -> Option<End> {
    (column < doc.patch_pairs(bay))
        .then(|| {
            let side = if bottom { "bottom" } else { "top" };
            End::new(bay, format!("rear-{side}-{}", column + 1))
        })
        .filter(|end| doc.socket(end).is_some())
}

pub fn targets(
    doc: &Document,
    bay: UnitId,
    bottom: bool,
    column: usize,
    count: usize,
    skip: bool,
) -> Vec<End> {
    let cabled = skip.then(|| doc.cabled_ports());
    (column..)
        .map_while(|col| end(doc, bay, bottom, col))
        .filter(|end| cabled.as_ref().is_none_or(|index| !index.occupied(end)))
        .take(count)
        .collect()
}

pub enum Cell {
    Connected(u32),
    Possible,
    Blocked(&'static str),
}

pub fn cell(doc: &Document, source: &End, target: &End) -> Cell {
    if let Some(id) = doc
        .attached(source)
        .filter(|id| doc.attached(target) == Some(*id))
    {
        return Cell::Connected(id);
    }
    match doc
        .validate_ordered_connections(std::slice::from_ref(source), std::slice::from_ref(target))
    {
        Ok(()) => Cell::Possible,
        Err(error) => Cell::Blocked(error),
    }
}
