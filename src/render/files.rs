use super::{
    App, Result, Surface, AMBER, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, TEAL_DARK, WHITE,
};
use crate::app::FileDialog;

impl Surface<'_> {
    pub(super) fn file_dialog(&self, a: &App, dialog: &FileDialog) -> Result<()> {
        let bounds = FileDialog::bounds(a.width, a.height);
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
        if !dialog.input.is_empty() || dialog.captures_text() {
            self.rect(
                input_x,
                bounds.y + 33,
                bounds.width - 18,
                24,
                if dialog.replace_text { SELECTED } else { PANEL },
            )?;
            let room = bounds.width - 30;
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
        let (notice, color) = if dialog.notice.is_empty() && dialog.captures_text() {
            ("Chemin du fichier JSON / Ctrl+A pour remplacer", MUTED)
        } else {
            (dialog.notice.as_str(), AMBER)
        };
        self.text_fit(input_x, bounds.y + 79, bounds.width - 18, color, notice)?;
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
