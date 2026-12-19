//! Physical slot widths and shelf insertion shared by both canvases.
use crate::{document::Document, instance::UnitId};

pub fn near(
    start: [f64; 2],
    end: [f64; 2],
    wanted: [f64; 2],
    size: [f64; 2],
    snap: impl Fn([f64; 2]) -> [f64; 2],
    fits: impl Fn([f64; 2]) -> bool,
) -> ([f64; 2], bool) {
    let space = [end[0] - start[0] - size[0], end[1] - start[1] - size[1]];
    let clamped = snap(std::array::from_fn(|i| {
        wanted[i].clamp(start[i], (end[i] - size[i]).max(start[i]))
    }));
    if space.iter().any(|&value| value < 0.) {
        return (clamped, false);
    }
    let candidates = (0..=8).flat_map(|row| {
        (0..=8).map(move |col| {
            [
                start[0] + space[0] * f64::from(col) / 8.,
                start[1] + space[1] * f64::from(row) / 8.,
            ]
        })
    });
    let distance = |at: [f64; 2]| (at[0] - wanted[0]).powi(2) + (at[1] - wanted[1]).powi(2);
    std::iter::once(clamped)
        .chain(candidates.map(snap))
        .filter(|&at| fits(at))
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
        .map_or((clamped, false), |at| (at, true))
}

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
