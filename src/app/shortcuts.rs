use super::App;
use crate::{
    commands::{Chord, Command, Keymap, CTRL, ENTER, ESC},
    layout::{Viewport, P},
    text_input::{TextField, TextInput},
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(super) struct Candidate {
    chord: Chord,
    displaced: Option<Command>,
}

#[derive(Default)]
enum Focus {
    #[default]
    List,
    Search,
    Capture(Option<Candidate>),
    ResetAll,
}

pub struct ShortcutEditor {
    pub draft: Keymap,
    pub(crate) filter: TextInput,
    pub offset: usize,
    pub selected: Command,
    pub notice: String,
    pub(crate) feedback: Option<(bool, Instant)>,
    focus: Focus,
    last_click: Option<(Command, std::time::Instant)>,
}

pub struct ShortcutLayout {
    pub bounds: Viewport,
    pub search: Viewport,
    pub list: Viewport,
    pub buttons: [Viewport; 5],
}

impl ShortcutLayout {
    pub const ROW: i32 = 19;
    pub fn new(width: i32, height: i32) -> Self {
        let w = (width - 24).clamp(1, 684);
        let h = (height - 24).clamp(1, 510);
        let bounds = Viewport {
            x: (width - w) / 2,
            y: (height - h) / 2,
            width: w,
            height: h,
        };
        let search = Viewport {
            x: bounds.x + 8,
            y: bounds.y + 32,
            width: bounds.width - 16,
            height: 24,
        };
        let list = Viewport {
            x: search.x,
            y: search.bottom() + 22,
            width: search.width,
            height: bounds.height - 138,
        };
        let width = list.width / 5;
        let buttons = std::array::from_fn(|i| Viewport {
            x: list.x + width * i as i32,
            y: bounds.bottom() - 34,
            width: width - 3,
            height: 23,
        });
        Self {
            bounds,
            search,
            list,
            buttons,
        }
    }

    pub fn rows(&self) -> usize {
        (self.list.height / Self::ROW).max(1) as usize
    }
}

impl ShortcutEditor {
    pub fn matches(&self) -> impl Iterator<Item = Command> + '_ {
        let filter = self.filter.value.to_lowercase();
        Command::ALL.iter().copied().filter(move |c| {
            !c.retired()
                && (filter.is_empty()
                    || c.label().to_lowercase().contains(&filter)
                    || c.section().to_lowercase().contains(&filter))
        })
    }

    pub fn capturing(&self) -> bool {
        matches!(self.focus, Focus::Capture(None))
    }

    pub fn conflict(&self) -> Option<Command> {
        match self.focus {
            Focus::Capture(Some(candidate)) => candidate.displaced,
            _ => None,
        }
    }

    pub fn searching(&self) -> bool {
        matches!(self.focus, Focus::Search)
    }

    fn notice(&mut self, message: impl Into<String>) {
        self.notice = message.into();
    }

    fn stage(&mut self, chord: Chord) {
        match self.draft.stage(self.selected, chord) {
            Ok(displaced) => {
                self.focus = Focus::Capture(Some(Candidate { chord, displaced }));
                if displaced.is_some() {
                    self.feedback = Some((false, Instant::now() + Duration::from_millis(330)));
                }
                let name = chord.label();
                self.notice(match displaced {
                    Some(other) => format!(
                        "{name} / {} ↔ {} / Entrée : réassigner · Échap : annuler",
                        self.selected.label(),
                        other.label()
                    ),
                    None => format!("{name} / Entree valide, Echap annule"),
                });
            }
            Err(error) => {
                self.feedback = Some((false, Instant::now() + Duration::from_millis(330)));
                self.notice(error);
            }
        }
    }

    fn choose_visible(&mut self, down: bool, rows: usize) {
        let commands: Vec<_> = self.matches().collect();
        if commands.is_empty() {
            return;
        }
        let current = commands.iter().position(|&c| c == self.selected);
        let index = current.map_or(0, |i| {
            if down {
                (i + 1).min(commands.len() - 1)
            } else {
                i.saturating_sub(1)
            }
        });
        self.selected = commands[index];
        if index < self.offset {
            self.offset = index;
        }
        if index >= self.offset + rows {
            self.offset = index + 1 - rows;
        }
    }

    fn change(&mut self) {
        if self.matches().any(|c| c == self.selected) {
            self.focus = Focus::Capture(None);
            self.notice("Presser le nouveau raccourci");
        }
    }

    fn reset_one(&mut self) {
        if let Some(chord) = self.selected.default_chord() {
            self.stage(chord);
        } else {
            self.draft.set(self.selected, None);
            self.focus = Focus::List;
            self.notice("Valeur par defaut restauree");
        }
    }
}

impl App {
    pub(super) fn open_shortcuts(&mut self) {
        self.shortcuts = Some(ShortcutEditor {
            draft: self.keymap.clone(),
            filter: TextInput::new(String::new(), 64, false),
            offset: 0,
            selected: Command::ALL[0],
            focus: Focus::List,
            last_click: None,
            feedback: None,
            notice: self.keymap_error.as_ref().map_or_else(
                || "Entrée sur une commande pour changer son raccourci".into(),
                |error| format!("Preferences protegees / {error}"),
            ),
        });
    }

    fn apply_shortcuts(&mut self) {
        let Some(editor) = &mut self.shortcuts else {
            return;
        };
        if editor.draft == self.keymap {
            editor.notice("Raccourcis à jour");
            return;
        }
        if self.keymap_error.is_some() {
            editor.notice("Fichier invalide protege. Corriger le fichier puis relancer Wirebay.");
            return;
        }
        let result = Keymap::config_path()
            .ok_or("Dossier de configuration introuvable".to_owned())
            .and_then(|path| editor.draft.save(&path));
        match result {
            Ok(()) => {
                self.keymap = editor.draft.clone();
                editor.focus = Focus::List;
                editor.notice("Raccourcis enregistrés");
                editor.feedback = Some((true, Instant::now() + Duration::from_millis(330)));
            }
            Err(error) => editor.notice(format!("Ecriture impossible / {error}")),
        }
    }

    pub(crate) fn shortcuts_key(&mut self, chord: Chord, sym: u32) {
        let rows = ShortcutLayout::new(self.width, self.height).rows();
        let Some(editor) = &mut self.shortcuts else {
            return;
        };
        match editor.focus {
            Focus::ResetAll => {
                if chord.key() == ENTER {
                    editor.draft = Keymap::default();
                    editor.focus = Focus::List;
                    editor.notice("Raccourcis par défaut restaurés dans le brouillon");
                } else if chord.key() == ESC {
                    editor.focus = Focus::List;
                    editor.notice("Restauration annulée");
                }
            }
            Focus::Capture(candidate) => {
                if chord.key() == ESC {
                    editor.focus = Focus::List;
                    editor.feedback = None;
                    editor.notice("Capture annulee");
                } else if chord == Chord::new(ENTER, 0) && candidate.is_some() {
                    let c = candidate.unwrap();
                    if let Some(other) = c.displaced {
                        editor.draft.set(other, None);
                    }
                    editor.draft.set(editor.selected, Some(c.chord));
                    editor.focus = Focus::List;
                    editor.notice("Raccourci modifie dans le brouillon");
                } else if !(0xffe1..=0xffee).contains(&chord.key()) {
                    editor.stage(chord);
                }
            }
            Focus::Search => match chord.key() {
                ESC | ENTER => editor.focus = Focus::List,
                _ if editor.filter.key(chord, sym) => editor.offset = 0,
                _ => (),
            },
            Focus::List => match chord.key() {
                ESC => self.shortcuts = None,
                ENTER if chord.modifiers() == CTRL => self.apply_shortcuts(),
                ENTER => editor.change(),
                0xff52 | 0xff54 => editor.choose_visible(chord.key() == 0xff54, rows),
                0xffff => {
                    editor.draft.set(editor.selected, None);
                    editor.notice("Raccourci efface");
                }
                key if key == b'f' as u32 && chord.modifiers() == CTRL => {
                    editor.focus = Focus::Search
                }
                _ => (),
            },
        }
    }

    pub(super) fn shortcuts_press(&mut self, button: u8, at: P) {
        let geometry = ShortcutLayout::new(self.width, self.height);
        let Some(editor) = &mut self.shortcuts else {
            return;
        };
        if geometry.list.contains(at) && matches!(button, 4 | 5) {
            editor.offset = if button == 4 {
                editor.offset.saturating_sub(3)
            } else {
                (editor.offset + 3).min(editor.matches().count().saturating_sub(geometry.rows()))
            };
        } else if button == 1 {
            if geometry.search.contains(at) {
                editor.focus = Focus::Search;
                let area = geometry.search;
                self.begin_text_selection(
                    TextField::Shortcut,
                    Viewport {
                        x: area.x + 6,
                        y: area.y + 7,
                        width: area.width - 12,
                        height: 14,
                    },
                    at,
                    false,
                );
            } else if let Some(i) = geometry.buttons.iter().position(|bbox| bbox.contains(at)) {
                match i {
                    0 => editor.change(),
                    1 => {
                        editor.draft.set(editor.selected, None);
                        editor.focus = Focus::List;
                        editor.notice("Raccourci efface");
                    }
                    2 => editor.reset_one(),
                    3 => {
                        editor.focus = Focus::ResetAll;
                        editor.notice(
                            "Restaurer tous les raccourcis ? Entrée : confirmer · Échap : annuler",
                        );
                    }
                    4 => self.apply_shortcuts(),
                    _ => (),
                }
            } else if geometry.list.contains(at) {
                let row = ((at.y as i32 - geometry.list.y) / ShortcutLayout::ROW) as usize;
                if row < geometry.rows() {
                    let selected = editor.matches().nth(editor.offset + row);
                    if let Some(selected) = selected {
                        editor.selected = selected;
                        editor.focus = Focus::List;
                        let now = std::time::Instant::now();
                        let is_cell = at.x >= f64::from(geometry.list.right() - 122);
                        if is_cell
                            && editor.last_click.is_some_and(|(previous, time)| {
                                previous == selected && now.duration_since(time).as_millis() <= 350
                            })
                        {
                            editor.change();
                            editor.last_click = None;
                        } else {
                            editor.last_click = is_cell.then_some((selected, now));
                        }
                    }
                }
            } else if (geometry.bounds.right() - 60..geometry.bounds.right())
                .contains(&(at.x as i32))
                && (geometry.bounds.y..geometry.bounds.y + 26).contains(&(at.y as i32))
            {
                self.shortcuts = None;
            }
        }
    }
}
