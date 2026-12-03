use super::{App, Selection, View};
use crate::{
    commands::{character, Chord, ENTER, ESC, SHIFT},
    document::{Document, End, Role},
    instance::UnitId,
    layout::{Viewport, FOOT, HEADER, P, SIDEBAR},
};

#[derive(Default)]
pub struct Matrix {
    pub bay: Option<UnitId>,
    pub bottom: bool,
    pub row: usize,
    pub column: usize,
    pub row_offset: usize,
    pub column_offset: usize,
    pub filter: String,
    pub filtering: bool,
    first_row: Option<usize>,
    hover: Option<(usize, usize)>,
}

pub struct Grid {
    pub area: Viewport,
    pub rows: usize,
    pub columns: usize,
}

impl Grid {
    pub const LABEL: i32 = 178;
    pub const CELL_W: i32 = 46;
    pub const CELL_H: i32 = 19;
    pub const TOP: i32 = 56;

    pub fn new(w: i32, h: i32) -> Self {
        let area = Viewport {
            x: SIDEBAR + 8,
            y: HEADER + 8,
            width: (w - SIDEBAR - 16).max(0),
            height: (h - HEADER - FOOT - 16).max(0),
        };
        Self {
            area,
            rows: ((area.height - Self::TOP) / Self::CELL_H).max(1) as usize,
            columns: ((area.width - Self::LABEL) / Self::CELL_W).max(1) as usize,
        }
    }
}

impl Matrix {
    pub fn bay(&self, doc: &Document) -> Option<UnitId> {
        self.bay
            .filter(|&unit| doc.is_bay(unit))
            .or_else(|| doc.units().find(|&unit| doc.is_bay(unit)))
    }

    pub fn ports(&self, doc: &Document) -> Vec<End> {
        let filter = self.filter.to_lowercase();
        let role = if self.bottom {
            Role::Input
        } else {
            Role::Output
        };
        doc.units()
            .filter(|&id| !doc.is_bay(id) && !doc.front_source(id))
            .flat_map(|id| {
                let name = doc.name(id).to_lowercase();
                let filter = &filter;
                doc.device(id).unwrap().sockets.iter().filter_map(move |s| {
                    (matches!(s.role, Role::Insert | Role::Passive) || s.role == role)
                        .then_some(s)
                        .filter(|s| {
                            name.contains(filter) || s.label.to_lowercase().contains(filter)
                        })
                        .map(|s| End::new(id, &s.id))
                })
            })
            .collect()
    }

    pub fn end(&self, doc: &Document, row: usize) -> Option<End> {
        let unit = self.bay(doc)?;
        (row < doc.patch_pairs(unit)).then(|| {
            let side = if self.bottom { "bottom" } else { "top" };
            End::new(unit, format!("rear-{side}-{}", row + 1))
        })
    }

    pub fn selected_rows(&self) -> std::ops::RangeInclusive<usize> {
        let start = self.first_row.unwrap_or(self.row);
        start.min(self.row)..=start.max(self.row)
    }

    fn highlight(&mut self, row: usize, column: usize, extend: bool, grid: &Grid, doc: &Document) {
        self.first_row = extend.then_some(self.first_row.unwrap_or(self.row));
        let pair_count = self.bay(doc).map_or(0, |id| doc.patch_pairs(id));
        self.row = row.min(self.ports(doc).len().saturating_sub(1));
        self.column = column.min(pair_count.saturating_sub(1));
        self.row_offset = self
            .row_offset
            .clamp(self.row.saturating_sub(grid.rows - 1), self.row);
        self.column_offset = self
            .column_offset
            .clamp(self.column.saturating_sub(grid.columns - 1), self.column);
    }

    fn switch_bay(&mut self, doc: &Document) {
        let next = self
            .bay(doc)
            .and_then(|current| doc.units().find(|&id| id > current && doc.is_bay(id)));
        self.bay = next.or_else(|| doc.units().find(|&id| doc.is_bay(id)));
        self.column = 0;
        self.column_offset = 0;
        self.first_row = None;
    }
}

impl App {
    pub(super) fn toggle_matrix(&mut self) {
        if self.matrix.take().is_none() {
            self.activate(View::Rear);
            self.reset_edit();
            self.matrix = Some(Matrix::default());
        }
    }

    pub(super) fn matrix_hover(&mut self, at: P) -> bool {
        let grid = Grid::new(self.width, self.height);
        let state = self.matrix.as_mut().unwrap();
        let x = at.x as i32 - grid.area.x - Grid::LABEL;
        let y = at.y as i32 - grid.area.y - Grid::TOP;
        let current = if grid.area.contains(at) && x >= 0 && y >= 0 {
            Some((
                state.row_offset + (y / Grid::CELL_H) as usize,
                state.column_offset + (x / Grid::CELL_W) as usize,
            ))
        } else {
            None
        };
        if state.hover == current {
            return false;
        }
        state.hover = current;
        let Some((row, col)) = current else {
            return false;
        };
        let Some(bay) = state.end(&self.doc, col) else {
            return false;
        };
        let ports = state.ports(&self.doc);
        let Some(port) = ports.get(row) else {
            return false;
        };
        let address = self.doc.patch_address(&bay).unwrap();
        let dest = |end: &End| {
            let id = self.doc.attached(end)?;
            let cable = &self.doc.cables[&id];
            let peer = cable.ends().find(|peer| *peer != end)?;
            Some(
                self.doc
                    .patch_address(peer)
                    .unwrap_or_else(|| self.doc.cable_address(peer)),
            )
        };
        let at_bay = dest(&bay);
        let at_port = dest(port);
        self.status = format!(
            "{address} / {} / {}",
            self.doc.cable_address(port),
            match (at_bay, at_port) {
                (Some(a), Some(b)) => format!("Baie → {a}   Prise → {b}"),
                (Some(a), None) => format!("Baie → {a}"),
                (None, Some(b)) => format!("Prise → {b}"),
                _ => "Clic : connecter".into(),
            }
        );
        true
    }

    fn matrix_apply(&mut self, remove: bool) {
        let state = self.matrix.as_ref().unwrap();
        let ports = state.ports(&self.doc);
        let selected = state.selected_rows();
        let Some(source) = ports.get(selected.clone()) else {
            return;
        };
        let dest: Vec<_> = (state.column..state.column + source.len())
            .filter_map(|col| state.end(&self.doc, col))
            .collect();
        if source.len() != dest.len() {
            self.status = "Plage de prises insuffisante".into();
            return;
        }
        if remove {
            let ids: Option<std::collections::BTreeSet<_>> = source
                .iter()
                .zip(&dest)
                .map(|(a, b)| {
                    let id = self.doc.attached(a)?;
                    let cable = &self.doc.cables[&id];
                    (self.doc.attached(b) == Some(id)
                        && cable.insert_y.is_none()
                        && self.doc.multipair_for(id).is_none())
                    .then_some(id)
                })
                .collect();
            if let Some(ids) = ids.filter(|ids| !ids.is_empty()) {
                self.sel = Selection::Group(ids);
                self.delete();
            } else {
                self.status = "Sélectionner des câbles simples présents dans les cellules".into();
            }
        } else {
            if let ([a], [b]) = (source, dest.as_slice()) {
                if let Some(id) = self
                    .doc
                    .attached(a)
                    .filter(|id| self.doc.attached(b) == Some(*id))
                {
                    self.select_cable(id);
                    return;
                }
            }
            match self.doc.connect_ordered(source, &dest) {
                Ok(ids) => self.connected_batch(ids),
                Err(message) => self.status = message.into(),
            }
        }
    }

    pub(super) fn matrix_press(&mut self, button: u8, at: P, extend: bool) {
        let grid = Grid::new(self.width, self.height);
        let state = self.matrix.as_mut().unwrap();
        let x = at.x as i32 - grid.area.x;
        let y = at.y as i32 - grid.area.y;
        if button == 1 && (0..24).contains(&y) {
            match x {
                0..96 => state.switch_bay(&self.doc),
                100..176 => {
                    state.bottom = !state.bottom;
                    state.row = 0;
                    state.row_offset = 0;
                    state.first_row = None;
                }
                180.. => state.filtering = true,
                _ => (),
            }
        } else if matches!(button, 4 | 5) {
            let delta = if button == 4 { -3 } else { 3 };
            let row = state
                .row
                .saturating_add_signed(if extend { 0 } else { delta });
            let column = state
                .column
                .saturating_add_signed(if extend { delta } else { 0 });
            state.highlight(row, column, false, &grid, &self.doc);
        } else if grid.area.contains(at)
            && y >= Grid::TOP
            && x >= Grid::LABEL
            && matches!(button, 1 | 3)
        {
            let row = state.row_offset + ((y - Grid::TOP) / Grid::CELL_H) as usize;
            let col = state.column_offset + ((x - Grid::LABEL) / Grid::CELL_W) as usize;
            if state.end(&self.doc, col).is_some() && row < state.ports(&self.doc).len() {
                state.filtering = false;
                state.highlight(row, col, extend, &grid, &self.doc);
                if button == 3 {
                    self.matrix_address();
                } else if !extend {
                    self.matrix_apply(false);
                }
            }
        }
    }

    pub(super) fn matrix_address(&mut self) {
        let state = self.matrix.as_ref().unwrap();
        let ports = state.ports(&self.doc);
        let Some(slice) = ports.get(state.selected_rows()) else {
            return;
        };
        let mut ports = slice.to_vec();
        if let Some((id, cable)) = ports
            .first()
            .and_then(|end| self.doc.attached(end))
            .and_then(|id| self.doc.cables.get(&id).map(|cable| (id, cable)))
        {
            if self.doc.multipair_for(id).is_some() || cable.insert_y.is_some() {
                self.sel = Selection::Cable(id);
                self.open_cable_props();
                return;
            }
        }
        if ports.len() == 1 {
            self.sel = Selection::None;
            self.port_context = ports.pop();
        } else {
            self.sel = Selection::Ports(ports);
        }
        self.open_connect_to();
    }

    pub(super) fn matrix_key(&mut self, chord: Chord, sym: u32) -> bool {
        let grid = Grid::new(self.width, self.height);
        let state = self.matrix.as_mut().unwrap();
        let key = chord.key();
        let modifiers = chord.modifiers();
        if modifiers & !SHIFT != 0 {
            return false;
        }
        if state.filtering {
            match key {
                ENTER | ESC => state.filtering = false,
                0xff08 => {
                    state.filter.pop();
                }
                _ => {
                    if let Some(ch) = character(sym).filter(|_| state.filter.len() < 96) {
                        state.filter.push(ch);
                    } else {
                        return false;
                    }
                }
            }
            state.row = 0;
            state.row_offset = 0;
            state.first_row = None;
            return true;
        }
        let (row, col) = (state.row, state.column);
        match key {
            0xff51..=0xff54 => {
                let row = row.saturating_add_signed(match key {
                    0xff52 => -1,
                    0xff54 => 1,
                    _ => 0,
                });
                let col = col.saturating_add_signed(match key {
                    0xff51 => -1,
                    0xff53 => 1,
                    _ => 0,
                });
                state.highlight(row, col, modifiers & SHIFT != 0, &grid, &self.doc);
            }
            0xff09 => state.switch_bay(&self.doc),
            47 => state.filtering = true,
            ENTER => self.matrix_apply(false),
            0xffff => self.matrix_apply(true),
            ESC => self.matrix = None,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Definition;

    #[test]
    fn cell_and_ordered_batch_use_the_same_document_and_undo() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(8).unwrap();
        let mut def = Definition::new("Synth");
        def.add_series("OUT", 3, Role::Output, "TRS").unwrap();
        let device = doc.install("synth", "Synth".into(), def).unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.toggle_matrix();
        let g = Grid::new(1024, 600);
        app.matrix_press(
            1,
            crate::layout::p(
                f64::from(g.area.x + Grid::LABEL + 4),
                f64::from(g.area.y + Grid::TOP + 4),
            ),
            false,
        );
        assert!(app.doc.attached(&End::new(bay, "rear-top-1")).is_some());
        assert!(app.doc.attached(&End::new(device, "user-1")).is_some());
        app.matrix_key(Chord::new(0xff54, 0), 0);
        app.matrix_key(Chord::new(0xff54, SHIFT), 0);
        app.matrix_key(Chord::new(ENTER, 0), 0);
        assert_eq!(app.doc.cables.len(), 1);
        app.matrix_key(Chord::new(0xff53, SHIFT), 0);
        app.matrix_key(Chord::new(ENTER, 0), 0);
        assert_eq!(app.doc.cables.len(), 3);
        app.undo(false);
        assert_eq!(app.doc.cables.len(), 1);
        app.undo(false);
        assert!(app.doc.cables.is_empty());
    }
}
