use super::{App, Selection, TablePanel, View};
use crate::layout::p;
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    layout::{Viewport, P},
};
use wirebay::document::multipair::Multipair;

pub const MULTIPAIR_WIDTH: i32 = 760;
pub const MULTIPAIR_ACTIONS: [&str; 5] =
    ["Monter", "Descendre", "Couleur", "Dissocier", "Appliquer"];

pub struct MultEditor {
    pub id: u32,
    pub pair: Multipair,
    pub length: String,
    pub capacity: String,
    pub field: Option<usize>,
}

pub struct MultPanel {
    pub editor: Option<MultEditor>,
    pub offset: usize,
    pub selected: usize,
    pub notice: String,
}

impl MultPanel {
    fn new(editor: Option<MultEditor>) -> Self {
        Self {
            editor,
            offset: 0,
            selected: 0,
            notice: String::new(),
        }
    }

    pub fn fields(panel: &TablePanel) -> [Viewport; 3] {
        let w = panel.list.width / 4;
        std::array::from_fn(|i| Viewport {
            x: panel.list.x + (if i == 0 { 0 } else { i + 1 }) as i32 * w,
            y: panel.bounds.bottom() - 61,
            width: w * if i == 0 { 2 } else { 1 } - 4,
            height: 22,
        })
    }

    fn set_row(&mut self, row: usize, total: usize, capacity: usize) {
        self.selected = row.min(total.saturating_sub(1));
        self.offset = self
            .offset
            .clamp(self.selected.saturating_sub(capacity - 1), self.selected);
    }

    fn row_count(&self, assemblies: usize) -> usize {
        self.editor
            .as_ref()
            .map_or(assemblies, |editor| editor.pair.lanes.len())
    }
}

impl MultEditor {
    fn new(id: u32, pair: Multipair) -> Self {
        Self {
            id,
            capacity: pair.lanes.len().to_string(),
            length: pair.length_mm.map(|mm| mm.to_string()).unwrap_or_default(),
            pair,
            field: None,
        }
    }

    fn resize(&mut self) -> Result<(), &'static str> {
        let capacity = self
            .capacity
            .parse::<usize>()
            .ok()
            .filter(|n| (2..=256).contains(n))
            .ok_or("Capacité physique de 2 à 256 voies")?;
        if self.pair.lanes.iter().skip(capacity).any(Option::is_some) {
            return Err("Déplacer les voies affectées avant de réduire la capacité");
        }
        self.pair.lanes.resize(capacity, None);
        Ok(())
    }

    fn finish(&mut self) -> Result<Multipair, &'static str> {
        self.resize()?;
        let mm = self.length.trim();
        self.pair.length_mm = if mm.is_empty() {
            None
        } else {
            Some(
                mm.parse::<u32>()
                    .ok()
                    .filter(|v| *v > 0)
                    .ok_or("Longueur en mm entiers positifs")?,
            )
        };
        self.pair.name = self.pair.name.trim().to_owned();
        Ok(self.pair.clone())
    }
}

pub(crate) struct RibbonTransition {
    start: std::time::Instant,
    pub expires: std::time::Instant,
    pub releasing: bool,
    pub pair: Multipair,
    pub id: u32,
}

impl RibbonTransition {
    pub fn progress(&self) -> f64 {
        let t = self.start.elapsed().as_secs_f64().min(0.3) / 0.3;
        let smooth = t * t * (3. - 2. * t);
        if self.releasing {
            1. - smooth
        } else {
            smooth
        }
    }
}

impl App {
    pub(super) fn open_multipairs(&mut self) {
        self.multipair_panel = Some(MultPanel::new(None));
    }

    pub(crate) fn selected_multipair(&self) -> Option<(u32, &Multipair)> {
        let selected = self.selected_ids();
        let (id, pair) = self.doc.multipair_for(*selected.first()?)?;
        selected
            .iter()
            .all(|id| pair.member_ids().any(|member| member == *id))
            .then_some((id, pair))
    }

    pub(super) fn assemble_selection(&mut self) {
        let result = (|| {
            let id = self.doc.next_multipair()?;
            let mut pair = self.doc.propose_multipair(&self.selected_ids())?;
            pair.name = format!("MP{id:02}");
            self.edit_multipair(id, Some(pair))?;
            Ok::<_, String>(id)
        })();
        match result {
            Ok(id) => {
                self.focus_multipair(id);
                self.start_ribbon_transition(id, self.doc.multipairs()[&id].clone(), false);
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn dissolve_selection(&mut self) {
        if let Some((id, pair)) = self.selected_multipair() {
            let pair = pair.clone();
            if let Err(error) = self.edit_multipair(id, None) {
                self.status = error;
                return;
            }
            self.shown_multipair = None;
            self.start_ribbon_transition(id, pair, true);
            self.status = format!("MP{id:02} dissocié / voies toujours câblées");
        }
    }

    fn start_ribbon_transition(&mut self, id: u32, pair: Multipair, releasing: bool) {
        if cfg!(unix) && self.preferences.effects {
            let start = std::time::Instant::now();
            self.ribbon_transition = Some(RibbonTransition {
                start,
                expires: start + std::time::Duration::from_millis(300),
                releasing,
                pair,
                id,
            });
        }
    }

    pub(super) fn open_multipair(&mut self) {
        if let Some((id, pair)) = self.selected_multipair() {
            self.multipair_panel = Some(MultPanel::new(Some(MultEditor::new(id, pair.clone()))));
        }
    }

    fn multipair_action(&mut self, action: usize) {
        let state = self.multipair_panel.as_mut().unwrap();
        let Some(editor) = &mut state.editor else {
            let Some((&id, pair)) = self.doc.multipairs().iter().nth(state.selected) else {
                return;
            };
            if action == 4 {
                self.multipair_panel =
                    Some(MultPanel::new(Some(MultEditor::new(id, pair.clone()))));
            } else if action == 3 {
                self.focus_multipair(id);
            }
            return;
        };
        state.notice.clear();
        let rows = TablePanel::new(self.width, self.height, MULTIPAIR_WIDTH).rows();
        match action {
            0 | 1 => {
                if let Err(error) = editor.resize() {
                    state.notice = error.into();
                    return;
                }
                let index = state.selected.min(editor.pair.lanes.len() - 1);
                let next = if action == 0 {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(editor.pair.lanes.len() - 1)
                };
                let total = editor.pair.lanes.len();
                editor.pair.lanes.swap(index, next);
                state.set_row(next, total, rows);
            }
            2 => {
                editor.pair.color = match editor.pair.color {
                    None => Some(0),
                    Some(i) if i + 1 < crate::document::Cable::COLOR_COUNT => Some(i + 1),
                    _ => None,
                }
            }
            3 | 4 => {
                let id = editor.id;
                if action == 3 && !self.doc.multipairs().contains_key(&id) {
                    return;
                }
                let result = if action == 4 {
                    editor.finish().map(Some)
                } else {
                    Ok(None)
                };
                let result = result
                    .map_err(str::to_owned)
                    .and_then(|pair| self.edit_multipair(id, pair));
                match result {
                    Ok(()) if action == 4 => self.focus_multipair(id),
                    Ok(()) => {
                        self.multipair_panel = None;
                        self.reset_edit();
                        self.status = "Multipaire dissocié / voies toujours câblées".into();
                    }
                    Err(error) => self.multipair_panel.as_mut().unwrap().notice = error,
                }
            }
            _ => (),
        }
    }

    pub(super) fn focus_multipair(&mut self, id: u32) {
        self.multipair_panel = None;
        self.matrix = None;
        self.activate(View::Rear);
        self.reset_edit();
        let pair = &self.doc.multipairs()[&id];
        let selected = pair
            .member_ids()
            .filter(|id| self.doc.cables.contains_key(id))
            .collect();
        self.sel = Selection::Group(selected);
        self.shown_multipair = Some(id);
        self.status = format!(
            "M{id:03} / {} / {} sur {} voies",
            pair.name,
            pair.connected(&self.doc),
            pair.lanes.len()
        );
    }

    pub(super) fn multipair_press(&mut self, button: u8, at: P) {
        let panel = TablePanel::new(self.width, self.height, MULTIPAIR_WIDTH);
        let state = self.multipair_panel.as_mut().unwrap();
        let total = state.row_count(self.doc.multipairs().len());
        if panel.list.contains(at) && matches!(button, 4 | 5) {
            if button == 4 {
                state.offset = state.offset.saturating_sub(3);
            } else {
                state.offset = (state.offset + 3).min(total.saturating_sub(panel.rows()));
            }
        } else if button == 1 {
            if panel.close.contains(at) || !panel.bounds.contains(at) {
                self.multipair_panel = None;
            } else if let Some(action) = panel.actions.iter().position(|v| v.contains(at)) {
                self.multipair_action(action);
            } else if let Some(index) = MultPanel::fields(&panel)
                .iter()
                .position(|v| v.contains(at))
            {
                if let Some(editor) = &mut state.editor {
                    editor.field = Some(index);
                }
            } else if panel.list.contains(at) {
                if let Some(editor) = &mut state.editor {
                    editor.field = None;
                    if let Err(error) = editor.resize() {
                        state.notice = error.into();
                    }
                }
                let row = ((at.y as i32 - panel.list.y) / TablePanel::ROW) as usize;
                if row < panel.rows() {
                    state.set_row(
                        state.offset + row,
                        state.row_count(self.doc.multipairs().len()),
                        panel.rows(),
                    );
                }
            }
        }
    }

    pub(super) fn reverse_lane(&mut self) {
        let state = self.multipair_panel.as_mut().unwrap();
        let Some(editor) = &mut state.editor else {
            return;
        };
        if let Some(Some(lane)) = editor.pair.lanes.get_mut(state.selected) {
            let defaults = (editor.pair.left, editor.pair.right);
            let (a, b) = lane.plugs.unwrap_or(defaults);
            lane.reversed = !lane.reversed;
            lane.plugs = ((b, a) != defaults).then_some((b, a));
            state.notice = "Voie inversée A/B".into();
        }
    }

    pub(crate) fn ribbon_pair(&self) -> Option<(u32, &Multipair)> {
        if let Some(editor) = self
            .multipair_panel
            .as_ref()
            .and_then(|state| state.editor.as_ref())
        {
            return Some((editor.id, &editor.pair));
        }
        if let Some(t) = self.ribbon_transition.as_ref().filter(|t| t.releasing) {
            return Some((t.id, &t.pair));
        }
        let id = self.shown_multipair?;
        Some((id, self.doc.multipairs().get(&id)?))
    }

    pub(crate) fn ribbon(&self) -> Option<Ribbon> {
        let (id, pair) = self.ribbon_pair()?;
        let mut center_a = p(0., 0.);
        let mut center_b = p(0., 0.);
        let branches: Vec<_> = pair
            .lanes
            .iter()
            .flatten()
            .filter_map(|lane| {
                let cable = self.doc.cables.get(&lane.cable)?;
                if self.folded_owner(cable.a.unit).is_some()
                    || self.folded_owner(cable.b.unit).is_some()
                {
                    return None;
                }
                let (a, b) = if lane.reversed {
                    (&cable.b, &cable.a)
                } else {
                    (&cable.a, &cable.b)
                };
                let a = self.camera.screen(self.layout.anchor(a));
                let b = self.camera.screen(self.layout.anchor(b));
                center_a = center_a + a;
                center_b = center_b + b;
                Some((a, b))
            })
            .collect();
        if branches.is_empty() {
            return None;
        }
        let count = branches.len() as f64;
        let dock = |t| (center_a + (center_b - center_a) * t) * (1. / count);
        Some(Ribbon {
            id,
            branches,
            start: dock(0.30),
            end: dock(0.70),
        })
    }

    pub(super) fn multipair_key(&mut self, chord: Chord, sym: u32) {
        let state = self.multipair_panel.as_mut().unwrap();
        let total = state.row_count(self.doc.multipairs().len());
        let rows = TablePanel::new(self.width, self.height, MULTIPAIR_WIDTH).rows();
        let key = chord.key();
        match key {
            ESC => {
                if let Some(editor) = state
                    .editor
                    .as_mut()
                    .filter(|editor| editor.field.is_some())
                {
                    editor.field = None;
                } else {
                    self.multipair_panel = None;
                }
            }
            ENTER => self.multipair_action(4),
            0xff52 | 0xff54 => {
                if chord.modifiers() == CTRL {
                    self.multipair_action(usize::from(key == 0xff54));
                } else {
                    if let Some(editor) = &mut state.editor {
                        editor.field = None;
                    }
                    let row = if key == 0xff52 {
                        state.selected.saturating_sub(1)
                    } else {
                        state.selected + 1
                    };
                    state.set_row(row, total, rows);
                }
            }
            0xff09 => {
                if let Some(editor) = &mut state.editor {
                    editor.field = match editor.field {
                        Some(2) => None,
                        previous => Some(previous.map_or(0, |field| field + 1)),
                    };
                }
            }
            0x72 if state
                .editor
                .as_ref()
                .is_some_and(|editor| editor.field.is_none()) =>
            {
                self.reverse_lane();
            }
            _ => {
                let Some(editor) = &mut state.editor else {
                    return;
                };
                let Some(field) = editor.field else {
                    return;
                };
                let text = match field {
                    0 => &mut editor.pair.name,
                    1 => &mut editor.capacity,
                    _ => &mut editor.length,
                };
                if key == 0xff08 {
                    text.pop();
                } else if key == u32::from(b'a') && chord.modifiers() == CTRL {
                    text.clear();
                } else if chord.modifiers() & !SHIFT == 0
                    && text.chars().count() < if field == 0 { 48 } else { 10 }
                {
                    if let Some(ch) = character(sym).filter(|ch| field == 0 || ch.is_ascii_digit())
                    {
                        text.push(ch);
                    }
                }
            }
        }
    }
}

pub(crate) struct Ribbon {
    pub id: u32,
    pub branches: Vec<(P, P)>,
    pub start: P,
    pub end: P,
}

#[test]
fn direct_conversion_and_dissociation_keep_connections_and_stock() {
    use crate::{
        commands::Command,
        document::{Definition, Document, End, Role},
    };
    let mut doc = Document::empty();
    let a = doc.install_patchbay(4).unwrap();
    let b = doc.install_patchbay(4).unwrap();
    let mut device = Definition::new("Effet XLR");
    device.add_series("IN", 1, Role::Input, "XLRF").unwrap();
    let c = doc.install("fx", "Effet XLR".into(), device).unwrap();
    let destination = [End::new(b, "rear-bottom-1"), End::new(c, "user-1")];
    let ids = (1..=2)
        .zip(destination)
        .map(|(n, target)| {
            doc.connect(End::new(a, format!("rear-top-{n}")), target)
                .unwrap()
        })
        .collect();
    let mut app = App::with_document(1024, 600, doc);
    let links = app.doc.cables.clone();
    app.set_cables(ids, false);
    app.execute(Command::AssembleMultipair);
    assert_eq!(app.doc.multipairs().len(), 1);
    assert!(matches!(
        app.doc.multipairs().values().next().unwrap().spec().ends,
        wirebay::document::inventory::CableEnds::MixedMultipair(_)
    ));
    assert_eq!(app.ribbon().unwrap().branches.len(), 2);
    assert!(app.multipair_panel.is_none());
    assert_eq!(
        app.doc
            .inventory()
            .rows
            .values()
            .map(|q| q.rear)
            .sum::<u32>(),
        1
    );
    app.execute(Command::DissolveMultipair);
    assert_eq!(
        app.doc
            .inventory()
            .rows
            .values()
            .map(|q| q.rear)
            .sum::<u32>(),
        2
    );
    assert_eq!(app.doc.cables, links);
    app.undo(false);
    assert_eq!(app.doc.multipairs().len(), 1);
    app.undo(false);
    assert!(app.doc.multipairs().is_empty());
}
