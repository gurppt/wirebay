use super::{label_color, App, Result, Surface, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, WHITE};
use crate::app::{LabelPanel, LABEL_COLORS};

impl Surface<'_> {
    pub(super) fn label_panel(&self, a: &App) -> Result<()> {
        let editor = a.label_editor.as_ref().unwrap();
        let panel = LabelPanel::new(a.width, a.height);
        let b = panel.bounds;
        let close = panel.close;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 24, PANEL)?;
        self.text_fit(
            b.x + 9,
            b.y + 16,
            b.width - 90,
            TEAL,
            &format!("ÉTIQUETTE / {}", a.doc.cable_address(&editor.end)),
        )?;
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 13, close.y + 15, WHITE, "Annuler")?;
        for (i, ((area, label), value)) in panel
            .fields
            .into_iter()
            .zip(["Texte", "Groupe"])
            .zip([&editor.value.label, &editor.value.group])
            .enumerate()
        {
            self.text(b.x + 12, area.y + 15, MUTED, label)?;
            let active = editor.field == i;
            self.rect(
                area.x,
                area.y,
                area.width,
                area.height,
                if active { SELECTED } else { PANEL },
            )?;
            let shown = if active {
                format!("{value}_")
            } else {
                value.clone()
            };
            self.text_fit(area.x + 5, area.y + 15, area.width - 10, WHITE, &shown)?;
        }
        self.text(b.x + 12, b.y + 114, MUTED, "Couleur")?;
        for (area, color) in panel.colors.into_iter().zip(LABEL_COLORS) {
            self.rect(
                area.x,
                area.y,
                area.width,
                area.height,
                if editor.value.color == color {
                    WHITE
                } else {
                    PANEL
                },
            )?;
            self.rect(
                area.x + 3,
                area.y + 3,
                area.width - 6,
                area.height - 6,
                label_color(a, color),
            )?;
        }
        for (area, label) in panel.actions.into_iter().zip(["Automatique", "Appliquer"]) {
            self.rect(area.x, area.y, area.width, area.height, PANEL)?;
            self.text(area.x + 6, area.y + 15, WHITE, label)?;
        }
        Ok(())
    }
}
