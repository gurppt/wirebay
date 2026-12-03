use super::{
    App, Result, Surface, ACTIVE, BG, DARK, ERROR, MUTED, PANEL, PICKED, RIM, SELECTED, TEAL, WHITE,
};
use crate::app::{Matrix, MatrixGrid as Grid, MatrixRow};

impl Surface<'_> {
    pub(super) fn matrix(
        &self,
        a: &App,
        state: &Matrix,
        cabled: &crate::document::CabledPorts<'_>,
    ) -> Result<()> {
        let grid = Grid::new(a.canvas_area());
        let x = grid.area.x;
        let y = grid.area.y;
        let bay = state.bay(&a.doc);
        let bays = state.bay_tabs(&a.doc).count();
        let sides = Grid::sides_at(bays);
        let search = Grid::search_at(bays);
        self.clip(grid.area)?;
        for (index, id) in state.bay_tabs(&a.doc).enumerate() {
            let at = x + index as i32 * Grid::BAY_TAB;
            self.rect(
                at,
                y,
                62,
                22,
                if bay == Some(id) { SELECTED } else { PANEL },
            )?;
            self.text_fit(
                at + 5,
                y + 16,
                52,
                if bay == Some(id) { TEAL } else { WHITE },
                a.doc.alias(id),
            )?;
        }
        let side = if state.bottom { "BOTTOM" } else { "TOP" };
        for (i, label) in ["TOP", "BOTTOM"].into_iter().enumerate() {
            let at = x + sides + i as i32 * 66;
            self.rect(at, y, 64, 22, if side == label { SELECTED } else { PANEL })?;
            self.text(at + 6, y + 16, WHITE, label)?;
        }
        let search_width = (grid.area.width - search - 102).clamp(0, 320);
        self.rect(x + search, y, search_width, 22, DARK)?;
        self.text_fit(
            x + search + 6,
            y + 16,
            search_width - 12,
            if state.filtering { ACTIVE } else { MUTED },
            if state.filter.is_empty() && !state.filtering {
                "/ Rechercher…"
            } else {
                &state.filter
            },
        )?;
        if search_width > 0 {
            let at = grid.area.right() - 96;
            self.rect(at, y, 96, 22, PANEL)?;
            self.text_fit(
                at + 4,
                y + 16,
                88,
                WHITE,
                if state.folded.is_empty() {
                    "Tout replier"
                } else {
                    "Tout déplier"
                },
            )?;
        }
        let rows = state.rows(&a.doc);
        let columns: Vec<_> = (state.column_offset..state.column_offset + grid.columns)
            .map_while(|col| state.end(&a.doc, col))
            .map(|end| cabled.attached(&end))
            .collect();
        self.rect(x, y + 25, grid.area.width, Grid::TOP - 26, PANEL)?;
        self.text_fit(x + 6, y + 45, Grid::LABEL - 10, MUTED, "APPAREIL / PRISE")?;
        let preview = match &a.drag {
            Some(crate::app::Drag::MatrixPatch {
                sources,
                target: Some((column, valid)),
            }) => Some((
                *column..*column + sources.len(),
                if *valid { ACTIVE } else { ERROR },
            )),
            _ => None,
        };
        for (index, attached) in columns.iter().enumerate() {
            let at = x + Grid::LABEL + index as i32 * Grid::CELL_W;
            let col = state.column_offset + index;
            let conflict = state
                .conflict
                .as_ref()
                .is_some_and(|end| state.end(&a.doc, col).as_ref() == Some(end));
            let color = if conflict {
                self.rect(at, y + 29, Grid::CELL_W - 1, 2, ERROR)?;
                ERROR
            } else if let Some((_, color)) =
                preview.as_ref().filter(|(range, _)| range.contains(&col))
            {
                self.rect(at, y + 29, Grid::CELL_W - 1, 2, *color)?;
                *color
            } else if col == state.column {
                PICKED
            } else {
                MUTED
            };
            let label = format!("{}{:02}", &side[..1], col + 1);
            self.small_text(at + 3, y + 45, color, &label)?;
            if attached.is_some() {
                self.rect(at + 20, y + 39, 2, 5, TEAL)?;
            }
        }
        let selected = state.selected_rows();
        let selected_cables = a.selected_ids();
        for (index, entry) in rows
            .iter()
            .skip(state.row_offset)
            .take(grid.rows)
            .enumerate()
        {
            let row = index + state.row_offset;
            let at = y + Grid::TOP + index as i32 * Grid::CELL_H;
            let port = match entry {
                MatrixRow::Device(id, count) => {
                    self.rect(x, at, grid.area.width, Grid::CELL_H - 1, PANEL)?;
                    let color = super::device_color(a, *id);
                    self.rect(x + 2, at + 3, 3, Grid::CELL_H - 7, color)?;
                    let folded = state.folded.contains(id) && state.filter.is_empty();
                    let toggle = if folded { '+' } else { '-' };
                    self.text_fit(
                        x + 8,
                        at + 14,
                        Grid::LABEL - 13,
                        color,
                        &format!("{toggle} {} ({count})", a.doc.alias(*id)),
                    )?;
                    continue;
                }
                MatrixRow::Port(port) => port,
            };
            let member = state
                .picked_ports
                .as_ref()
                .map_or_else(|| selected.contains(&row), |ports| ports.contains(port));
            let attached = cabled.attached(port);
            self.rect(
                x,
                at,
                grid.area.width,
                Grid::CELL_H - 1,
                if member {
                    SELECTED
                } else if row.is_multiple_of(2) {
                    DARK
                } else {
                    BG
                },
            )?;
            let socket = a.doc.socket(port).unwrap();
            self.text_fit(
                x + 17,
                at + 14,
                Grid::LABEL - 23,
                if state.conflict.as_ref() == Some(port) {
                    ERROR
                } else if member {
                    PICKED
                } else {
                    MUTED
                },
                &socket.label,
            )?;
            if attached.is_some() {
                self.rect(x + Grid::LABEL - 6, at + 7, 3, 5, TEAL)?;
            }
            for (index, &other) in columns.iter().enumerate() {
                let col = index + state.column_offset;
                let left = x + Grid::LABEL + index as i32 * Grid::CELL_W;
                self.rect(left, at, 1, Grid::CELL_H, RIM)?;
                if member && col == state.column {
                    self.rect(left + 1, at, Grid::CELL_W - 2, Grid::CELL_H - 1, PANEL)?;
                }
                if let Some(id) = attached.filter(|_| attached == other) {
                    let highlighted = state.picking_cables && selected_cables.contains(&id);
                    if highlighted {
                        self.rect(left + 1, at, Grid::CELL_W - 2, Grid::CELL_H - 1, SELECTED)?;
                    }
                    let marker = if a.doc.cables[&id].insert_y.is_some() {
                        'Y'
                    } else if a.doc.multipair_for(id).is_some() {
                        'M'
                    } else {
                        'C'
                    };
                    self.small_text(
                        left + 2,
                        at + 13,
                        if highlighted { PICKED } else { TEAL },
                        &format!("{marker}{id:03}"),
                    )?;
                }
            }
        }
        if let Some(crate::app::Drag::MatrixBox { start, end, .. }) = &a.drag {
            if start != end {
                let left = start.1.min(end.1).saturating_sub(state.column_offset);
                let top = start.0.min(end.0).saturating_sub(state.row_offset);
                let right = (start.1.max(end.1) + 1)
                    .saturating_sub(state.column_offset)
                    .min(grid.columns);
                let bottom = (start.0.max(end.0) + 1)
                    .saturating_sub(state.row_offset)
                    .min(grid.rows);
                if left < right && top < bottom {
                    self.rim(
                        crate::layout::Viewport {
                            x: x + Grid::LABEL + left as i32 * Grid::CELL_W,
                            y: y + Grid::TOP + top as i32 * Grid::CELL_H,
                            width: (right - left) as i32 * Grid::CELL_W,
                            height: (bottom - top) as i32 * Grid::CELL_H,
                        },
                        ACTIVE,
                    )?;
                }
            }
        }
        self.clear_clip()
    }
}
