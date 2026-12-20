use crate::{
    assembly::{Distribution, Multipair, Patch},
    bend::{Pull, Segment},
    cable::JACKETS,
    draw::Point,
    fanout::Grab,
    interaction::Wiring,
    model::{Jack, Side},
    tidy::Relation,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Cord(u64),
    Lane(u64),
    Assembly(u64),
    Trunk(u64),
    Joint(u64, usize),
}

impl Target {
    pub fn id(self) -> u64 {
        match self {
            Self::Cord(id)
            | Self::Lane(id)
            | Self::Assembly(id)
            | Self::Trunk(id)
            | Self::Joint(id, _) => id,
        }
    }
}

impl Patch {
    pub fn target(&self, id: u64) -> Target {
        if self.ys.iter().any(|y| y.id == id) {
            Target::Assembly(id)
        } else if self.bundle(id).is_some() {
            Target::Lane(id)
        } else {
            Target::Cord(id)
        }
    }
}

#[derive(Default)]
pub struct Tools {
    pub pull: Option<Pull>,
    pub segment: Option<Segment>,
    pub selected: Vec<Target>,
    pub grab: Option<Grab>,
    pub hot: Option<(usize, Target)>,
    pub relation: Option<(usize, Relation)>,
    pub pointer: Option<Point>,
    pub preview: Option<Multipair>,
    pub y: Option<Vec<(usize, Jack)>>,
    pub refill: Option<(u64, usize)>,
    pub error: Option<&'static str>,
}

impl Tools {
    pub fn select(&mut self, id: Target, add: bool) {
        self.segment = None;
        if !add {
            self.selected.clear();
        }
        self.error = None;
        self.refill = None;
        if let Some(i) = self.selected.iter().position(|&n| n == id) {
            self.selected.remove(i);
        } else {
            self.selected.push(id);
        }
    }

    pub fn single(&self) -> Option<Target> {
        match self.selected.as_slice() {
            &[id] => Some(id),
            _ => None,
        }
    }
}

impl Wiring {
    pub fn move_joint(&mut self, target: Target, offset: Option<Point>) {
        if let Some(m) = self.patch.pairs.iter_mut().find(|m| m.id == target.id()) {
            if let Target::Joint(_, side) = target {
                m.offsets[side] = offset;
            } else {
                m.offsets = [offset; 2];
            }
        } else if let Some(y) = self.patch.ys.iter_mut().find(|y| y.id == target.id()) {
            y.offset = offset;
        }
    }

    pub fn hint(&self) -> Option<String> {
        let t = &self.tools;
        if let Some(error) = t.error {
            return Some(error.into());
        }
        if let Some(m) = &t.preview {
            return Some(format!("M x{}  C color  Enter", m.lanes.len()));
        }
        if let Some(y) = &t.y {
            return Some(format!(
                "Y split TRS  {}  / Rear  Esc",
                ["Common", "Branch 1", "Branch 2"][y.len()]
            ));
        }
        if let Some((_, i)) = t.refill {
            return Some(format!("Lane {}: patch Rear  R next  Esc", i + 1));
        }
        if let Some((_, relation)) = &t.relation {
            return Some(relation.hint(&self.bay));
        }
        if t.hot.is_some() || matches!(t.single(), Some(Target::Joint(..))) {
            return Some("Joint  Drag move  A auto".into());
        }
        if let Some(target) = t.single() {
            let id = target.id();
            if matches!(target, Target::Trunk(_)) {
                return Some("Trunk  C color  T whole  A auto".into());
            }
            if let Some(m) = self.patch.bundle(id) {
                let count = m
                    .lanes
                    .iter()
                    .filter(|l| self.patch.link(l.id).is_some())
                    .count();
                let what = m.lane(id).map_or_else(
                    || format!("M {count}/{}", m.lanes.len()),
                    |i| format!("Lane {}/{}", i + 1, m.lanes.len()),
                );
                let action = if count < m.lanes.len() {
                    "R fill"
                } else if id == m.id {
                    "C color T trunk A auto"
                } else {
                    "C color A auto Del"
                };
                return Some(format!("{what}  {action}"));
            }
            if self.patch.ys.iter().any(|y| y.id == id) {
                return Some("Y split TRS  C color A auto Del remove".into());
            }
        }
        if t.selected.len() > 1 && t.selected.iter().any(|s| !matches!(s, Target::Cord(_))) {
            return Some(format!("{} selected  TIDY details  Esc", t.selected.len()));
        }
        if t.segment.is_some() {
            return Some("Drag curve  A auto  C color".into());
        }
        (!t.selected.is_empty())
            .then(|| format!("{}  Ctrl+click +  Ctrl+M bundle", t.selected.len()))
    }

    pub fn y_click(&mut self, pane: usize, jack: Jack) {
        self.tools.error = self.validate(jack).err();
        if self.tools.error.is_some() {
            return;
        }
        let points = self.tools.y.as_mut().unwrap();
        points.push((pane, jack));
        if let &[a, b, c] = points.as_slice() {
            let id = self.next_id;
            self.next_id += 1;
            self.patch.ys.push(Distribution {
                id,
                color: 2,
                ends: [a.1, b.1, c.1],
                panels: [a.0, b.0, c.0],
                offset: None,
            });
            self.tools.y = None;
            self.tools.pointer = None;
            self.tools.select(Target::Assembly(id), false);
        }
    }

    pub fn command(&mut self, key: u32) -> bool {
        let t = &mut self.tools;
        if key == 0xff1b {
            *t = Tools::default();
            return true;
        }
        let next = |c: &mut usize| *c = (*c + 1) % JACKETS.len();
        if let Some(m) = &mut t.preview {
            match key {
                0xff0d | 0xff8d => {
                    let m = t.preview.take().unwrap();
                    t.select(Target::Assembly(m.id), false);
                    self.patch.pairs.push(m);
                    self.next_id += 1;
                }
                0x63 => next(&mut m.color),
                _ => return false,
            }
            return true;
        }
        if key == 0x79 {
            *t = Tools {
                y: t.y.is_none().then(Vec::new),
                ..Default::default()
            };
            return true;
        }
        if t.y.is_some() {
            return false;
        }
        t.error = None;
        if key == 0x6d {
            t.refill = None;
            let ids: Vec<_> = t.selected.iter().map(|s| s.id()).collect();
            t.preview = self.patch.propose(&ids, self.next_id);
            if t.preview.is_none() {
                t.error = Some("Select 2+ free Rear cords");
            }
            return true;
        }
        if key == 0xff09 && !self.patch.pairs.is_empty() {
            let i = self
                .patch
                .pairs
                .iter()
                .position(|m| Some(Target::Assembly(m.id)) == t.single())
                .map_or(0, |i| i + 1);
            t.select(
                Target::Assembly(self.patch.pairs[i % self.patch.pairs.len()].id),
                false,
            );
            return true;
        }
        let Some(target) = t.single() else {
            return false;
        };
        let id = target.id();
        let pair = self.patch.bundle(id);
        match key {
            0x74 if pair.is_some() => {
                let mid = pair.unwrap().id;
                t.select(
                    if target == Target::Trunk(mid) {
                        Target::Assembly(mid)
                    } else {
                        Target::Trunk(mid)
                    },
                    false,
                );
            }
            0x61 => {
                if let Some(segment) = t.segment {
                    self.patch.bends.retain(|s| s.segment != segment);
                } else if matches!(target, Target::Joint(..)) {
                    self.move_joint(target, None);
                } else {
                    self.patch.bends.retain(|s| s.segment.0 != id);
                    self.move_joint(target, None);
                }
            }
            _ if matches!(target, Target::Joint(..)) => return false,
            0x4d => {
                let Some(m) = pair else {
                    return false;
                };
                let mid = m.id;
                self.patch.unbundle(mid);
                *t = Tools::default();
            }
            0x72 => {
                let Some(m) = pair else {
                    return false;
                };
                let start = t.refill.map_or(0, |(_, n)| n + 1);
                let n = m.lanes.len();
                t.refill = (start..start + n)
                    .map(|i| i % n)
                    .find(|&i| self.patch.link(m.lanes[i].id).is_none())
                    .map(|i| (m.id, i));
            }
            0x63 => {
                if let Some(m) = self
                    .patch
                    .pairs
                    .iter_mut()
                    .find(|m| m.id == id || m.lane(id).is_some())
                {
                    // Global changes affect inherited colors only. Cycling a
                    // local color back to the default restores inheritance.
                    let cycle = |slot: &mut Option<usize>| {
                        let mut color = slot.unwrap_or(m.color);
                        next(&mut color);
                        *slot = (color != m.color).then_some(color);
                    };
                    match target {
                        Target::Trunk(_) => cycle(&mut m.trunk),
                        Target::Lane(_) => {
                            let i = m.lane(id).unwrap();
                            cycle(&mut m.lanes[i].color);
                        }
                        _ => next(&mut m.color),
                    }
                } else if let Some(y) = self.patch.ys.iter_mut().find(|y| y.id == id) {
                    next(&mut y.color);
                } else if let Some(l) = self.patch.links.iter_mut().find(|l| l.cable.id == id) {
                    next(&mut l.cable.color);
                }
            }
            0xffff | 0xff08 => {
                if let Some(m) = pair
                    && m.id == id
                {
                    return false;
                }
                self.unplug_checked(id);
            }
            _ => return false,
        }
        true
    }

    pub fn free_rear(&self, jack: Jack) -> bool {
        jack.side() == Side::Rear && self.patch.occupied(jack).is_none()
    }
}
