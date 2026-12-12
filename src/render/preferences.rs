use super::*;
use crate::{app::PreferencesDialog, locale::text as tr};

impl Surface<'_> {
    pub(super) fn preferences(&self, a: &App, d: &PreferencesDialog) -> Result<()> {
        let b = PreferencesDialog::bounds(a.width, a.height);
        let x = b.x;
        let y = b.y;
        self.rect(x, y, b.width, b.height, DARK)?;
        self.rim(b, RIM)?;
        self.rect(x + 1, y + 1, b.width - 2, 22, PANEL)?;
        self.text(x + 9, y + 16, TEAL, &tr("ui.preferences", "PRÉFÉRENCES"))?;
        self.text(x + 9, y + 50, MUTED, &tr("ui.favorites", "Favoris (m)"))?;
        for (i, area) in PreferencesDialog::lengths(b).into_iter().enumerate() {
            self.rim(area, if d.field == i { ACTIVE } else { RIM })?;
            self.text_input(area.x + 4, area.y + 15, area.width - 8, 1, &d.lengths[i])?;
        }
        self.text_fit(
            x + 9,
            y + 75,
            308,
            WHITE,
            &format!(
                "[{}] {}",
                if d.draft.effects { "×" } else { " " },
                tr("ui.animations", "Animations de l’interface")
            ),
        )?;
        self.rect(x + 322, y + 61, b.width - 334, 21, PANEL)?;
        self.text_fit(
            x + 328,
            y + 75,
            b.width - 344,
            WHITE,
            &format!("{}  {}", tr("ui.language", "Langue"), d.draft.language),
        )?;
        self.text(x + 9, y + 105, MUTED, &tr("ui.palette", "Palette"))?;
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
        let hex = Viewport {
            x: x + 110,
            y: y + 183,
            width: 82,
            height: 22,
        };
        self.rim(hex, if d.field == 4 { ACTIVE } else { RIM })?;
        self.text(hex.x + 4, y + 198, MUTED, "#")?;
        self.text_input(hex.x + 14, y + 198, 60, 1, &d.hex)?;
        self.text_fit(
            x + 212,
            y + 198,
            b.width - 226,
            WHITE,
            &format!(
                "[{}] {}",
                if d.draft.check_updates { "×" } else { " " },
                tr("ui.update_weekly", "Vérifier au démarrage (7 j)")
            ),
        )?;
        let slack = PreferencesDialog::cable_slack_slider(b);
        let value = i32::from(d.draft.cable_slack);
        self.text_fit(
            x + 9,
            slack.y + 12,
            slack.x - x - 15,
            MUTED,
            &tr("ui.cable_slack", "Mou des câbles"),
        )?;
        if d.field == PreferencesDialog::SLACK_FIELD {
            self.rim(
                Viewport {
                    x: slack.x - 3,
                    width: slack.width + 6,
                    ..slack
                },
                ACTIVE,
            )?;
        }
        self.rect(slack.x, slack.y + 5, slack.width, 6, PANEL)?;
        let marker = slack.x + ((slack.width - 1) * value + 50) / 100;
        self.rect(marker - 2, slack.y + 1, 5, 14, TEAL)?;
        self.text(
            slack.right() + 8,
            slack.y + 12,
            MUTED,
            &format!("{value} %"),
        )?;
        self.text_fit(
            x + 9,
            y + 241,
            b.width - 18,
            if d.error.is_empty() && a.theme_issue.is_none() {
                MUTED
            } else {
                AMBER
            },
            if d.error.is_empty() {
                a.theme_issue
                    .as_deref()
                    .unwrap_or("Tab : champ   /   Mou : flèches   /   Palette : RGB ou hexadécimal")
            } else {
                &d.error
            },
        )?;
        for (at, label, fill) in [
            (x + 8, tr("ui.cancel", "Annuler"), PANEL),
            (x + 125, tr("ui.reset", "Réinitialiser"), PANEL),
            (b.right() - 112, tr("ui.apply", "Appliquer"), TEAL_DARK),
        ] {
            self.rect(at, y + 255, 104, 24, fill)?;
            self.text(at + 6, y + 271, WHITE, &label)?;
        }
        let theme = PreferencesDialog::theme_button(b);
        self.rect(theme.x, theme.y, theme.width, theme.height, PANEL)?;
        if let Some(y) = self.text_baseline(theme.y, theme.bottom(), MAIN_CELL) {
            self.text_fit(
                theme.x + 6,
                y,
                theme.width - 12,
                WHITE,
                "Recharger le thème",
            )?;
        }
        Ok(())
    }
}
