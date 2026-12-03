//! An inspector edits only fields the user touched. A mixed selection is never flattened implicitly.
use crate::{
    app::App,
    layout::{p, Viewport},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq)]
pub enum Property {
    Group,
    Length,
}

pub struct CableProps {
    pub ids: BTreeSet<u32>,
    pub group: String,
    pub length: String,
    pub mixed: [bool; 2],
    pub terminations: [String; 3],
    pub insert_y: bool,
    changed: [bool; 2],
    pub color: Option<usize>,
    change_color: bool,
    pub field: Property,
    pub notice: String,
}
impl CableProps {
    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 540);
        Viewport {
            x: (width - w) / 2,
            y: (height - 245) / 2,
            width: w,
            height: 245,
        }
    }
}

impl App {
    pub fn open_cable_props(&mut self) {
        let ids = self.selected_ids();
        let Some(first) = ids.first() else { return };
        let cable = &self.doc.cables[first];
        let group = cable.group.clone();
        let length = self.doc.physical_cable_length(*first);
        let mixed = [
            ids.iter().any(|id| self.doc.cables[id].group != group),
            ids.iter()
                .any(|&id| self.doc.physical_cable_length(id) != length),
        ];
        let same_a = ids
            .iter()
            .all(|id| self.doc.cables[id].plug_a == cable.plug_a);
        let same_b = ids
            .iter()
            .all(|id| self.doc.cables[id].plug_b == cable.plug_b);
        let color = ids
            .iter()
            .all(|id| self.doc.cables[id].color == cable.color)
            .then_some(cable.color)
            .flatten();
        self.cable_props = Some(CableProps {
            ids,
            group: if mixed[0] { String::new() } else { group },
            length: if mixed[1] {
                String::new()
            } else {
                length.map(|v| v.to_string()).unwrap_or_default()
            },
            mixed,
            terminations: [
                if same_a {
                    cable.plug_a.label()
                } else {
                    "Valeurs multiples".into()
                },
                if same_b {
                    cable.plug_b.label()
                } else {
                    "Valeurs multiples".into()
                },
                cable
                    .insert_y
                    .as_ref()
                    .map(|y| y.return_plug.label())
                    .unwrap_or_default(),
            ],
            insert_y: cable.insert_y.is_some(),
            changed: [false; 2],
            color,
            change_color: false,
            field: Property::Group,
            notice:
                "Tab : champ   /   Ctrl+A : effacer   /   Entree : appliquer   /   Echap : fermer"
                    .into(),
        });
    }
    pub fn cable_props_key(&mut self, sym: u32, ctrl: bool) {
        let Some(ed) = self.cable_props.as_mut() else {
            return;
        };
        let index = if ed.field == Property::Group { 0 } else { 1 };
        let text = if index == 0 {
            &mut ed.group
        } else {
            &mut ed.length
        };
        match sym {
            0xff1b => {
                self.cable_props = None;
                return;
            }
            0xff09 | 0xfe20 => {
                ed.field = if index == 0 {
                    Property::Length
                } else {
                    Property::Group
                };
                return;
            }
            0xff0d | 0xff8d => {
                self.apply_cable_props();
                return;
            }
            0xff08 => {
                text.pop();
            }
            0x61 | 0x41 if ctrl => text.clear(),
            _ if !ctrl => {
                let Some(c) = crate::commands::character(sym) else {
                    return;
                };
                text.push(c);
            }
            _ => return,
        }
        ed.changed[index] = true;
        ed.mixed[index] = false;
    }
    pub fn cable_props_press(&mut self, x: i32, y: i32) {
        let Some(ed) = self.cable_props.as_mut() else {
            return;
        };
        let bounds = CableProps::bounds(self.width, self.height);
        if !bounds.contains(p(f64::from(x), f64::from(y)))
            || (y < bounds.y + 24 && x > bounds.right() - 70)
        {
            self.cable_props = None;
            return;
        }
        let x = x - bounds.x;
        let y = y - bounds.y;
        match y {
            48..=70 => ed.field = Property::Group,
            93..=115 if x < 128 => ed.field = Property::Length,
            93..=115 if x >= 136 => {
                let index = ((x - 136) / 65) as usize;
                if let Some(mm) = self.preferences.lengths.get(index) {
                    ed.length = mm.to_string();
                    ed.changed[1] = true;
                    ed.mixed[1] = false;
                }
            }
            128..=148 if (79..175).contains(&x) => {
                ed.color = Some(((x - 79) / 24) as usize);
                ed.change_color = true;
            }
            206..=231 if x >= bounds.width - 128 => self.apply_cable_props(),
            206..=231 if (8..175).contains(&x) => {
                self.cable_props = None;
                self.execute(crate::commands::Command::EditMultipair);
            }
            _ => (),
        }
    }
    fn apply_cable_props(&mut self) {
        let Some(ed) = self.cable_props.as_mut() else {
            return;
        };
        if ed.changed[1]
            && ed
                .ids
                .iter()
                .any(|id| self.doc.multipair_for(*id).is_some())
        {
            ed.notice = "Régler la longueur commune dans Câblage → Multipaire".into();
            return;
        }
        let length = if ed.changed[1] && !ed.length.trim().is_empty() {
            match ed.length.trim().parse::<u32>() {
                Ok(mm) if mm > 0 => Some(mm),
                _ => {
                    ed.notice =
                        "Longueur en mm entiers positifs, ou champ vide pour inconnue".into();
                    return;
                }
            }
        } else {
            None
        };
        let ed = self.cable_props.take().unwrap();
        let group = ed.group.trim();
        let ids: Vec<_> = ed
            .ids
            .into_iter()
            .filter(|id| {
                let c = &self.doc.cables[id];
                (ed.changed[0] && c.group != group)
                    || (ed.changed[1] && c.length_mm != length)
                    || (ed.change_color && c.color != ed.color)
            })
            .collect();
        let before = self.snapshot(ids.iter().copied());
        for id in &ids {
            let c = self.doc.cables.get_mut(id).unwrap();
            if ed.changed[0] {
                c.group = group.into();
            }
            if ed.changed[1] {
                c.length_mm = length;
            }
            if ed.change_color {
                c.color = ed.color;
            }
        }
        self.history.push(before);
        self.status = format!("Proprietes appliquees a {} cables", ids.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::Selection, document::End};
    #[test]
    fn mixed_fields_validate_atomically_and_survive_repatch() {
        let mut a = App::new(1000, 532);
        a.doc.cables.get_mut(&1).unwrap().length_mm = Some(3000);
        a.sel = Selection::Group([1, 2].into_iter().collect());
        let initial = a.doc.cables.clone();
        a.open_cable_props();
        assert!(a.cable_props.as_ref().unwrap().mixed[1]);
        for key in b"Console" {
            a.cable_props_key(*key as u32, false);
        }
        a.cable_props_key(0xff0d, false);
        assert_eq!(a.doc.cables[&2].length_mm, None);
        assert_eq!(a.doc.cables[&1].length_mm, Some(3000));
        a.undo(false);
        assert_eq!(a.doc.cables, initial);
        a.sel = Selection::Cable(1);
        a.open_cable_props();
        a.cable_props_key(0xff09, false);
        a.cable_props_key(0x61, true);
        a.cable_props_key(0x78, false);
        a.cable_props_key(0xff0d, false);
        assert!(a.cable_props.is_some());
        assert_eq!(a.doc.cables, initial);
        a.cable_props_key(0x61, true);
        for key in b"1250" {
            a.cable_props_key(*key as u32, false);
        }
        a.cable_props_key(0xff0d, false);
        let from = a.doc.cables[&1].a.clone();
        a.doc
            .drop_end(
                &from,
                End::new(crate::document::reference_unit("PB-01"), "rear-top-18"),
            )
            .unwrap();
        assert_eq!(a.doc.cables[&1].length_mm, Some(1250));
    }
}
