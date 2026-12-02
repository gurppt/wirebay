use super::{App, Result, Surface, AMBER, BG, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, WHITE};
use crate::app::{ShortcutEditor, ShortcutLayout};

impl Surface<'_> {
    pub(super) fn shortcut_editor(&self, a: &App, editor: &ShortcutEditor) -> Result<()> {
        let geometry = ShortcutLayout::new(a.width, a.height);
        let b = geometry.bounds;
        self.rect(0, 0, a.width, a.height, BG)?;
        self.clip(b)?;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 24, PANEL)?;
        self.text(b.x + 8, b.y + 17, TEAL, "RACCOURCIS CLAVIER")?;
        self.text(b.right() - 54, b.y + 17, WHITE, "Fermer")?;

        let search = geometry.search;
        self.rect(
            search.x,
            search.y,
            search.width,
            search.height,
            if editor.searching() { SELECTED } else { PANEL },
        )?;
        let query = if editor.filter.is_empty() {
            "Rechercher  /  Ctrl+F"
        } else {
            editor.filter.as_str()
        };
        self.text_fit(search.x + 6, search.y + 16, search.width - 12, MUTED, query)?;
        let list = geometry.list;
        let action = list.x + 82;
        let shortcut = list.right() - 122;
        let headings = list.y - 7;
        self.text(list.x + 6, headings, MUTED, "DOMAINE")?;
        self.text(action, headings, MUTED, "COMMANDE")?;
        self.text(shortcut, headings, MUTED, "RACCOURCI")?;
        self.rect(list.x, list.y, list.width, list.height, BG)?;

        for (row, command) in editor
            .matches()
            .skip(editor.offset)
            .take(geometry.rows())
            .enumerate()
        {
            let y = list.y + row as i32 * ShortcutLayout::ROW;
            if command == editor.selected {
                self.rect(list.x, y, list.width, ShortcutLayout::ROW, SELECTED)?;
            }
            self.text(list.x + 6, y + 13, MUTED, command.section())?;
            self.text_fit(
                action,
                y + 13,
                (shortcut - action - 8).max(0),
                WHITE,
                command.label(),
            )?;
            if let Some(chord) = editor.draft.chord(command) {
                self.text_fit(shortcut, y + 13, 114, TEAL, &chord.label())?;
            } else {
                self.text(shortcut, y + 13, RIM, "-")?;
            }
        }
        for (region, name) in
            geometry
                .buttons
                .into_iter()
                .zip(["Changer", "Effacer", "Defaut", "Tout", "Appliquer"])
        {
            self.rect(region.x, region.y, region.width, region.height, PANEL)?;
            self.text_fit(region.x + 3, region.y + 15, region.width - 6, WHITE, name)?;
        }
        self.text_fit(list.x, b.bottom() - 40, list.width, AMBER, &editor.notice)?;
        self.clear_clip()
    }
}
