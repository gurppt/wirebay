use super::{
    App, Result, Surface, AMBER, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, TEAL_DARK, WHITE,
};
use crate::app::{Drag, FileBrowser, FileDialog, LeaveChoice};

impl Surface<'_> {
    pub(super) fn file_dialog(&self, a: &App, dialog: &FileDialog) -> Result<()> {
        use crate::locale::text as tr;
        let bounds = dialog.bounds(a.width, a.height);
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
            &dialog.title(),
        )?;
        if dialog.confirms_leave() {
            return self.leave_file_dialog(a, dialog, bounds);
        }
        let close = FileDialog::close(bounds);
        let button = FileDialog::button(bounds);
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(
            close.x + 9,
            close.y + 13,
            WHITE,
            &tr("ui.cancel", "Annuler"),
        )?;
        let browse = FileDialog::browse_button(bounds);
        let area = FileDialog::input_area(bounds, false);
        if dialog.captures_text() {
            for (name, input, title) in [
                (false, &dialog.input, tr("ui.folder", "Dossier")),
                (true, &dialog.filename, tr("ui.filename", "Fichier")),
            ] {
                if name && dialog.is_batch() {
                    break;
                }
                let rect = FileDialog::input_area(bounds, name);
                self.text_fit(bounds.x + 9, rect.y + 16, 61, MUTED, &title)?;
                self.rect(rect.x, rect.y, rect.width, rect.height, PANEL)?;
                self.text_input(rect.x + 6, rect.y + 16, rect.width - 12, 1, input)?;
            }
        }
        if dialog.captures_text() {
            self.rect(browse.x, browse.y, browse.width, browse.height, PANEL)?;
            let label = if dialog.browser.is_some() {
                tr("ui.path", "Chemin")
            } else {
                tr("ui.browse", "Parcourir…")
            };
            self.text_fit(
                browse.x + 6,
                browse.y + 16,
                browse.width - 10,
                WHITE,
                &label,
            )?;
        }
        if let Some(browser) = &dialog.browser {
            let list = dialog.browse_rows(bounds);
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
        if dialog.is_batch() && dialog.browser.is_none() && dialog.captures_text() {
            let rows = FileDialog::bay_rows(bounds);
            let cabled = a.doc.cabled_ports();
            for (index, title) in [tr("ui.all", "Tout"), tr("ui.none", "Rien")]
                .into_iter()
                .enumerate()
            {
                let x = rows.x + index as i32 * 72;
                self.rect(x, bounds.y + 62, 67, 21, PANEL)?;
                self.text(x + 6, bounds.y + 77, WHITE, &title)?;
            }
            for (index, &(unit, checked)) in dialog
                .bays
                .iter()
                .skip(dialog.bay_offset)
                .take(5)
                .enumerate()
            {
                let row = rows.y + index as i32 * FileBrowser::ROW;
                let focus = dialog.bay_focus == Some(dialog.bay_offset + index);
                self.rect(
                    rows.x,
                    row,
                    rows.width,
                    FileBrowser::ROW - 1,
                    if focus { SELECTED } else { PANEL },
                )?;
                let device = a.doc.device(unit).unwrap();
                let pairs = a.doc.patch_pairs(unit);
                let label = format!(
                    "[{}]  {} / {} {} / {} points",
                    if checked { "×" } else { " " },
                    a.doc.alias(unit),
                    device.manufacturer,
                    device.name,
                    pairs
                );
                self.text_fit(
                    rows.x + 7,
                    row + 13,
                    rows.width - 164,
                    if checked { TEAL } else { WHITE },
                    &label,
                )?;
                let x = rows.right() - 150;
                let accent = super::bay_color(a, unit);
                self.rect(x, row + 3, 144, 13, DARK)?;
                self.rect(x, row + 9, 144, 1, accent)?;
                let step = pairs.div_ceil(48).max(1);
                for pair in (1..=pairs).step_by(step) {
                    let at = x + 3 + ((pair - 1) * 138 / pairs) as i32;
                    for (socket, y) in [("top", 5), ("bottom", 12)] {
                        let end =
                            crate::document::End::new(unit, format!("rear-{socket}-{pair:02}"));
                        if a.doc.socket(&end).is_some() {
                            let color = if cabled.attached(&end).is_some() {
                                accent
                            } else {
                                RIM
                            };
                            self.rect(at, row + y, 2, 2, color)?;
                        }
                    }
                }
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
                if dialog.is_batch() {
                    "Tab : dossier   ↑ ↓ : baie   Espace : cocher"
                } else {
                    "Tab : parcourir / Maj+Tab : changer de champ"
                }
            };
            (hint, MUTED)
        } else {
            (dialog.notice.as_str(), AMBER)
        };
        self.text_fit(
            area.x,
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
            &dialog.action_label(),
        )
    }

    fn leave_file_dialog(
        &self,
        app: &App,
        dialog: &FileDialog,
        bounds: crate::layout::Viewport,
    ) -> Result<()> {
        self.text_fit(
            bounds.x + 9,
            bounds.y + 53,
            bounds.width - 18,
            AMBER,
            &dialog.notice,
        )?;
        for choice in LeaveChoice::ALL {
            let rect = choice.bounds(bounds);
            let hovered = dialog.leave_hover == Some(choice);
            let focused = dialog.leave_focus == choice;
            let pressed = matches!(app.drag, Some(Drag::FileChoice(active)) if active == choice);
            let fill = if pressed && hovered {
                SELECTED
            } else if hovered {
                TEAL_DARK
            } else {
                PANEL
            };
            self.rect(rect.x, rect.y, rect.width, rect.height, fill)?;
            if focused {
                self.rect(rect.x, rect.bottom() - 1, rect.width, 1, TEAL)?;
            }
            self.text_fit(
                rect.x + 8,
                rect.y + 16,
                rect.width - 16,
                WHITE,
                &choice.label(),
            )?;
        }
        Ok(())
    }
}
