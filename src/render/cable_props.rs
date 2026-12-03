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
        for (i, (field, top, width, label, value, empty)) in [
            (
                Property::Group,
                48,
                b.width - 16,
                "Groupe",
                &ed.group,
                "Sans groupe",
            ),
            (
                Property::Length,
                93,
                120,
                "Longueur (mm)",
                &ed.length,
                "Inconnue",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.text(x + 9, y + top - 7, MUTED, label)?;
            let area = Viewport {
                x: x + 8,
                y: y + top,
                width,
                height: 22,
            };
            self.rect(area.x, area.y, area.width, area.height, BG)?;
            self.rim(area, if ed.field == field { ACTIVE } else { RIM })?;
            let shown = if ed.mixed[i] {
                "Mixte"
            } else if value.is_empty() {
                empty
            } else {
                value
            };
            self.text_fit(x + 14, area.y + 15, width - 12, WHITE, shown)?;
        }
        for (index, mm) in a.preferences.lengths.iter().enumerate() {
            let at = x + 136 + index as i32 * 65;
            if at + 60 > b.right() {
                break;
            }
            self.rect(at, y + 93, 60, 22, PANEL)?;
            let label = if mm % 1000 == 0 {
                format!("{} m", mm / 1000)
            } else {
                format!("{mm} mm")
            };
            self.text_fit(at + 4, y + 108, 52, WHITE, &label)?;
        }
        self.text(x + 9, y + 142, MUTED, "Couleur")?;
        for (index, &color) in a.preferences.cables.iter().enumerate() {
            let area = Viewport {
                x: x + 79 + index as i32 * 24,
                y: y + 128,
                width: 20,
                height: 20,
            };
            self.rect(area.x, area.y, area.width, area.height, color)?;
            if ed.color == Some(index) {
                self.rim(area, WHITE)?;
            }
        }
        let ends = if ed.insert_y {
            format!(
                "A {}   B {}   C {}",
                ed.terminations[0], ed.terminations[1], ed.terminations[2]
            )
        } else {
            format!("A {}   B {}", ed.terminations[0], ed.terminations[1])
        };
        self.text_fit(x + 9, y + 168, b.width - 18, MUTED, &ends)?;
        self.text_fit(x + 9, y + 194, b.width - 18, MUTED, &ed.notice)?;
        if a.available(crate::commands::Command::EditMultipair) {
            self.rect(x + 8, y + 206, 166, 25, PANEL)?;
            self.text(x + 15, y + 222, WHITE, "Multipaire…")?;
        }
        self.rect(b.right() - 128, y + 206, 119, 25, TEAL_DARK)?;
        self.text(b.right() - 119, y + 222, WHITE, "Appliquer / Entrée")
    }
}
