use super::*;
use crate::cable_props::{CableProps, Property};

impl Surface<'_> {
    pub(super) fn cable_properties(&self, a: &App, ed: &CableProps) -> Result<()> {
        let b = CableProps::bounds(a.width, a.height);
        let x = b.x;
        let y = b.y;
        self.rect(x, y, b.width, b.height, DARK)?;
        self.rim(b, RIM)?;
        self.rect(x + 1, y + 1, b.width - 2, 22, PANEL)?;
        self.text(
            x + 9,
            y + 16,
            TEAL,
            &format!("PROPRIÉTÉS / {} câble(s)", ed.ids.len()),
        )?;
        self.text(b.right() - 52, y + 16, WHITE, "Fermer")?;
        for (i, (field, label, input, empty)) in [
            (Property::Group, "Groupe", &ed.group, "Sans groupe"),
            (Property::Length, "Longueur (m)", &ed.length, "Inconnue"),
        ]
        .into_iter()
        .enumerate()
        {
            let area = CableProps::area(b, field);
            let room = area.width - 12;
            self.text(x + 9, area.y - 7, MUTED, label)?;
            self.rect(area.x, area.y, area.width, area.height, BG)?;
            self.rim(area, if ed.field == field { ACTIVE } else { RIM })?;
            if !ed.mixed[i] && (ed.field == field || !input.value.is_empty()) {
                self.text_input(area.x + 6, area.y + 15, room, 1, input)?;
            } else {
                self.text_fit(
                    area.x + 6,
                    area.y + 15,
                    room,
                    MUTED,
                    if ed.mixed[i] { "Mixte" } else { empty },
                )?;
            }
        }
        for (index, mm) in a.preferences.lengths.iter().enumerate() {
            let at = x + 136 + index as i32 * 65;
            if at + 60 > b.right() {
                break;
            }
            self.rect(at, y + 93, 60, 22, PANEL)?;
            let label = wirebay::document::inventory::metres(*mm);
            self.text_fit(at + 4, y + 108, 52, WHITE, &label)?;
        }
        let ends = if let Some(kind) = ed.kind {
            self.text_fit(x + 9, y + 163, b.width - 18, TEAL, kind)?;
            format!(
                "A {}   B {}   C {}",
                ed.terminations[0], ed.terminations[1], ed.terminations[2]
            )
        } else {
            format!("A {}   B {}", ed.terminations[0], ed.terminations[1])
        };
        self.text_fit(x + 9, y + 142, b.width - 18, MUTED, &ends)?;
        self.text_fit(x + 9, y + 194, b.width - 18, MUTED, &ed.notice)?;
        if a.available(crate::commands::Command::EditMultipair) {
            self.rect(x + 8, y + 206, 166, 25, PANEL)?;
            self.text(x + 15, y + 222, WHITE, "Multipaire…")?;
        }
        self.rect(b.right() - 128, y + 206, 119, 25, TEAL_DARK)?;
        self.text(b.right() - 119, y + 222, WHITE, "Appliquer / Entrée")
    }
}
