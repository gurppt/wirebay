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
        self.text(x + 9, y + 105, MUTED, "Palette")?;
        for (slot, &color) in d.draft.devices.iter().enumerate() {
            let area = Viewport {
                x: x + 110 + slot as i32 * 26,
                y: y + 90,
                width: 23,
                height: 20,
            };
            self.rect(area.x, area.y, area.width, area.height, color)?;
            if d.slot == slot {
                self.rim(area, PICKED)?;
            }
        }
        let rgb = d.draft.devices[d.slot];
        for (index, area) in PreferencesDialog::channels(b).into_iter().enumerate() {
            let value = ((rgb >> (8 * (2 - index))) & 255) as i32;
            self.text(x + 85, area.y + 12, MUTED, ["R", "V", "B"][index])?;
            self.rect(area.x, area.y + 5, area.width, 6, PANEL)?;
            let marker = area.x + (area.width - 1) * value / 255;
            self.rect(marker - 2, area.y + 1, 5, 14, [RED, GREEN, BLUE][index])?;
            self.text(area.right() + 8, area.y + 12, MUTED, &value.to_string())?;
        }
        if d.field > 0 {
            self.text(x + 110, y + 198, WHITE, &format!("#{}", d.hex))?;
        }
        self.text_fit(
            x + 9,
            y + 218,
            b.width - 18,
            if d.error.is_empty() { MUTED } else { AMBER },
            if d.error.is_empty() {
                "Tab : palette   ← → : couleur   Cliquer sur R, V, B ou saisir le code hexadécimal"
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
