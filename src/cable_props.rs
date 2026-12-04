//! An inspector edits only fields the user touched. A mixed selection is never flattened implicitly.
use crate::{
    app::App,
    commands::{Chord, ENTER, ESC},
    layout::{Viewport, P},
    text_input::{TextField, TextInput},
};
use std::collections::BTreeSet;
use wirebay::document::inventory::{metres_value, parse_metres};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Property {
    Group,
    Length,
}

pub struct CableProps {
    pub ids: BTreeSet<u32>,
    pub(crate) group: TextInput,
    pub(crate) length: TextInput,
    pub mixed: [bool; 2],
    pub terminations: [String; 3],
    pub kind: Option<&'static str>,
    changed: [bool; 2],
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
    pub(crate) fn area(bounds: Viewport, field: Property) -> Viewport {
        let (row, width) = if field == Property::Group {
            (48, bounds.width - 16)
        } else {
            (93, 120)
        };
        Viewport {
            x: bounds.x + 8,
            y: bounds.y + row,
            width,
            height: 22,
        }
    }

    pub(crate) fn active(&mut self) -> &mut TextInput {
        match self.field {
            Property::Group => &mut self.group,
            Property::Length => &mut self.length,
        }
    }

    pub(crate) fn edited(&mut self) {
        let index = usize::from(self.field == Property::Length);
        self.changed[index] = true;
        self.mixed[index] = false;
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
        self.cable_props = Some(CableProps {
            ids,
            group: TextInput::new(if mixed[0] { String::new() } else { group }, 120, false),
            length: TextInput::new(if mixed[1] { String::new() } else { length.map(metres_value).unwrap_or_default() }, 14, false),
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
                    .third_end()
                    .and_then(|end| cable.termination_at(end))
                    .map(|plug| plug.label())
                    .unwrap_or_default(),
            ],
            kind: cable
                .distribution_y
                .as_ref()
                .map(|y| match y.pinout {
                    wirebay::document::DistributionPinout::BalancedMono => {
                        "Distribution Y symétrique mono"
                    }
                    wirebay::document::DistributionPinout::Unknown => {
                        "Distribution Y, brochage inconnu"
                    }
                })
                .or_else(|| cable.insert_y.as_ref().map(|_| "Insert Y · Send / Return")),
            changed: [false; 2],
            field: Property::Group,
            notice:
                "Tab : champ   /   Ctrl+A : sélectionner   /   Entree : appliquer   /   Echap : fermer"
                    .into(),
        });
    }
    pub fn cable_props_key(&mut self, chord: Chord, sym: u32) {
        let Some(ed) = self.cable_props.as_mut() else {
            return;
        };
        match chord.key() {
            ESC => self.cable_props = None,
            0xff09 | 0xfe20 => {
                ed.field = if ed.field == Property::Group {
                    Property::Length
                } else {
                    Property::Group
                };
            }
            ENTER => self.apply_cable_props(),
            key => {
                let input = ed.active();
                let before = input.value.clone();
                if input.key(chord, sym)
                    && (input.value != before || matches!(key, 0xff08 | 0xffff))
                {
                    ed.edited();
                }
            }
        }
    }
    pub fn cable_props_press(&mut self, at: P, extend: bool) {
        let Some(ed) = self.cable_props.as_mut() else {
            return;
        };
        let bounds = CableProps::bounds(self.width, self.height);
        let x = at.x as i32;
        let y = at.y as i32;
        if !bounds.contains(at) || (y < bounds.y + 24 && x > bounds.right() - 70) {
            self.cable_props = None;
            return;
        }
        for field in [Property::Group, Property::Length] {
            let area = CableProps::area(bounds, field);
            if area.contains(at) {
                ed.field = field;
                self.begin_text_selection(
                    TextField::Cable(field),
                    Viewport {
                        x: area.x + 6,
                        y: area.y + 6,
                        width: area.width - 12,
                        height: 14,
                    },
                    at,
                    extend,
                );
                return;
            }
        }
        let x = x - bounds.x;
        let y = y - bounds.y;
        match y {
            93..=115 if x >= 136 => {
                let index = ((x - 136) / 65) as usize;
                if let Some(mm) = self.preferences.lengths.get(index) {
                    ed.length = TextInput::new(metres_value(*mm), 14, false);
                    ed.changed[1] = true;
                    ed.mixed[1] = false;
                }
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
        let length = if ed.changed[1] && !ed.length.value.trim().is_empty() {
            match parse_metres(&ed.length.value) {
                Some(mm) => Some(mm),
                _ => {
                    ed.notice = "Longueur positive en mètres (trois décimales), ou vide".into();
                    return;
                }
            }
        } else {
            None
        };
        let ed = self.cable_props.take().unwrap();
        let group = ed.group.value.trim();
        let ids: Vec<_> = ed
            .ids
            .into_iter()
            .filter(|id| {
                let c = &self.doc.cables[id];
                (ed.changed[0] && c.group != group) || (ed.changed[1] && c.length_mm != length)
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
        }
        self.history.push(before);
        self.status = format!("Propriétés appliquées / {} câble(s)", ids.len());
        self.open_cable_props();
        if let Some(editor) = &mut self.cable_props {
            editor.field = ed.field;
            editor.notice.clone_from(&self.status);
        }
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
            a.cable_props_key(Chord::new(*key as u32, 0), *key as u32);
        }
        a.cable_props_key(Chord::new(0xff0d, 0), 0xff0d);
        assert_eq!(a.doc.cables[&2].length_mm, None);
        assert_eq!(a.doc.cables[&1].length_mm, Some(3000));
        a.undo(false);
        assert_eq!(a.doc.cables, initial);
        a.sel = Selection::Cable(1);
        a.open_cable_props();
        a.cable_props_key(Chord::new(0xff09, 0), 0xff09);
        a.cable_props_key(Chord::new(0x61, crate::commands::CTRL), 0x61);
        a.cable_props_key(Chord::new(0x78, 0), 0x78);
        a.cable_props_key(Chord::new(0xff0d, 0), 0xff0d);
        assert!(a.cable_props.is_some());
        assert_eq!(a.doc.cables, initial);
        a.cable_props_key(Chord::new(0x61, crate::commands::CTRL), 0x61);
        for key in b"1,250" {
            a.cable_props_key(Chord::new(*key as u32, 0), *key as u32);
        }
        a.cable_props_key(Chord::new(0xff0d, 0), 0xff0d);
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
