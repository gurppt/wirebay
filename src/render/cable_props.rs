use super::*;
use crate::cable_props::{CableProps, Property};

impl Surface<'_> {
    pub(super) fn cable_properties(&self, a: &App, ed: &CableProps) -> Result<()> {
        self.rect(0, 0, a.width, a.height, BG)?;
        self.rect(0, 0, a.width, 38, DARK)?;
        self.text(
            12,
            24,
            TEAL,
            &format!("CORDONS   /   {} selectionne(s)", ed.ids.len()),
        )?;
        self.rect(a.width - 100, 7, 90, 24, PANEL)?;
        self.text(a.width - 92, 23, WHITE, "Fermer / Esc")?;
        for (i, (field, y, label, value, empty)) in [
            (Property::Group, 86, "GROUPE", &ed.group, "Sans groupe"),
            (
                Property::Length,
                153,
                "LONGUEUR PHYSIQUE (mm)",
                &ed.length,
                "Inconnue",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            self.text(12, y - 10, MUTED, label)?;
            self.rect(
                12,
                y,
                a.width - 24,
                28,
                if ed.field == field { TEAL } else { RIM },
            )?;
            self.rect(13, y + 1, a.width - 26, 26, DARK)?;
            let shown = if ed.mixed[i] {
                "Valeurs multiples"
            } else if value.is_empty() {
                empty
            } else {
                value
            };
            self.text(
                20,
                y + 18,
                if value.is_empty() { MUTED } else { WHITE },
                shown,
            )?;
        }
        self.text(12, 201, MUTED, "FICHES PHYSIQUES")?;
        self.text(20, 220, WHITE, &format!("A  {}", ed.terminations[0]))?;
        self.text(20, 239, WHITE, &format!("B  {}", ed.terminations[1]))?;
        if ed.insert_y {
            self.text(
                20,
                258,
                WHITE,
                &format!("C  {} / RETURN", ed.terminations[2]),
            )?;
        }
        self.rect(12, 280, 146, 30, PANEL)?;
        self.text(20, 300, WHITE, "Appliquer / Entree")?;
        self.rect(0, a.height - FOOT, a.width, FOOT, DARK)?;
        self.text(12, a.height - 9, MUTED, &ed.notice)
    }
}
