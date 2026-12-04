use super::{App, Result, Surface, AMBER, BG, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, WHITE};
use crate::app::{ShortcutEditor, ShortcutLayout};

impl Surface<'_> {
    pub(super) fn shortcut_editor(&self, a: &App, editor: &ShortcutEditor) -> Result<()> {
        use crate::locale::text as tr;
        let geometry = ShortcutLayout::new(a.width, a.height);
        let b = geometry.bounds;
        self.clip(b)?;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 24, PANEL)?;
        self.text(
            b.x + 8,
            b.y + 17,
            TEAL,
            &tr("ui.keyboard", "RACCOURCIS CLAVIER"),
        )?;
        self.text(b.right() - 54, b.y + 17, WHITE, &tr("ui.close", "Fermer"))?;

        let search = geometry.search;
        self.rect(
            search.x,
            search.y,
            search.width,
            search.height,
            if editor.searching() { SELECTED } else { PANEL },
        )?;
        if editor.filter.value.is_empty() && !editor.searching() {
            self.text_fit(
                search.x + 6,
                search.y + 16,
                search.width - 12,
                MUTED,
                &format!("{}  /  Ctrl+F", tr("ui.search", "Rechercher")),
            )?;
        } else {
            self.text_input(
                search.x + 6,
                search.y + 16,
                search.width - 12,
                1,
                &editor.filter,
            )?;
        }
        let list = geometry.list;
        let action = list.x + 82;
        let shortcut = list.right() - 122;
        let headings = list.y - 7;
        self.text(
            list.x + 6,
            headings,
            MUTED,
            &tr("shortcut.section", "DOMAINE"),
        )?;
        self.text(action, headings, MUTED, &tr("shortcut.command", "COMMANDE"))?;
        self.text(shortcut, headings, MUTED, &tr("shortcut.key", "RACCOURCI"))?;
        self.rect(list.x, list.y, list.width, list.height, BG)?;

        for (row, command) in editor
            .matches()
            .skip(editor.offset)
            .take(geometry.rows())
            .enumerate()
        {
            let y = list.y + row as i32 * ShortcutLayout::ROW;
            let conflict = editor
                .conflict()
                .is_some_and(|other| other == command || editor.selected == command);
            if conflict {
                self.rect(list.x, y, 3, ShortcutLayout::ROW, super::ERROR)?;
            }
            if command == editor.selected {
                self.rect(list.x + 3, y, list.width - 3, ShortcutLayout::ROW, SELECTED)?;
                if editor.capturing() {
                    self.rect(shortcut - 6, y + 3, 5, 12, super::ACTIVE)?;
                }
            }
            self.text(list.x + 6, y + 13, MUTED, command.section())?;
            self.text_fit(
                action,
                y + 13,
                (shortcut - action - 8).max(0),
                WHITE,
                &command.label(),
            )?;
            if let Some(chord) = editor.draft.chord(command) {
                self.text_fit(shortcut, y + 13, 114, TEAL, &chord.label())?;
            } else {
                self.text(shortcut, y + 13, RIM, "-")?;
            }
            if let Some((success, _)) = editor.feedback {
                if conflict || command == editor.selected {
                    self.rect(
                        shortcut - 6,
                        y + ShortcutLayout::ROW - 2,
                        114,
                        2,
                        if success { super::ACTIVE } else { super::ERROR },
                    )?;
                }
            }
        }
        for (region, name) in geometry.buttons.into_iter().zip([
            tr("shortcut.change", "Changer"),
            tr("shortcut.clear", "Effacer"),
            tr("shortcut.default", "Défaut"),
            tr("ui.all", "Tout"),
            tr("ui.apply", "Appliquer"),
        ]) {
            self.rect(region.x, region.y, region.width, region.height, PANEL)?;
            self.text_fit(region.x + 3, region.y + 15, region.width - 6, WHITE, &name)?;
        }
        if let Some(command) = editor.conflict() {
            self.text_fit(
                list.x,
                b.bottom() - 53,
                list.width,
                super::ERROR,
                &format!(
                    "Affecté à « {} » et demandé pour « {} »",
                    command.label(),
                    editor.selected.label()
                ),
            )?;
        }
        self.text_fit(
            list.x,
            b.bottom() - 40,
            list.width,
            if editor.conflict().is_some() {
                super::ERROR
            } else {
                AMBER
            },
            &editor.notice,
        )?;
        self.clear_clip()
    }
}
