use super::{App, Drag, Selection, View};
use crate::{
    commands::{Chord, CTRL, ENTER, ESC, SHIFT},
    document::{Document, End},
    instance::UnitId,
    layout::{Viewport, P},
    text_input::{TextField, TextInput},
};
use std::collections::BTreeSet;

pub enum MatrixRow {
    Device(UnitId, usize),
    Port(End),
}

impl MatrixRow {
    pub(crate) fn port(&self) -> Option<&End> {
        match self {
            Self::Device(..) => None,
            Self::Port(end) => Some(end),
        }
    }
}

#[derive(Default)]
pub struct Matrix {
    pub bay: Option<UnitId>,
    pub bottom: bool,
    pub row: usize,
    pub column: usize,
    pub row_offset: usize,
    pub column_offset: usize,
    pub(crate) filter: TextInput,
    pub filtering: bool,
    first_row: Option<usize>,
    pub(crate) hover: Option<(usize, usize)>,
    pub bay_offset: usize,
    pub folded: BTreeSet<UnitId>,
    pub picking_cables: bool,
    pub picked_ports: Option<BTreeSet<End>>,
    pub conflict: Option<End>,
    last_click: Option<(usize, usize, std::time::Instant)>,
}

pub struct Grid {
    pub area: Viewport,
    pub rows: usize,
    pub columns: usize,
    pub label: i32,
    pub cell_w: i32,
    pub cell_h: i32,
}

impl Grid {
    pub const TOP: i32 = 56;
    pub const BAY_TAB: i32 = 64;

    pub fn sides_at(bays: usize) -> i32 {
        Self::BAY_TAB * bays as i32 + 4
    }

    pub fn search_at(bays: usize) -> i32 {
        Self::sides_at(bays) + 136
    }

    fn new(canvas: Viewport, density: u8, preferred_label: i32, pair_count: usize) -> Self {
        let area = Viewport {
            x: canvas.x + 8,
            y: canvas.y + 8,
            width: (canvas.width - 16).max(0),
            height: (canvas.height - 16).max(0),
        };
        let label = preferred_label.clamp(78, 260).min((area.width - 22).max(0));
        let (label, cell_w, cell_h) = match density {
            0 => (label, 22, 16),
            1 => (label, 26, 19),
            2 => (label, 32, 23),
            _ => {
                let pairs = pair_count.clamp(1, 24) as i32;
                let label = label.min((area.width - pairs * 22).max(78));
                (label, ((area.width - label) / pairs).clamp(22, 32), 17)
            }
        };
        Self {
            area,
            rows: ((area.height - Self::TOP) / cell_h).max(1) as usize,
            columns: ((area.width - label) / cell_w).max(1) as usize,
            label,
            cell_w,
            cell_h,
        }
    }
}

impl Matrix {
    pub(crate) fn search_area(&self, grid: &Grid, doc: &Document) -> Viewport {
        let start = Grid::search_at(self.bay_tabs(doc).count());
        Viewport {
            x: grid.area.x + start,
            y: grid.area.y,
            width: (grid.area.width - start - 102).clamp(0, 320),
            height: 22,
        }
    }

    pub fn bay(&self, doc: &Document) -> Option<UnitId> {
        self.bay
            .filter(|&unit| doc.is_bay(unit))
            .or_else(|| doc.units().find(|&unit| doc.is_bay(unit)))
    }

    pub fn rows(&self, doc: &Document) -> Vec<MatrixRow> {
        let filter = self.filter.value.to_lowercase();
        let mut rows = Vec::new();
        for id in doc
            .units()
            .filter(|&id| !doc.is_bay(id) && !doc.front_source(id))
        {
            let all = doc.name(id).to_lowercase().contains(&filter);
            let ports: Vec<_> = doc
                .device(id)
                .unwrap()
                .sockets
                .iter()
                .filter(|s| all || s.label.to_lowercase().contains(&filter))
                .collect();
            if !ports.is_empty() {
                rows.push(MatrixRow::Device(id, ports.len()));
                if !self.folded.contains(&id) || !filter.is_empty() {
                    rows.extend(
                        ports
                            .into_iter()
                            .map(|s| MatrixRow::Port(End::new(id, &s.id))),
                    );
                }
            }
        }
        rows
    }

    pub(crate) fn reset_rows(&mut self, doc: &Document) {
        self.row = self
            .rows(doc)
            .iter()
            .position(|row| row.port().is_some())
            .unwrap_or(0);
        self.row_offset = 0;
        self.first_row = None;
        self.last_click = None;
        self.picked_ports = None;
    }

    fn toggle_device(&mut self, id: UnitId, doc: &Document) {
        if !self.folded.insert(id) {
            self.folded.remove(&id);
        }
        let rows = self.rows(doc);
        let header = rows
            .iter()
            .position(|row| matches!(row, MatrixRow::Device(unit, _) if *unit == id))
            .unwrap_or(0);
        self.row = (header..rows.len())
            .find(|&at| rows[at].port().is_some())
            .unwrap_or(header);
        self.row_offset = self.row_offset.min(header);
        self.first_row = None;
        self.last_click = None;
        self.picked_ports = None;
    }

    fn toggle_devices(&mut self, doc: &Document) {
        if self.folded.is_empty() {
            self.folded.extend(
                doc.units()
                    .filter(|&id| !doc.is_bay(id) && !doc.front_source(id)),
            );
        } else {
            self.folded.clear();
        }
        self.reset_rows(doc);
    }

    pub fn end(&self, doc: &Document, row: usize) -> Option<End> {
        let unit = self.bay(doc)?;
        (row < doc.patch_pairs(unit))
            .then(|| {
                let side = if self.bottom { "bottom" } else { "top" };
                End::new(unit, format!("rear-{side}-{}", row + 1))
            })
            .filter(|end| doc.socket(end).is_some())
    }

    pub fn selected_rows(&self) -> std::ops::RangeInclusive<usize> {
        let start = self.first_row.unwrap_or(self.row);
        start.min(self.row)..=start.max(self.row)
    }

    fn selected_ports(&self, doc: &Document) -> Vec<End> {
        let rows = self.rows(doc);
        let focus = self.selected_rows();
        rows.iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let port = row.port()?;
                let member = self
                    .picked_ports
                    .as_ref()
                    .map_or_else(|| focus.contains(&index), |ports| ports.contains(port));
                member.then(|| port.clone())
            })
            .collect()
    }

    fn destinations(&self, doc: &Document, column: usize, count: usize) -> Vec<End> {
        (column..column + count)
            .map_while(|col| self.end(doc, col))
            .collect()
    }

    pub(crate) fn patch_targets(
        &self,
        doc: &Document,
        column: usize,
        count: usize,
        skip: bool,
    ) -> Vec<End> {
        if !skip {
            return self.destinations(doc, column, count);
        }
        let cabled = doc.cabled_ports();
        (column..)
            .map_while(|col| self.end(doc, col))
            .filter(|end| !cabled.occupied(end))
            .take(count)
            .collect()
    }

    fn highlight(&mut self, row: usize, column: usize, extend: bool, grid: &Grid, doc: &Document) {
        self.first_row = extend.then_some(self.first_row.unwrap_or(self.row));
        let pair_count = self.bay(doc).map_or(0, |id| doc.patch_pairs(id));
        let rows = self.rows(doc);
        let wanted = row.min(rows.len().saturating_sub(1));
        let seek = |first: usize, last: usize| {
            (first..=last).find(|&at| rows.get(at).is_some_and(|r| r.port().is_some()))
        };
        self.row = if row >= self.row {
            seek(wanted, rows.len().saturating_sub(1))
                .or_else(|| (0..wanted).rev().find(|&at| rows[at].port().is_some()))
        } else {
            (0..=wanted)
                .rev()
                .find(|&at| rows.get(at).is_some_and(|r| r.port().is_some()))
                .or_else(|| seek(wanted, rows.len().saturating_sub(1)))
        }
        .unwrap_or(wanted);
        self.column = column.min(pair_count.saturating_sub(1));
        self.row_offset = self
            .row_offset
            .clamp(self.row.saturating_sub(grid.rows - 1), self.row);
        self.column_offset = self
            .column_offset
            .clamp(self.column.saturating_sub(grid.columns - 1), self.column);
    }

    pub fn bay_tabs<'a>(&self, doc: &'a Document) -> impl Iterator<Item = UnitId> + 'a {
        doc.units()
            .filter(|&id| doc.is_bay(id))
            .skip(self.bay_offset)
            .take(4)
    }

    fn set_bay(&mut self, doc: &Document, bay: UnitId) {
        if !doc.has_normalisation(bay) {
            self.bottom = false;
        }
        self.bay = Some(bay);
        self.column = 0;
        self.column_offset = 0;
        self.first_row = None;
        self.last_click = None;
        self.picking_cables = false;
        let index = doc
            .units()
            .filter(|&id| doc.is_bay(id))
            .position(|id| id == bay)
            .unwrap_or(0);
        self.bay_offset = self.bay_offset.clamp(index.saturating_sub(3), index);
    }

    fn switch_bay(&mut self, doc: &Document) {
        let next = self
            .bay(doc)
            .and_then(|current| doc.units().find(|&id| id > current && doc.is_bay(id)));
        if let Some(bay) = next.or_else(|| doc.units().find(|&id| doc.is_bay(id))) {
            self.set_bay(doc, bay);
        }
    }
}

impl App {
    pub(crate) fn matrix_grid(&self) -> Grid {
        let pairs = self
            .matrix
            .as_ref()
            .and_then(|state| state.bay(&self.doc))
            .map_or(24, |bay| self.doc.patch_pairs(bay));
        Grid::new(
            self.canvas_area(),
            self.preferences.matrix_density,
            self.preferences.matrix_label_width,
            pairs,
        )
    }

    pub(super) fn change_matrix_density(&mut self, step: i32, fit: bool, label: bool) {
        if label {
            self.preferences.matrix_label_width =
                (self.preferences.matrix_label_width.clamp(78, 260) + step * 12).clamp(78, 260);
        } else {
            self.preferences.matrix_density = if fit {
                3
            } else {
                (i32::from(self.preferences.matrix_density.min(2)) + step).clamp(0, 2) as u8
            };
        }
        let grid = self.matrix_grid();
        if let Some(state) = &mut self.matrix {
            state.highlight(state.row, state.column, false, &grid, &self.doc);
        }
        self.status = format!(
            "Matrice / {} colonnes visibles / Noms {} px",
            grid.columns, grid.label
        );
        #[cfg(not(test))]
        if let Err(error) = self.preferences.save() {
            self.status = format!("Matrice / {error}");
        }
    }

    pub(super) fn toggle_matrix(&mut self) {
        if self.matrix.take().is_none() {
            self.activate(View::Rear);
            self.reset_edit();
            let mut matrix = Matrix::default();
            matrix.reset_rows(&self.doc);
            self.matrix = Some(matrix);
        }
    }

    pub(super) fn matrix_hover(&mut self, at: P) -> bool {
        let grid = self.matrix_grid();
        let state = self.matrix.as_mut().unwrap();
        let x = at.x as i32 - grid.area.x - grid.label;
        let y = at.y as i32 - grid.area.y - Grid::TOP;
        if let Some(Drag::MatrixPatch { target, sources }) = &mut self.drag {
            let next = (grid.area.contains(at) && x >= 0)
                .then_some((x / grid.cell_w) as usize)
                .filter(|&col| col < grid.columns)
                .map(|col| state.column_offset + col);
            if target.map(|(column, _)| column) == next {
                return false;
            }
            *target = next.map(|column| {
                let destinations =
                    state.patch_targets(&self.doc, column, sources.len(), self.skip_busy);
                let result = if destinations.len() == sources.len() {
                    self.doc
                        .validate_ordered_connections(sources, &destinations)
                } else {
                    Err("Plage de prises insuffisante")
                };
                self.status = match result {
                    Ok(()) => format!(
                        "{} → {}  /  {} → {}",
                        self.doc.cable_address(&sources[0]),
                        self.doc.patch_address(&destinations[0]).unwrap(),
                        self.doc.cable_address(sources.last().unwrap()),
                        self.doc
                            .patch_address(destinations.last().unwrap())
                            .unwrap(),
                    ),
                    Err(error) => sources
                        .iter()
                        .chain(&destinations)
                        .find_map(|end| {
                            self.doc.attached(end).map(|id| {
                                format!("{error} / {} / C{id:03}", self.doc.cable_address(end))
                            })
                        })
                        .unwrap_or_else(|| error.into()),
                };
                (column, result.is_ok())
            });
            if target.is_none() {
                self.status = "Glisser les prises sélectionnées vers une colonne de la baie".into();
            }
            return true;
        }
        if let Some(Drag::MatrixBox { end, .. }) = &mut self.drag {
            let rows = state.rows(&self.doc).len();
            let columns = state
                .bay(&self.doc)
                .map_or(0, |id| self.doc.patch_pairs(id));
            let scroll = |offset: usize, total: usize, count: usize, local: i32, pitch: i32| {
                let delta = if local < 0 {
                    -1
                } else if local >= count as i32 * pitch {
                    1
                } else {
                    0
                };
                offset
                    .saturating_add_signed(delta)
                    .min(total.saturating_sub(count))
            };
            state.row_offset = scroll(state.row_offset, rows, grid.rows, y, grid.cell_h);
            state.column_offset =
                scroll(state.column_offset, columns, grid.columns, x, grid.cell_w);
            let last_row = grid
                .rows
                .min(rows.saturating_sub(state.row_offset))
                .saturating_sub(1);
            let last_col = grid
                .columns
                .min(columns.saturating_sub(state.column_offset))
                .saturating_sub(1);
            let next = (
                state.row_offset + ((y.max(0) / grid.cell_h) as usize).min(last_row),
                state.column_offset + ((x.max(0) / grid.cell_w) as usize).min(last_col),
            );
            if next != *end {
                state.last_click = None;
                *end = next;
                return true;
            }
            return false;
        }
        let current = if grid.area.contains(at)
            && x >= 0
            && y >= 0
            && (x / grid.cell_w) < grid.columns as i32
            && (y / grid.cell_h) < grid.rows as i32
        {
            Some((
                state.row_offset + (y / grid.cell_h) as usize,
                state.column_offset + (x / grid.cell_w) as usize,
            ))
        } else {
            None
        };
        if state.hover == current {
            return false;
        }
        state.hover = current;
        let Some((row, col)) = current else {
            return true;
        };
        let Some(bay) = state.end(&self.doc, col) else {
            return false;
        };
        let rows = state.rows(&self.doc);
        let Some(port) = rows.get(row).and_then(MatrixRow::port) else {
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
                _ => "Entrée ou double clic : connecter".into(),
            }
        );
        true
    }

    fn matrix_apply(&mut self, remove: bool) {
        let state = self.matrix.as_ref().unwrap();
        if state.picking_cables {
            if remove {
                self.delete();
                self.matrix.as_mut().unwrap().picking_cables = false;
            }
            return;
        }
        let source = state.selected_ports(&self.doc);
        if source.is_empty() {
            return;
        }
        let dest = state.destinations(&self.doc, state.column, source.len());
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
                        && cable.third_end().is_none()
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
            if let ([a], [b]) = (source.as_slice(), dest.as_slice()) {
                if let Some(id) = self
                    .doc
                    .attached(a)
                    .filter(|id| self.doc.attached(b) == Some(*id))
                {
                    self.select_cable(id);
                    return;
                }
            }
            match self.doc.connect_ordered(&source, &dest) {
                Ok(ids) => self.connected_batch(ids),
                Err(message) => self.status = message.into(),
            }
        }
    }

    pub(super) fn connect_matrix_ports(&mut self, sources: Vec<End>, column: usize) {
        let Some(state) = &mut self.matrix else {
            return;
        };
        let targets = state.patch_targets(&self.doc, column, sources.len(), self.skip_busy);
        match self.doc.connect_ordered(&sources, &targets) {
            Ok(ids) => {
                state.column = column;
                state.picked_ports = None;
                self.connected_batch(ids);
            }
            Err(error) => self.status = error.into(),
        }
    }

    pub(super) fn matrix_press(&mut self, button: u8, at: P, extend: bool, toggle: bool) {
        let grid = self.matrix_grid();
        let state = self.matrix.as_mut().unwrap();
        if matches!(button, 4 | 5) {
            state.hover = None;
        }
        if matches!(button, 1 | 3) {
            state.conflict = None;
        }
        let x = at.x as i32 - grid.area.x;
        let y = at.y as i32 - grid.area.y;
        let bays = state.bay_tabs(&self.doc).count();
        let tab_width = Grid::BAY_TAB * bays as i32;
        let sides = Grid::sides_at(bays);
        let search = Grid::search_at(bays);
        if button == 1 && (0..24).contains(&y) {
            if (0..tab_width).contains(&x) {
                let bay = state.bay_tabs(&self.doc).nth((x / Grid::BAY_TAB) as usize);
                if let Some(bay) = bay {
                    state.set_bay(&self.doc, bay);
                    self.sel = Selection::None;
                }
            } else if (sides..sides + 132).contains(&x) {
                state.bottom = x >= sides + 66
                    && state
                        .bay(&self.doc)
                        .is_some_and(|id| self.doc.has_normalisation(id));
                state.first_row = None;
                state.last_click = None;
                state.picking_cables = false;
                self.sel = Selection::None;
            } else if grid.area.width > search + 102 && x >= grid.area.width - 96 {
                state.toggle_devices(&self.doc);
            } else if state.search_area(&grid, &self.doc).contains(at) {
                state.filtering = true;
                let area = state.search_area(&grid, &self.doc);
                self.begin_text_selection(
                    TextField::Matrix,
                    Viewport {
                        x: area.x + 6,
                        y: area.y + 7,
                        width: area.width - 12,
                        height: 14,
                    },
                    at,
                    extend,
                );
            }
        } else if matches!(button, 4 | 5) && (0..24).contains(&y) && (0..tab_width).contains(&x) {
            let n = self.doc.units().filter(|&id| self.doc.is_bay(id)).count();
            state.bay_offset = state
                .bay_offset
                .saturating_add_signed(if button == 4 { -1 } else { 1 })
                .min(n.saturating_sub(4));
        } else if matches!(button, 4 | 5) {
            let delta = if button == 4 { -3 } else { 3 };
            let row = state
                .row
                .saturating_add_signed(if extend { 0 } else { delta });
            let column = state
                .column
                .saturating_add_signed(if extend { delta } else { 0 });
            state.highlight(row, column, false, &grid, &self.doc);
        } else if grid.area.contains(at) && y >= Grid::TOP && matches!(button, 1 | 3) {
            let row = state.row_offset + ((y - Grid::TOP) / grid.cell_h) as usize;
            let rows = state.rows(&self.doc);
            if let Some(MatrixRow::Device(id, _)) = rows.get(row) {
                if button == 1 && x < grid.label && state.filter.value.is_empty() {
                    state.toggle_device(*id, &self.doc);
                }
                return;
            }
            if x < grid.label {
                if button == 1 {
                    if let Some(port) = rows.get(row).and_then(MatrixRow::port) {
                        let keep = !extend
                            && !toggle
                            && state.picked_ports.as_ref().map_or_else(
                                || {
                                    state.first_row.is_some()
                                        && state.selected_rows().contains(&row)
                                },
                                |ports| ports.contains(port),
                            );
                        if keep && state.picked_ports.is_none() {
                            state.picked_ports =
                                Some(state.selected_ports(&self.doc).into_iter().collect());
                        }
                        state.highlight(row, state.column, extend, &grid, &self.doc);
                        if toggle {
                            let selected = state.picked_ports.get_or_insert_with(BTreeSet::new);
                            if !selected.insert(port.clone()) {
                                selected.remove(port);
                            }
                        } else if !keep {
                            state.picked_ports = (!extend).then(|| BTreeSet::from([port.clone()]));
                        }
                        let ports = state.selected_ports(&self.doc);
                        state.picking_cables = false;
                        self.sel = Selection::Ports(ports.clone());
                        self.status =
                            format!("{} prise(s) / Glisser vers la baie ou J", ports.len());
                        if !extend && !toggle {
                            self.drag = Some(Drag::MatrixPatch {
                                sources: ports,
                                target: None,
                            });
                        }
                    }
                }
                return;
            }
            let col = state.column_offset + ((x - grid.label) / grid.cell_w) as usize;
            if let Some(port) = rows
                .get(row)
                .and_then(MatrixRow::port)
                .filter(|_| state.end(&self.doc, col).is_some())
            {
                state.filtering = false;
                state.picked_ports = None;
                state.highlight(row, col, extend, &grid, &self.doc);
                let occupied = self.doc.attached(port).filter(|&id| {
                    state
                        .end(&self.doc, col)
                        .and_then(|e| self.doc.attached(&e))
                        == Some(id)
                });
                if button == 1 && toggle {
                    state.last_click = None;
                    if let Some(id) = occupied {
                        state.picking_cables = true;
                        self.set_cables(BTreeSet::from([id]), true);
                    }
                    return;
                }
                let was_picking = std::mem::take(&mut state.picking_cables);
                if button == 3 {
                    self.matrix_address();
                } else if !extend {
                    let now = std::time::Instant::now();
                    let double = state.last_click.take().is_some_and(|(r, c, t)| {
                        r == row && c == col && now.duration_since(t).as_millis() < 350
                    });
                    if double {
                        self.matrix_apply(occupied.is_some());
                    } else {
                        state.last_click = Some((row, col, now));
                        let previous = self.sel.clone();
                        if let Some(id) = occupied {
                            self.select_cable(id);
                        } else {
                            self.sel = Selection::None;
                        }
                        self.drag = Some(Drag::MatrixBox {
                            start: (row, col),
                            end: (row, col),
                            previous,
                            was_picking,
                        });
                    }
                }
            }
        }
    }

    pub(super) fn finish_matrix_box(&mut self, start: (usize, usize), end: (usize, usize)) {
        let Some(state) = &mut self.matrix else {
            return;
        };
        let rows = start.0.min(end.0)..=start.0.max(end.0);
        let columns = start.1.min(end.1)..=start.1.max(end.1);
        let cabled = self.doc.cabled_ports();
        let columns: BTreeSet<_> = columns
            .filter_map(|column| state.end(&self.doc, column))
            .filter_map(|pin| cabled.attached(&pin))
            .collect();
        let ids = state
            .rows(&self.doc)
            .iter()
            .skip(*rows.start())
            .take(rows.count())
            .filter_map(MatrixRow::port)
            .filter_map(|port| cabled.attached(port))
            .filter(|id| columns.contains(id))
            .collect();
        state.picking_cables = true;
        self.set_cables(ids, false);
    }

    pub(super) fn matrix_address(&mut self) {
        let state = self.matrix.as_ref().unwrap();
        let mut ports = state.selected_ports(&self.doc);
        if ports.is_empty() {
            return;
        }
        if let Some((id, cable)) = ports
            .first()
            .and_then(|end| self.doc.attached(end))
            .and_then(|id| self.doc.cables.get(&id).map(|cable| (id, cable)))
        {
            if self.doc.multipair_for(id).is_some() || cable.third_end().is_some() {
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

    fn shift_matrix_cables(&mut self, key: u32) -> Result<(), String> {
        let state = self.matrix.as_ref().unwrap();
        let bay = state.bay(&self.doc).ok_or("Choisir une patchbay")?;
        let side = if state.bottom {
            "rear-bottom-"
        } else {
            "rear-top-"
        };
        let rows = state.rows(&self.doc);
        let ports: Vec<_> = rows.iter().filter_map(MatrixRow::port).collect();
        let ids = if state.picking_cables {
            self.selected_ids()
        } else {
            let port = rows
                .get(state.row)
                .and_then(MatrixRow::port)
                .ok_or("Sélectionner un cordon")?;
            let end = state
                .end(&self.doc, state.column)
                .ok_or("Sélectionner un cordon")?;
            let id = self
                .doc
                .attached(port)
                .filter(|id| self.doc.attached(&end) == Some(*id))
                .ok_or("Sélectionner un cordon")?;
            BTreeSet::from([id])
        };
        if ids.is_empty() {
            return Err("Sélectionner un ou plusieurs cordons".into());
        }
        let step = if matches!(key, 0xff51 | 0xff52) {
            -1
        } else {
            1
        };
        let mut moves = Vec::with_capacity(ids.len());
        for id in &ids {
            let cable = &self.doc.cables[id];
            if cable.third_end().is_some() {
                return Err("Déplacer une fiche de ce Y depuis le canvas".into());
            }
            let (on_bay, device, suffix) = [&cable.a, &cable.b]
                .into_iter()
                .find_map(|end| {
                    let suffix = (end.unit == bay)
                        .then(|| end.socket.strip_prefix(side))
                        .flatten()?;
                    let device = if *end == cable.a { &cable.b } else { &cable.a };
                    Some((end, device, suffix))
                })
                .ok_or("Sélection hors de la baie et de la rangée actives")?;
            let (from, to) = if matches!(key, 0xff51 | 0xff53) {
                let column = suffix
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|n| n.checked_add_signed(step));
                let target = column
                    .and_then(|col| state.end(&self.doc, col))
                    .ok_or("Déplacement au-delà de la rangée de la baie")?;
                (on_bay, target)
            } else {
                let target = ports
                    .iter()
                    .position(|&end| end == device)
                    .and_then(|row| row.checked_add_signed(step))
                    .and_then(|row| ports.get(row))
                    .ok_or("Déplacement au-delà des prises affichées")?;
                (device, (*target).clone())
            };
            moves.push((from.clone(), to));
        }
        let cabled = self.doc.cabled_ports();
        let sources: BTreeSet<_> = moves.iter().map(|(from, _)| from).collect();
        if let Some((end, blocking)) = moves.iter().find_map(|(_, to)| {
            cabled
                .attached(to)
                .filter(|_| !sources.contains(to))
                .map(|id| (to, id))
        }) {
            self.matrix.as_mut().unwrap().conflict = Some(end.clone());
            let name = self
                .doc
                .patch_address(end)
                .unwrap_or_else(|| self.doc.cable_address(end));
            return Err(format!("{name} occupée par C{blocking:03}"));
        }
        let previous = self.snapshot(ids.iter().copied());
        let moved = self.doc.repatch_ordered(&moves)?;
        self.record(previous);
        self.set_cables(ids, false);
        let state = self.matrix.as_mut().unwrap();
        state.picking_cables = true;
        state.conflict = None;
        self.flash_connections(&moved);
        self.status = format!("{} cordon(s) déplacé(s) / Ctrl+Z pour annuler", moved.len());
        Ok(())
    }

    pub(super) fn matrix_key(&mut self, chord: Chord, sym: u32) -> bool {
        let grid = self.matrix_grid();
        let state = self.matrix.as_mut().unwrap();
        let key = chord.key();
        let modifiers = chord.modifiers();
        if key == ESC
            && matches!(
                self.drag,
                Some(Drag::MatrixBox { .. } | Drag::MatrixPatch { .. })
            )
        {
            self.abort_pointer_gesture();
            return true;
        }
        if modifiers == CTRL && matches!(key, 0xff51..=0xff54) && !state.filtering {
            if let Err(message) = self.shift_matrix_cables(key) {
                self.status = message;
            }
            return true;
        }
        if modifiers == CTRL && key == b'a' as u32 && !state.filtering {
            let Some(bay) = state.bay(&self.doc) else {
                return true;
            };
            let side = if state.bottom {
                "rear-bottom-"
            } else {
                "rear-top-"
            };
            let ids = state
                .rows(&self.doc)
                .iter()
                .filter_map(MatrixRow::port)
                .filter_map(|port| self.doc.attached(port))
                .filter(|id| {
                    self.doc.cables[id]
                        .ends()
                        .any(|end| end.unit == bay && end.socket.starts_with(side))
                })
                .collect();
            state.picking_cables = true;
            self.set_cables(ids, false);
            return true;
        }
        if state.filtering {
            match key {
                ENTER | ESC => state.filtering = false,
                _ if state.filter.key(chord, sym) => state.reset_rows(&self.doc),
                _ => {}
            }
            return true;
        }
        if modifiers & !SHIFT != 0 {
            return false;
        }
        let (row, col) = (state.row, state.column);
        match key {
            0xff51..=0xff54 => {
                if modifiers == 0 {
                    state.picked_ports = None;
                }
                if state.picking_cables {
                    self.sel = Selection::None;
                    state.picking_cables = false;
                }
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
            0xff09 => {
                state.switch_bay(&self.doc);
                self.sel = Selection::None;
            }
            47 => state.filtering = true,
            ENTER => self.matrix_apply(false),
            0xffff => self.matrix_apply(true),
            ESC if state.picking_cables => {
                state.picking_cables = false;
                self.sel = Selection::None;
            }
            ESC => self.matrix = None,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Definition, Role};

    #[test]
    fn port_rows_cable_in_physical_order_and_rectangle_selects_the_result() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let mut def = Definition::new("Synth");
        def.add_series("OUT", 3, Role::Output, "TRS").unwrap();
        let synth = doc.install("synth", "Synth".into(), def).unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.toggle_matrix();
        let grid = app.matrix_grid();
        let at = |row: i32, offset: i32| {
            crate::layout::p(
                f64::from(grid.area.x + offset),
                f64::from(grid.area.y + Grid::TOP + row * grid.cell_h + 4),
            )
        };
        for row in [3, 1] {
            app.matrix_press(1, at(row, 10), false, true);
        }
        app.matrix_press(1, at(3, 10), false, false);
        app.motion(at(2, grid.label + grid.cell_w + 4));
        app.release();
        let doc = &app.doc;
        assert_eq!(
            doc.attached(&End::new(synth, "user-1")),
            doc.attached(&End::new(bay, "rear-top-2"))
        );
        assert_eq!(
            doc.attached(&End::new(synth, "user-3")),
            doc.attached(&End::new(bay, "rear-top-3"))
        );
        assert_eq!(doc.cables.len(), 2);

        app.matrix_press(1, at(1, grid.label + grid.cell_w + 4), false, false);
        app.motion(at(3, grid.label + 2 * grid.cell_w + 4));
        app.release();
        assert_eq!(app.selected_ids().len(), 2);
        app.matrix_key(Chord::new(0xffff, 0), 0);
        assert!(app.doc.cables.is_empty());
        app.undo(false);
        assert_eq!(app.doc.cables.len(), 2);
        app.undo(false);
        assert!(app.doc.cables.is_empty());
    }

    #[test]
    fn collective_slide_can_use_the_group_slots_and_refuses_a_blocking_cord() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(4).unwrap();
        let mut def = Definition::new("Synth");
        def.add_series("OUT", 3, Role::Output, "TRS").unwrap();
        let synth = doc.install("synth", "Synth".into(), def).unwrap();
        let mut wires = Vec::new();
        for (port, channel) in (1..=3).zip([1, 2, 4]) {
            wires.push(
                doc.connect(
                    End::new(synth, format!("user-{port}")),
                    End::new(bay, format!("rear-top-{channel}")),
                )
                .unwrap(),
            );
        }
        doc.cables.get_mut(&wires[0]).unwrap().length_mm = Some(2500);
        let original = doc.cables.clone();
        let mut app = App::with_document(1024, 600, doc);
        app.toggle_matrix();
        let grid = app.matrix_grid();
        for index in 0..2 {
            let at = crate::layout::p(
                f64::from(grid.area.x + grid.label + index * grid.cell_w + 4),
                f64::from(grid.area.y + Grid::TOP + (index + 1) * grid.cell_h + 4),
            );
            app.matrix_press(1, at, false, true);
        }
        assert_eq!(app.selected_ids(), BTreeSet::from([wires[0], wires[1]]));
        app.matrix_key(Chord::new(0xff53, CTRL), 0);
        assert_eq!(
            app.doc.attached(&End::new(bay, "rear-top-2")),
            Some(wires[0])
        );
        assert_eq!(
            app.doc.attached(&End::new(bay, "rear-top-3")),
            Some(wires[1])
        );
        assert_eq!(app.doc.cables[&wires[0]].length_mm, Some(2500));
        let moved = app.doc.cables.clone();
        app.matrix_key(Chord::new(0xff53, CTRL), 0);
        assert_eq!(app.doc.cables, moved);
        assert_eq!(app.selected_ids(), BTreeSet::from([wires[0], wires[1]]));
        app.undo(false);
        assert_eq!(app.doc.cables, original);
    }

    #[test]
    fn cell_and_ordered_batch_use_the_same_document_and_undo() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(8).unwrap();
        let mut def = Definition::new("Synth");
        def.add_series("OUT", 3, Role::Output, "TRS").unwrap();
        let device = doc.install("synth", "Synth".into(), def).unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.toggle_matrix();
        let grid = app.matrix_grid();
        app.matrix_press(
            1,
            crate::layout::p(
                f64::from(grid.area.x + grid.label + 4),
                f64::from(grid.area.y + Grid::TOP + grid.cell_h + 4),
            ),
            false,
            false,
        );
        app.release();
        assert!(app.doc.cables.is_empty());
        app.matrix_key(Chord::new(ENTER, 0), 0);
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

#[test]
fn matrix_fit_preserves_ids_and_skip_targets_in_physical_order() {
    use crate::{
        commands::Command,
        document::{Definition, Role},
    };
    let mut doc = Document::empty();
    let b = doc.install_patchbay(24).unwrap();
    let other = doc.install_patchbay(2).unwrap();
    let i = End::new(b, "rear-top-3");
    let blocking = doc
        .connect(i.clone(), End::new(other, "rear-top-1"))
        .unwrap();
    let mut model = Definition::new("Test");
    model.add_series("OUT", 8, Role::Output, "TRS").unwrap();
    let u = doc.install("test", "Source".into(), model).unwrap();
    let ports: Vec<_> = (1..=8)
        .map(|id| End::new(u, format!("user-{id}")))
        .collect();
    let mut app = App::with_document(1024, 600, doc);
    app.dock.open = true;
    app.execute(Command::Matrix);
    app.execute(Command::MatrixFit);
    assert!(app.matrix_grid().columns >= 24);
    app.connect_matrix_ports(ports.clone(), 1);
    assert_eq!(app.doc.cables.len(), 1);
    app.execute(Command::RangePolicy);
    app.connect_matrix_ports(ports, 1);
    assert_eq!(app.doc.cables.len(), 9);
    assert_eq!(app.doc.attached(&i), Some(blocking));
    assert!(app.doc.occupied(&End::new(b, "rear-top-10")));
    app.undo(false);
    assert_eq!(app.doc.cables.len(), 1);
}
