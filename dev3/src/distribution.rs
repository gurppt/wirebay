//! Passive TRS splits only. A bay legend is never an active driver.
use crate::{
    assembly::Patch,
    interaction::Wiring,
    model::{Bay, Device, Jack, Mode, PAIRS, Row, Side},
};

type Check = Result<(), &'static str>;
const CONFLICT: &str = "Y blocked: two active outputs";
const UNKNOWN: &str = "Y blocked: unknown contact";
const CONTACTS: usize = 2 * PAIRS;

// Front and rear share a row contact. Join components as cords are
// encountered, then close normals with the *prospective* Front occupancy.
#[derive(Default)]
struct Contact {
    parent: usize,
    drivers: usize,
    split: bool,
    front: bool,
}

struct Net {
    bays: Vec<Device>,
    contacts: Vec<Contact>,
}

impl Net {
    fn root(&self, mut i: usize) -> usize {
        while self.contacts[i].parent != i {
            i = self.contacts[i].parent;
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.contacts[b].parent = a;
            self.contacts[a].drivers += self.contacts[b].drivers;
            self.contacts[a].split |= self.contacts[b].split;
        }
    }

    fn connect(&mut self, ends: &[Jack], split: bool) -> Check {
        let mut contact = None;
        let mut drivers = 0;
        for &jack in ends {
            if let Jack::Bay(device, side, row, n) = jack {
                if !(1..=PAIRS).contains(&n) {
                    return Err(UNKNOWN);
                }
                let bay = self.bays.binary_search(&device).map_err(|_| UNKNOWN)?;
                let i = bay * CONTACTS + (n - 1) * 2 + usize::from(row == Row::Bottom);
                self.contacts[i].front |= side == Side::Front;
                if let Some(first) = contact {
                    self.join(first, i);
                }
                contact = Some(i);
            } else if jack.source() {
                drivers += 1;
            }
        }
        if let Some(i) = contact {
            let root = self.root(i);
            self.contacts[root].drivers += drivers;
            self.contacts[root].split |= split;
        } else if split && drivers > 1 {
            return Err(CONFLICT);
        }
        Ok(())
    }
}

impl Patch {
    pub fn check_splits(&self, bay: &Bay, omit: Option<u64>, ends: &[Jack], split: bool) -> Check {
        if !split && self.ys.is_empty() {
            return Ok(());
        }
        let mut net = Net {
            bays: bay.states.keys().copied().collect(),
            contacts: (0..bay.states.len() * CONTACTS)
                .map(|parent| Contact {
                    parent,
                    ..Default::default()
                })
                .collect(),
        };
        for c in self.links.iter().map(|l| l.cable) {
            if Some(c.id) != omit {
                net.connect(&[c.a, c.b], false)?;
            }
        }
        for y in &self.ys {
            if Some(y.id) != omit {
                net.connect(&y.ends, true)?;
            }
        }
        net.connect(ends, split)?;
        for (pair, mode) in bay
            .states
            .values()
            .flat_map(|state| state.modes)
            .enumerate()
        {
            let top = pair * 2;
            let bottom = top + 1;
            let closed = match mode {
                Mode::Normal => !net.contacts[top].front && !net.contacts[bottom].front,
                Mode::Half => !net.contacts[bottom].front,
                Mode::Thru => false,
            };
            if closed {
                net.join(top, bottom);
            }
        }
        if net.contacts.iter().any(|c| c.split && c.drivers > 1) {
            return Err(CONFLICT);
        }
        Ok(())
    }
}

impl Wiring {
    pub fn validate(&self, jack: Jack) -> Check {
        if let Some(y) = &self.tools.y {
            if !self.free_rear(jack) || y.iter().any(|&(_, j)| j == jack) {
                return Err("Y: choose a free Rear jack");
            }
            if y.is_empty() && !jack.source() {
                return Err("Y common: output or passive jack");
            }
            let mut ends = [jack; 3];
            for (i, &(_, j)) in y.iter().enumerate() {
                ends[i] = j;
            }
            return self
                .patch
                .check_splits(&self.bay, None, &ends[..=y.len()], true);
        }
        let Some(d) = self.drag else {
            return if self.tools.refill.is_none() || self.free_rear(jack) {
                Ok(())
            } else {
                Err("Lane: choose a free Rear jack")
            };
        };
        if let Some(y) = self.patch.ys.iter().find(|y| y.id == d.id) {
            if !self.free_rear(jack) {
                return Err("Y: choose a free Rear jack");
            }
            if y.ends[0] == d.origin && !jack.source() {
                return Err("Y common: output or passive jack");
            }
            let ends = y.ends.map(|j| if j == d.origin { jack } else { j });
            return self.patch.check_splits(&self.bay, Some(d.id), &ends, true);
        }
        if ((self.patch.bundle(d.id).is_some() || self.tools.refill.is_some())
            && jack.side() != Side::Rear)
            || !d.fixed.compatible(jack)
            || self.patch.occupied(jack).is_some_and(|id| id != d.id)
        {
            return Err("Incompatible or occupied jack");
        }
        self.patch
            .check_splits(&self.bay, Some(d.id), &[d.fixed, jack], false)
    }

    pub fn unplug_checked(&mut self, id: u64) {
        if let Err(reason) = self.patch.check_splits(&self.bay, Some(id), &[], false) {
            self.tools.error = Some(reason);
        } else {
            self.patch.unplug(id);
            self.tools = Default::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::initial::*,
        model::{Port, Row::*, Side::*},
    };

    fn out(n: u8) -> Jack {
        Jack::Unit(UMC, Port::Out(n))
    }

    fn patch(w: &mut Wiring, a: Jack, b: Jack) {
        w.start(a, (0, 0), 0, None);
        w.finish(Some(b), 0, None);
    }

    #[test]
    fn passive_out_label_can_take_a_driver_but_never_two() {
        let mut w = Wiring::reference();
        w.command(0x79);
        w.y_click(0, Jack::Bay(SAMSON, Rear, Top, 9));
        w.y_click(0, out(2));
        assert_eq!(w.validate(out(3)), Err(CONFLICT));
        assert_eq!(w.validate(Jack::Bay(SAMSON, Rear, Top, 0)), Err(UNKNOWN));
        w.y_click(0, Jack::Bay(SAMSON, Rear, Top, 1));
        assert_eq!(w.patch.ys.len(), 2);
        let before = w.patch.clone();
        patch(
            &mut w,
            Jack::Bay(SAMSON, Rear, Top, 1),
            Jack::Bay(SAMSON, Rear, Top, 15),
        );
        assert_eq!(w.tools.error, Some(CONFLICT));
        assert_eq!(w.patch, before);
        patch(&mut w, out(2), out(3));
        assert_eq!(w.patch.ys[1].ends[1], out(3));
    }

    #[test]
    fn front_breaks_and_restores_normals_prospectively() {
        // The reference split drives rear bottom 15 and 19.
        for (pair, row, allowed) in [
            (15, Top, true),
            (15, Bottom, true),
            (19, Top, false),
            (19, Bottom, true),
        ] {
            let mut w = Wiring::reference();
            let front = Jack::Bay(SAMSON, Front, row, pair);
            let top = Jack::Bay(SAMSON, Rear, Top, pair);
            let spare = Jack::Bay(SAMSON, Front, Top, 1);
            patch(&mut w, front, spare);
            patch(&mut w, out(1), top);
            assert_eq!(w.patch.occupied(top).is_some(), allowed);
            if allowed {
                let before = w.patch.clone();
                patch(&mut w, front, Jack::Bay(SAMSON, Front, Bottom, 2));
                assert_eq!(w.patch, before);
                w.unplug_checked(w.patch.occupied(front).unwrap());
                assert_eq!(w.tools.error, Some(CONFLICT));
                assert_eq!(w.patch, before);
            }
        }
    }

    #[test]
    fn thru_is_open_but_a_front_bridge_can_drive_a_split() {
        let mut w = Wiring::reference();
        patch(&mut w, out(1), Jack::Bay(SAMSON, Rear, Top, 2));
        w.command(0x79);
        w.y_click(0, Jack::Bay(SAMSON, Rear, Bottom, 2));
        w.y_click(0, out(2));
        w.y_click(0, Jack::Bay(SAMSON, Rear, Top, 4));
        assert_eq!(w.patch.ys.len(), 2);
        let before = w.patch.clone();
        patch(
            &mut w,
            Jack::Bay(SAMSON, Front, Top, 2),
            Jack::Bay(SAMSON, Front, Bottom, 2),
        );
        assert_eq!(w.tools.error, Some(CONFLICT));
        assert_eq!(w.patch, before);
    }
}
