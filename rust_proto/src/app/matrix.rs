use super::*;
use crate::paint::Rect;
use std::collections::BTreeSet;
use wirebay::matrix_model::{self, Cell, MatrixRow};

mod render;

const LABEL: i32 = 151;
const COL: i32 = 26;
const ROW: i32 = 19;
const TOP: i32 = 49;

pub(super) struct Matrix {
    bay: UnitId,
    bottom: bool,
    query: String,
    filtering: bool,
    folded: BTreeSet<UnitId>,
    rows: Vec<MatrixRow>,
    selected: Vec<End>,
    first_row: Option<usize>,
    row: usize,
    column: usize,
    hover: Option<(usize, usize)>,
    pending: Option<(usize, usize)>,
    targets: Vec<End>,
    skip: bool,
}

impl Matrix {
    fn new(bay: UnitId, project: &Project) -> Self {
        Self {
            bay,
            bottom: false,
            query: String::new(),
            filtering: false,
            folded: BTreeSet::new(),
            rows: matrix_model::rows(&project.document, "", &BTreeSet::new()),
            selected: Vec::new(),
            first_row: None,
            row: 0,
            column: 0,
            hover: None,
            pending: None,
            targets: Vec::new(),
            skip: false,
        }
    }

    pub(super) fn reset_preview(&mut self) {
        self.pending = None;
        self.targets.clear();
    }

    fn filter(&mut self, project: &Project) {
        self.rows = matrix_model::rows(&project.document, &self.query, &self.folded);
        self.row = 0;
        self.hover = None;
        self.selected.clear();
        self.first_row = None;
        self.reset_preview();
    }

    fn cell_at(&self, area: Rect, point: (i32, i32)) -> Option<(usize, usize)> {
        if !area.contains(point) || point.0 < area.x + LABEL || point.1 < area.y + TOP {
            return None;
        }
        let row = self.row + ((point.1 - area.y - TOP) / ROW) as usize;
        let col = self.column + ((point.0 - area.x - LABEL) / COL) as usize;
        self.rows.get(row)?.port().map(|_| (row, col))
    }

    fn scroll(
        &mut self,
        area: Rect,
        doc: &wirebay::document::Document,
        horizontal: bool,
        by: isize,
    ) {
        let (offset, full, visible) = if horizontal {
            (
                &mut self.column,
                doc.patch_pairs(self.bay),
                (area.w - LABEL) / COL,
            )
        } else {
            (&mut self.row, self.rows.len(), (area.h - TOP) / ROW)
        };
        *offset = offset
            .saturating_add_signed(by)
            .min(full.saturating_sub(visible.max(1) as usize));
        self.hover = None;
    }

    fn preview(&mut self, doc: &wirebay::document::Document) -> String {
        self.targets.clear();
        let Some((_, column)) = self.pending else {
            return "MATRIX / SELECT A CELL".into();
        };
        let destinations = matrix_model::targets(
            doc,
            self.bay,
            self.bottom,
            column,
            self.selected.len(),
            self.skip,
        );
        match doc.validate_ordered_connections(&self.selected, &destinations) {
            Ok(()) => {
                self.targets = destinations;
                format!(
                    "{} PATCHES | ENTER CONNECT | G SKIP / CONTIGUOUS",
                    self.selected.len()
                )
            }
            Err(error) => {
                let connected = self.selected.len() == 1
                    && matrix_model::end(doc, self.bay, self.bottom, column).is_some_and(
                        |target| {
                            matches!(
                                matrix_model::cell(doc, &self.selected[0], &target),
                                Cell::Connected(_)
                            )
                        },
                    );
                if connected {
                    "CABLE SELECTED | DEL DISCONNECT".into()
                } else {
                    error.into()
                }
            }
        }
    }
}

impl State {
    pub(super) fn toggle_matrix(&mut self, size: (i32, i32)) {
        if self.matrix.take().is_some() {
            return;
        }
        let Some(project) = &self.project else { return };
        let Some(bay) = self.unit.filter(|&unit| project.document.is_bay(unit)) else {
            self.status = "ADD A PATCHBAY TO OPEN MATRIX".into();
            return;
        };
        if !self.overview {
            self.toggle_overview(size.0, size.1);
        }
        self.wiring.clear();
        self.selected_port = None;
        self.matrix = Some(Matrix::new(bay, self.project.as_ref().unwrap()));
        self.status = "MATRIX | SELECT CELLS / ENTER PATCH | SHIFT / CTRL SELECT PORTS".into();
    }

    pub(super) fn matrix_press(&mut self, e: ButtonPressEvent, size: (i32, i32)) -> bool {
        let Some(matrix) = &mut self.matrix else {
            return false;
        };
        let project = self.project.as_ref().expect("matrix has document");
        let doc = &project.document;
        let point = (e.event_x.into(), e.event_y.into());
        let area = scene::viewport(size.0, size.1, self.sidebar);
        if !area.contains(point) {
            return false;
        }
        if matches!(e.detail, 4 | 5) {
            matrix.scroll(
                area,
                doc,
                e.state.contains(KeyButMask::SHIFT),
                if e.detail == 4 { -3 } else { 3 },
            );
            return true;
        }
        if e.detail != 1 {
            return true;
        }
        let x = point.0 - area.x;
        let y = point.1 - area.y;
        if y < 24 {
            match x {
                0..=23 | 111..=135 => {
                    let bays: Vec<_> = doc.units().filter(|&id| doc.is_bay(id)).collect();
                    if let Some(at) = bays.iter().position(|&id| id == matrix.bay) {
                        let next = if x < 24 {
                            (at + bays.len() - 1) % bays.len()
                        } else {
                            (at + 1) % bays.len()
                        };
                        matrix.bay = bays[next];
                        matrix.column = 0;
                    }
                    matrix.reset_preview();
                }
                139..=217 => {
                    matrix.bottom = !matrix.bottom;
                    matrix.reset_preview();
                }
                _ => matrix.filtering = true,
            }
            matrix.hover = None;
            return true;
        }
        matrix.filtering = false;
        let row = matrix.row + ((y - TOP).max(0) / ROW) as usize;
        let shift = e.state.contains(KeyButMask::SHIFT);
        let ctrl = e.state.contains(KeyButMask::CONTROL);
        if y >= TOP {
            match matrix.rows.get(row) {
                Some(MatrixRow::Device(id, _)) => {
                    if !matrix.folded.insert(*id) {
                        matrix.folded.remove(id);
                    }
                    let offset = matrix.row;
                    matrix.filter(project);
                    matrix.row = offset.min(matrix.rows.len().saturating_sub(1));
                }
                Some(MatrixRow::Port(port)) if shift || ctrl || x < LABEL => {
                    if shift {
                        let first = *matrix.first_row.get_or_insert(row);
                        matrix.selected = matrix.rows[first.min(row)..=first.max(row)]
                            .iter()
                            .filter_map(MatrixRow::port)
                            .cloned()
                            .collect();
                    } else {
                        matrix.first_row = Some(row);
                        if let Some(index) = matrix.selected.iter().position(|value| value == port)
                        {
                            matrix.selected.remove(index);
                        } else {
                            matrix.selected.push(port.clone());
                        }
                    }
                    matrix.reset_preview();
                    self.status = format!("{} PORTS | CLICK TARGET COLUMN", matrix.selected.len());
                }
                Some(MatrixRow::Port(port)) => {
                    if matrix.selected.is_empty()
                        || matrix.pending.is_some() && matrix.selected.len() == 1
                    {
                        matrix.selected = vec![port.clone()];
                    }
                    matrix.pending = Some((row, matrix.column + ((x - LABEL) / COL) as usize));
                    self.status = matrix.preview(doc);
                }
                None => {}
            }
        } else if x >= LABEL && !matrix.selected.is_empty() {
            matrix.pending = Some((row, matrix.column + ((x - LABEL) / COL) as usize));
            self.status = matrix.preview(doc);
        }
        true
    }

    pub(super) fn matrix_key(&mut self, sym: u32, ctrl: bool, size: (i32, i32)) -> bool {
        let Some(matrix) = &mut self.matrix else {
            return false;
        };
        let project = self.project.as_ref().expect("matrix has document");
        let area = scene::viewport(size.0, size.1, self.sidebar);
        match sym {
            0xff1b => self.matrix = None,
            0xff0d if !matrix.targets.is_empty() => {
                let (src, dst) = (matrix.selected.clone(), matrix.targets.clone());
                matrix.reset_preview();
                self.connect_matrix(src, dst);
            }
            0xffff if matrix.pending.is_some() => {
                let (_, column) = matrix.pending.unwrap();
                if let (Some(from), Some(to)) = (
                    matrix.selected.first(),
                    matrix_model::end(&project.document, matrix.bay, matrix.bottom, column),
                ) {
                    if matches!(
                        matrix_model::cell(&project.document, from, &to),
                        Cell::Connected(_)
                    ) {
                        let from = from.clone();
                        matrix.reset_preview();
                        self.disconnect(from);
                    }
                }
            }
            0xff51 | 0xff53 if ctrl => {
                self.shift_matrix_cables(if sym == 0xff51 { -1 } else { 1 });
            }
            0xff51..=0xff54 => {
                matrix.scroll(
                    area,
                    &project.document,
                    matches!(sym, 0xff51 | 0xff53),
                    if sym <= 0xff52 { -1 } else { 1 },
                );
            }
            0x2f if !matrix.filtering => matrix.filtering = true,
            0x67 | 0x47 if !matrix.filtering && !ctrl => {
                matrix.skip = !matrix.skip;
                self.status = matrix.preview(&project.document);
            }
            0xff08 if matrix.filtering => {
                matrix.query.pop();
                matrix.filter(project);
            }
            _ if matrix.filtering && !ctrl => {
                if let Some(ch) = char::from_u32(if sym >> 24 == 1 {
                    sym & 0x00ff_ffff
                } else {
                    sym
                })
                .filter(|c| !c.is_control() && (sym < 256 || sym >> 24 == 1))
                {
                    matrix.query.push(ch);
                    if matrix.query.len() <= 256 {
                        matrix.filter(project);
                    } else {
                        matrix.query.pop();
                    }
                }
            }
            _ => return false,
        }
        true
    }

    fn connect_matrix(&mut self, sources: Vec<End>, targets: Vec<End>) {
        let project = self.project.as_mut().expect("matrix has document");
        match project.document.connect_ordered(&sources, &targets) {
            Ok(ids) => {
                let count = ids.len();
                self.record_cables(
                    ids.into_iter().map(|id| (id, None)).collect(),
                    format!("{count} MATRIX CABLES"),
                    [None, None],
                );
                self.refresh_bay();
                self.status = format!("{count} CABLES CREATED | CTRL Z UNDO");
            }
            Err(error) => self.status = error.into(),
        }
    }

    fn shift_matrix_cables(&mut self, step: isize) {
        let project = self.project.as_mut().expect("matrix has document");
        let matrix = self.matrix.as_mut().unwrap();
        let doc = &mut project.document;
        let result = (|| {
            let mut ids = Vec::new();
            let mut moves = Vec::new();
            let count = doc.patch_pairs(matrix.bay);
            for source in &matrix.selected {
                let id = doc
                    .attached(source)
                    .ok_or("Select a connected matrix port")?;
                let cable = &doc.cables[&id];
                if cable.third_end().is_some() {
                    return Err("Move Y branches from the studio");
                }
                let from = if cable.a == *source {
                    &cable.b
                } else {
                    &cable.a
                };
                let (number, _) = patchbay::socket(&from.socket, patchbay::Side::Rear, count)
                    .filter(|&(_, top)| from.unit == matrix.bay && top != matrix.bottom)
                    .ok_or("Cable does not end on this bay row")?;
                let to = (number - 1)
                    .checked_add_signed(step)
                    .and_then(|column| matrix_model::end(doc, matrix.bay, matrix.bottom, column))
                    .ok_or("Destination is outside the bay")?;
                ids.push(id);
                moves.push((from.clone(), to));
            }
            let before = cable_edits::snapshot(doc, ids);
            doc.repatch_ordered(&moves)?;
            Ok(before)
        })();
        match result {
            Ok(before) if !before.is_empty() => {
                let count = before.len();
                matrix.reset_preview();
                self.record_cables(before, format!("{count} MATRIX REPATCHES"), [None, None]);
                self.refresh_bay();
                self.status = format!("{count} CABLES REPATCHED | CTRL Z UNDO");
            }
            Ok(_) => {}
            Err(error) => self.status = error.into(),
        }
    }

    pub(super) fn matrix_hover(&mut self, point: (i32, i32), size: (i32, i32)) -> bool {
        let Some(matrix) = &mut self.matrix else {
            return false;
        };
        let area = scene::viewport(size.0, size.1, self.sidebar);
        let next = matrix.cell_at(area, point);
        std::mem::replace(&mut matrix.hover, next) != next
    }

    pub(super) fn draw_matrix(&self, frame: &mut Frame, pal: &scene::Palette) {
        if let (Some(matrix), Some(project)) = (&self.matrix, &self.project) {
            render::draw(frame, pal, project, matrix, self.sidebar);
        }
    }
}
