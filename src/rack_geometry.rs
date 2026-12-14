//! Physical slot widths and shelf insertion shared by both canvases.
use crate::{document::Document, instance::UnitId};

pub fn slots(doc: &Document, unit: UnitId) -> u8 {
    let key = doc
        .instance(unit)
        .map_or("", |instance| instance.library_key.as_str());
    match key {
        "PRE73" => 6,
        "MICROVERB" | "generic-sink-monitor" => 4,
        key if key.starts_with("pedal-") => 3,
        key if key.starts_with("di-")
            || key.starts_with("source-")
            || doc.instrument(unit).is_some() =>
        {
            4
        }
        _ => 12,
    }
}

pub fn insertion(
    panels: impl Iterator<Item = (f64, f64, f64, f64)> + Clone,
    at: (f64, f64),
) -> Option<usize> {
    for (index, (x, y, w, _)) in panels.clone().enumerate() {
        let bottom = panels
            .clone()
            .filter(|&(_, other_y, _, _)| other_y == y)
            .map(|(_, y, _, h)| y + h)
            .fold(y, f64::max);
        if at.1 < y || at.1 <= bottom && at.0 < x + w / 2. {
            return Some(index);
        }
    }
    None
}
