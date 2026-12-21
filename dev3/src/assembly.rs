use crate::{
    cable::{Cable, JACKETS},
    catalog::initial::*,
    draw::Point,
    model::{Device, Jack, Port, Row, Side},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    pub cable: Cable,
    // Presentation only: panel holding A when patched across two like faces.
    pub split_from: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lane {
    pub id: u64,
    pub reversed: bool,
    pub color: Option<usize>,
}

impl Lane {
    pub fn ends(self, cable: Cable) -> [Jack; 2] {
        if self.reversed {
            [cable.b, cable.a]
        } else {
            [cable.a, cable.b]
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Multipair {
    pub id: u64,
    pub color: usize,
    pub trunk: Option<usize>,
    pub offsets: [Option<Point>; 2],
    // Missing links still reserve their lane, ID, number and override.
    pub lanes: Vec<Lane>,
    pub split_from: Option<usize>,
}

impl Multipair {
    pub fn lane(&self, id: u64) -> Option<usize> {
        self.lanes.iter().position(|l| l.id == id)
    }

    pub fn pigment(&self, n: usize) -> usize {
        self.lanes[n].color.unwrap_or(self.color)
    }
}

// Passive mono TRS distribution. The common is always terminal zero.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Distribution {
    pub id: u64,
    pub color: usize,
    pub ends: [Jack; 3],
    pub panels: [usize; 3],
    pub offset: Option<Point>,
}

impl Distribution {
    // A single rear view doesn't change the routing chosen in Rear/Rear.
    pub fn repatch_panels(&self, origin: Jack, source: usize, target: usize) -> [usize; 3] {
        let mut panels = self.panels;
        if panels.iter().all(|&p| p == panels[0]) {
            panels = [source; 3];
        }
        panels[self.ends.iter().position(|&j| j == origin).unwrap()] = target;
        panels
    }
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Patch {
    pub bends: Vec<crate::bend::Shape>,
    pub links: Vec<Link>,
    pub pairs: Vec<Multipair>,
    pub ys: Vec<Distribution>,
}

impl Patch {
    pub fn unbundle(&mut self, mid: u64) {
        let m = self
            .pairs
            .remove(self.pairs.iter().position(|p| p.id == mid).unwrap());
        self.bends.retain(|s| {
            s.segment.0 != mid
                && !(m.lane(s.segment.0).is_some()
                    && matches!(s.segment.1, crate::bend::Part::Fan(_)))
        });
    }

    pub fn unplug(&mut self, id: u64) {
        if self.bundle(id).is_none() {
            self.bends.retain(|s| s.segment.0 != id);
        }
        self.links.retain(|l| l.cable.id != id);
        self.ys.retain(|y| y.id != id);
    }

    pub fn disconnect(&mut self, device: Device) {
        let links = self
            .links
            .iter()
            .map(|l| l.cable)
            .filter(|c| c.a.device() == device || c.b.device() == device)
            .map(|c| c.id);
        let ys = self
            .ys
            .iter()
            .filter(|y| y.ends.iter().any(|j| j.device() == device))
            .map(|y| y.id);
        for id in links.chain(ys).collect::<Vec<_>>() {
            self.unplug(id);
        }
    }

    pub fn reference() -> Self {
        let mut patch = Self::default();
        for (i, n) in [7, 8, 5, 6].into_iter().enumerate() {
            let unit = if i < 2 { DRAWMER } else { ALESIS };
            patch.links.push(Link {
                cable: Cable {
                    id: i as u64,
                    a: Jack::Bay(SAMSON, Side::Rear, Row::Bottom, n),
                    b: Jack::Unit(unit, Port::In(1 + (i % 2) as u8)),
                    color: i,
                },
                split_from: None,
            });
        }
        patch.pairs.push(patch.propose(&[0, 1, 2, 3], 4).unwrap());
        patch.ys.push(Distribution {
            id: 5,
            color: 2,
            ends: [
                Jack::Unit(UMC, Port::Out(8)),
                Jack::Bay(SAMSON, Side::Rear, Row::Bottom, 19),
                Jack::Bay(SAMSON, Side::Rear, Row::Bottom, 15),
            ],
            panels: [0; 3],
            offset: None,
        });
        patch
    }

    pub fn link(&self, id: u64) -> Option<&Link> {
        self.links.iter().find(|l| l.cable.id == id)
    }

    pub fn bundle(&self, id: u64) -> Option<&Multipair> {
        self.pairs
            .iter()
            .find(|m| m.id == id || m.lane(id).is_some())
    }

    pub fn occupied(&self, jack: Jack) -> Option<u64> {
        self.links
            .iter()
            .find(|l| l.cable.touches(jack))
            .map(|l| l.cable.id)
            .or_else(|| {
                self.ys
                    .iter()
                    .find(|y| y.ends.contains(&jack))
                    .map(|y| y.id)
            })
    }

    pub fn propose(&self, ids: &[u64], id: u64) -> Option<Multipair> {
        let first = self.link(*ids.first()?)?.cable;
        if ids.len() < 2
            || self.link(id).is_some()
            || self.bundle(id).is_some()
            || self.ys.iter().any(|y| y.id == id)
        {
            return None;
        }
        let mut pair = Multipair {
            id,
            color: first.color % JACKETS.len(),
            trunk: None,
            offsets: [None; 2],
            lanes: Vec::with_capacity(ids.len()),
            split_from: None,
        };
        for (i, &id) in ids.iter().enumerate() {
            let link = self.link(id)?;
            let c = link.cable;
            if self.bundle(id).is_some()
                || ids[..i].contains(&id)
                || [c.a, c.b].iter().any(|j| j.side() != Side::Rear)
            {
                return None;
            }
            // Orient fan-outs by similarity to the first cable, without
            // rewriting any underlying link (including its original color).
            let unit = Jack::device;
            let score =
                |a, b| u8::from(unit(first.a) == unit(a)) + u8::from(unit(first.b) == unit(b));
            let reversed = score(c.b, c.a) > score(c.a, c.b);
            pair.lanes.push(Lane {
                id,
                reversed,
                color: None,
            });
            if let Some(from) = link.split_from {
                pair.split_from.get_or_insert(from ^ usize::from(reversed));
            }
        }
        Some(pair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_ordered_lanes_and_invalid_selections() {
        let mut patch = Patch::default();
        for n in 1..=17 {
            patch.links.push(Link {
                cable: Cable {
                    id: n,
                    a: Jack::Bay(SAMSON, Side::Rear, Row::Top, n as usize),
                    b: Jack::Bay(SAMSON, Side::Rear, Row::Bottom, n as usize),
                    color: 0,
                },
                split_from: None,
            });
        }
        let ids: Vec<_> = (1..=17).rev().collect();
        for len in [2, 3, 5, 9, 12, 17] {
            let m = patch.propose(&ids[..len], 18).unwrap();
            assert_eq!(m.lanes.len(), len);
            assert_eq!(m.lanes.iter().map(|l| l.id).collect::<Vec<_>>(), ids[..len]);
        }
        for invalid in [&[][..], &[2], &[1, 1], &[1, 99]] {
            assert!(patch.propose(invalid, 18).is_none());
        }
        assert!(patch.propose(&ids, 14).is_none());
        patch.pairs.push(patch.propose(&[1, 2], 18).unwrap());
        assert!(patch.propose(&[2, 3], 19).is_none());
        patch.links[2].cable.a = Jack::Bay(SAMSON, Side::Front, Row::Top, 3);
        assert!(patch.propose(&[3, 4], 19).is_none());
    }

    #[test]
    fn reverse_patch_aligns_fans_without_rewriting_cords() {
        let mut patch = Patch::reference();
        patch.pairs.clear();
        let link = &mut patch.links[1];
        let expected = [link.cable.a, link.cable.b];
        std::mem::swap(&mut link.cable.a, &mut link.cable.b);
        link.split_from = Some(1);
        let pair = patch.propose(&[0, 1], 6).unwrap();
        assert_eq!(pair.split_from, Some(0));
        assert_eq!(pair.lanes[1].ends(patch.links[1].cable), expected);
    }
}
