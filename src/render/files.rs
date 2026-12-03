use super::{
    App, Result, Surface, AMBER, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, TEAL_DARK, WHITE,
};
use crate::app::{FileBrowser, FileDialog};

impl Surface<'_> {
    pub(super) fn file_dialog(&self, a: &App, dialog: &FileDialog) -> Result<()> {
        let bounds = dialog.bounds(a.width, a.height);
        let close = FileDialog::close(bounds);
        let button = FileDialog::button(bounds);
        self.rect(bounds.x, bounds.y, bounds.width, bounds.height, RIM)?;
        self.rect(
            bounds.x + 1,
            bounds.y + 1,
            bounds.width - 2,
            bounds.height - 2,
            DARK,
        )?;
        self.rect(bounds.x + 1, bounds.y + 1, bounds.width - 2, 23, PANEL)?;
        self.text_fit(
            bounds.x + 9,
            bounds.y + 16,
            bounds.width - 90,
            TEAL,
            dialog.title(),
        )?;
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 9, close.y + 13, WHITE, "Annuler")?;
        let input_x = bounds.x + 9;
        let browse = FileDialog::browse_button(bounds);
        if !dialog.input.is_empty() || dialog.captures_text() {
            let input_width = if dialog.captures_text() {
                browse.x - input_x - 8
            } else {
                bounds.width - 18
            };
            self.rect(
                input_x,
                bounds.y + 33,
                input_width,
                24,
                if dialog.replace_text { SELECTED } else { PANEL },
            )?;
            let room = input_width - 12;
            let count = (room.max(0) / 6) as usize;
            let count = count.saturating_sub(1);
            let length = dialog.input.chars().count();
            let content = if length <= count {
                dialog.input.clone()
            } else {
                format!(
                    "…{}",
                    dialog
                        .input
                        .chars()
                        .skip(length - count)
                        .collect::<String>()
                )
            };
            self.text_fit(input_x + 6, bounds.y + 49, room, WHITE, &content)?;
        }
        if dialog.captures_text() {
            self.rect(browse.x, browse.y, browse.width, browse.height, PANEL)?;
            self.text_fit(
                browse.x + 6,
                browse.y + 16,
                browse.width - 10,
                WHITE,
                if dialog.browser.is_some() {
                    "Chemin"
                } else {
                    "Parcourir…"
                },
            )?;
        }
        if let Some(browser) = &dialog.browser {
            let list = FileDialog::browse_rows(bounds);
            self.text_fit(
                list.x,
                list.y - 7,
                list.width,
                TEAL,
                &browser.directory.to_string_lossy(),
            )?;
            for index in
                browser.offset..(browser.offset + FileBrowser::ROWS).min(browser.entries.len())
            {
                let y = list.y + (index - browser.offset) as i32 * FileBrowser::ROW;
                self.rect(
                    list.x,
                    y,
                    list.width,
                    FileBrowser::ROW - 1,
                    if browser.selected == index {
                        SELECTED
                    } else {
                        PANEL
                    },
                )?;
                self.text_fit(
                    list.x + 6,
                    y + 13,
                    list.width - 12,
                    WHITE,
                    &browser.label(index),
                )?;
            }
        }
        let (notice, color) = if dialog.notice.is_empty() && dialog.captures_text() {
            let hint = if let Some(browser) = &dialog.browser {
                if browser.truncated {
                    "Affichage limité aux 4 096 premières entrées / Chemin complet accessible avec Tab"
                } else {
                    "↑ ↓ : parcourir   Entrée : choisir   Tab : modifier le chemin"
                }
            } else {
                "Chemin du fichier / Tab pour parcourir / Ctrl+A pour remplacer"
            };
            (hint, MUTED)
        } else {
            (dialog.notice.as_str(), AMBER)
        };
        self.text_fit(
            input_x,
            bounds.bottom() - 56,
            bounds.width - 18,
            color,
            notice,
        )?;
        self.rect(button.x, button.y, button.width, button.height, TEAL_DARK)?;
        self.text_fit(
            button.x + 7,
            button.y + 15,
            button.width - 14,
            TEAL,
            dialog.action_label(),
        )
    }
}
