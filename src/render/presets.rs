use super::{App, Result, Surface, AMBER, BG, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, WHITE};
use crate::app::{TablePanel, PRESET_ACTIONS};

impl Surface<'_> {
    pub(super) fn preset_panel(&self, a: &App) -> Result<()> {
        let state = a.presets.as_ref().unwrap();
        let presets = a.doc.presets();
        let panel = TablePanel::new(a.width, a.height, 620);
        let b = panel.bounds;
        let close = panel.close;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        self.text(b.x + 9, b.y + 16, TEAL, "PRESETS DE FAÇADE")?;
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 13, close.y + 13, WHITE, "Fermer")?;

        let list = panel.list;
        let count_x = list.x + list.width * 2 / 3;
        let status_x = list.x + list.width * 5 / 6;
        self.text(list.x + 6, list.y - 7, MUTED, "NOM DU PRESET")?;
        self.text(count_x, list.y - 7, MUTED, "CORDONS")?;
        self.text(status_x, list.y - 7, MUTED, "ÉTAT")?;
        self.rect(list.x, list.y, list.width, list.height, BG)?;
        for (row, (name, patch)) in presets
            .iter()
            .skip(state.offset)
            .take(panel.rows())
            .enumerate()
        {
            let y = list.y + row as i32 * TablePanel::ROW;
            if state.offset + row == state.selected {
                self.rect(list.x, y, list.width, TablePanel::ROW, SELECTED)?;
            }
            self.text_fit(list.x + 6, y + 15, count_x - list.x - 12, WHITE, name)?;
            self.text(count_x, y + 15, MUTED, &patch.cord_count().to_string())?;
            if state.invalid.contains_key(name) {
                self.text(status_x, y + 15, AMBER, "À vérifier")?;
            } else {
                self.text(status_x, y + 15, TEAL, "Prêt")?;
            }
        }
        let selected = presets.keys().nth(state.selected);
        let secondary = selected.and_then(|name| state.invalid.get(name));
        let notice = if !state.notice.is_empty() {
            state.notice.as_str()
        } else if let Some(error) = secondary {
            error
        } else if presets.is_empty() {
            "Capturer mémorise le brassage courant."
        } else {
            "Rappeler applique le preset / Ctrl+Z restaure le brassage précédent."
        };
        self.text_fit(
            list.x + 5,
            b.bottom() - 69,
            list.width - 10,
            if secondary.is_some() || !state.notice.is_empty() {
                AMBER
            } else {
                MUTED
            },
            notice,
        )?;
        let input = state.name.as_ref();
        if let Some(input) = input {
            let y = b.bottom() - 61;
            self.rect(list.x, y, list.width, 22, SELECTED)?;
            self.text_fit(
                list.x + 5,
                y + 15,
                list.width - 10,
                WHITE,
                &format!("Nom   {input}_"),
            )?;
        }
        for (index, (area, label)) in panel.actions.into_iter().zip(PRESET_ACTIONS).enumerate() {
            let (enabled, label) = if input.is_some() {
                if index > 0 {
                    break;
                }
                (true, "Valider")
            } else {
                (index == 0 || selected.is_some(), label)
            };
            self.rect(area.x, area.y, area.width, area.height, PANEL)?;
            self.text_fit(
                area.x + 6,
                area.y + 15,
                area.width - 12,
                if enabled { WHITE } else { RIM },
                label,
            )?;
        }
        Ok(())
    }
}
