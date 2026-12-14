//! Shared divider sizing for the two canvas presentations.
pub fn extent(size: i32) -> (i32, i32) {
    let bar = 6.min((size - 2).max(0));
    ((size - bar).max(2), bar)
}

pub fn sizes(size: i32, ratio: f64) -> (i32, i32, i32) {
    let (extent, bar) = extent(size);
    let margin = 96.min(extent / 2);
    let first = ((ratio * f64::from(extent)).round() as i32).clamp(margin, extent - margin);
    (first, bar, extent - first)
}

pub fn ratio_at(size: i32, offset: f64) -> f64 {
    let (extent, bar) = extent(size);
    ((offset - f64::from(bar) / 2.) / f64::from(extent)).clamp(0., 1.)
}
