use super::*;
use crate::app::PreferencesDialog;

impl Surface<'_> {
    pub(super) fn preferences(&self, a: &App, d: &PreferencesDialog) -> Result<()> {
        let b = PreferencesDialog::bounds(a.width, a.height);
        let x = b.x;
        let y = b.y;
        self.rect(x, y, b.width, b.height, DARK)?;
        self.rim(b, RIM)?;
        self.rect(x + 1, y + 1, b.width - 2, 22, PANEL)?;
        self.text(x + 9, y + 16, TEAL, "PRÉFÉRENCES")?;
        self.text(x + 9, y + 50, MUTED, "Favoris (mm)")?;
        let lengths = Viewport {
            x: x + 110,
            y: y + 35,
            width: b.width - 122,
            height: 23,
        };
        self.rim(lengths, if d.field == 0 { ACTIVE } else { RIM })?;
        self.text_fit(x + 116, y + 50, lengths.width - 12, WHITE, &d.lengths)?;
        self.text(
            x + 9,
            y + 75,
            WHITE,
            if d.draft.effects {
                "[×] Flash de connexion"
            } else {
                "[ ] Flash de connexion"
            },
        )?;
        for (i, (name, colors)) in [
            ("Modules", d.draft.devices.as_slice()),
            ("Câbles", d.draft.cables.as_slice()),
            ("Étiquettes", d.draft.labels.as_slice()),
        ]
        .into_iter()
        .enumerate()
        {
            let at = y + 90 + i as i32 * 28;
            self.text(x + 9, at + 15, MUTED, name)?;
            for (slot, &color) in colors.iter().enumerate() {
                let area = Viewport {
                    x: x + 110 + slot as i32 * 26,
                    y: at,
                    width: 23,
                    height: 20,
                };
                self.rect(area.x, area.y, area.width, area.height, color)?;
                if d.field == i + 1 && d.slot == slot {
                    self.rim(area, PICKED)?;
                }
            }
        }
        if d.field > 0 {
            self.text(x + 9, y + 188, WHITE, &format!("RGB   #{}", d.hex))?;
        }
        self.text_fit(
            x + 9,
            y + 218,
            b.width - 18,
            if d.error.is_empty() { MUTED } else { AMBER },
            if d.error.is_empty() {
                "Tab : palette   ← → : couleur   Saisie : six chiffres RGB"
            } else {
                &d.error
            },
        )?;
        for (at, label, fill) in [
            (x + 8, "Annuler", PANEL),
            (x + 125, "Réinitialiser", PANEL),
            (b.right() - 112, "Appliquer", TEAL_DARK),
        ] {
            self.rect(at, y + 232, 104, 24, fill)?;
            self.text(at + 6, y + 248, WHITE, label)?;
        }
        Ok(())
    }
}
