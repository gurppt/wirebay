use crate::{
    assembly::{CAPACITIES, Distribution, Multipair},
    cable::JACKETS,
    interaction::Wiring,
    model::{Jack, Side},
};

#[derive(Default)]
pub struct Tools {
    pub selected: Vec<u64>,
    pub preview: Option<Multipair>,
    pub y: Option<Vec<(usize, Jack)>>,
    pub refill: Option<(u64, usize)>,
    error: Option<&'static str>,
}

impl Tools {
    pub fn select(&mut self, id: u64, add: bool) {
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

    pub fn single(&self) -> Option<u64> {
        match self.selected.as_slice() {
            &[id] => Some(id),
            _ => None,
        }
    }
}

impl Wiring {
    pub fn hint(&self) -> Option<String> {
        let t = &self.tools;
        if let Some(error) = t.error {
            return Some(error.into());
        }
        if let Some(m) = &t.preview {
            return Some(format!(
                "M {}/{}  +/- size  C color  Enter",
                t.selected.len(),
                m.lanes.len()
            ));
        }
        if let Some(y) = &t.y {
            return Some(format!(
                "Y TRS  {}  / Rear  Esc",
                ["Common", "Branch 1", "Branch 2"][y.len()]
            ));
        }
        if let Some((_, i)) = t.refill {
            return Some(format!("Lane {}: patch Rear  R next  Esc", i + 1));
        }
        if let Some(id) = t.single() {
            if let Some(m) = self.patch.bundle(id) {
                let count = m
                    .lanes
                    .iter()
                    .flatten()
                    .filter(|l| self.patch.link(l.id).is_some())
                    .count();
                let what = m.lane(id).map_or_else(
                    || format!("M {count}/{}", m.lanes.len()),
                    |i| format!("Lane {}/{}", i + 1, m.lanes.len()),
                );
                let action = if count < m.lanes.len() {
                    "R fill"
                } else if id == m.id {
                    "C color"
                } else {
                    "Del"
                };
                return Some(format!("{what}  {action}  Ctrl+Shift+M"));
            }
            if self.patch.ys.iter().any(|y| y.id == id) {
                return Some("Y TRS  C color  Del remove".into());
            }
        }
        (!t.selected.is_empty())
            .then(|| format!("{}  Ctrl+click +  Ctrl+M bundle", t.selected.len()))
    }

    pub fn y_click(&mut self, pane: usize, jack: Jack) {
        if !self.accepts(jack) {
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
            });
            self.tools.y = None;
            self.tools.select(id, false);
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
                    t.select(m.id, false);
                    self.patch.pairs.push(m);
                    self.next_id += 1;
                }
                0x2b | 0x3d | 0xffab => {
                    if let Some(n) = CAPACITIES.into_iter().find(|&n| n > m.lanes.len()) {
                        m.lanes.resize(n, None);
                    }
                }
                0x2d | 0xffad => {
                    if let Some(n) = CAPACITIES
                        .into_iter()
                        .rev()
                        .find(|&n| n < m.lanes.len() && n >= t.selected.len())
                    {
                        m.lanes.truncate(n);
                    }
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
            t.preview = self.patch.propose(&t.selected, self.next_id);
            if t.preview.is_none() {
                t.error = Some("Select 2-12 free Rear cords");
            }
            return true;
        }
        if key == 0xff09 && !self.patch.pairs.is_empty() {
            let i = self
                .patch
                .pairs
                .iter()
                .position(|m| Some(m.id) == t.single())
                .map_or(0, |i| i + 1);
            t.select(self.patch.pairs[i % self.patch.pairs.len()].id, false);
            return true;
        }
        let Some(id) = t.single() else {
            return false;
        };
        let pair = self.patch.bundle(id);
        match key {
            0x4d => {
                let Some(m) = pair else {
                    return false;
                };
                let mid = m.id;
                self.patch.pairs.retain(|p| p.id != mid);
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
                    .find(|&i| m.lanes[i].is_none_or(|l| self.patch.link(l.id).is_none()))
                    .map(|i| (m.id, i));
            }
            0x63 => {
                if let Some(m) = self
                    .patch
                    .pairs
                    .iter_mut()
                    .find(|m| m.id == id || m.lane(id).is_some())
                {
                    next(&mut m.color);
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
                self.patch.links.retain(|l| l.cable.id != id);
                self.patch.ys.retain(|y| y.id != id);
                *t = Tools::default();
            }
            _ => return false,
        }
        true
    }

    pub fn free_rear(&self, jack: Jack) -> bool {
        jack.side() == Side::Rear && self.patch.occupied(jack).is_none()
    }
}
