//! Placement of the physical trunk between the two fan-outs of a multipair.
pub type Point = (f64, f64);

pub fn multipair_trunk(
    left: Point,
    right: Point,
    trunk_clear: impl Fn([Point; 2]) -> bool,
    branches_clear: impl Fn([Point; 2]) -> bool,
) -> [Point; 2] {
    let delta = (right.0 - left.0, right.1 - left.1);
    let at = |t| (left.0 + delta.0 * t, left.1 + delta.1 * t);
    let [mut start, mut end] = [at(0.30), at(0.70)];
    if (end.0 - start.0).hypot(end.1 - start.1) < 1. {
        let center = at(0.50);
        start = (center.0 - 24., center.1);
        end = (center.0 + 24., center.1);
    }
    let normal = if delta.0.abs() >= delta.1.abs() {
        (0., 1.)
    } else {
        (1., 0.)
    };
    let mut clear_trunk = None;
    for offset in [0., 24., -24., 48., -48., 96., -96., 144., -144.] {
        let shift = |p: Point| (p.0 + normal.0 * offset, p.1 + normal.1 * offset);
        let trunk = [shift(start), shift(end)];
        if trunk_clear(trunk) {
            clear_trunk.get_or_insert(trunk);
            if branches_clear(trunk) {
                return trunk;
            }
        }
    }
    clear_trunk.unwrap_or([start, end])
}
