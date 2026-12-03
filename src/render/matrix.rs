use super::{
    App, Result, Surface, ACTIVE, BG, DARK, MUTED, PANEL, PICKED, RIM, SELECTED, TEAL, WHITE,
};
use crate::app::{Matrix, MatrixGrid as Grid};

impl Surface<'_> {
    pub(super) fn matrix(
        &self,
        a: &App,
        state: &Matrix,
        cabled: &crate::document::CabledPorts<'_>,
    ) -> Result<()> {
        let grid = Grid::new(a.width, a.height);
        let x = grid.area.x;
        let y = grid.area.y;
        let bay = state.bay(&a.doc);
        self.clip(grid.area)?;
        self.rect(x, y, 96, 22, PANEL)?;
        self.text(
            x + 6,
            y + 16,
            TEAL,
            bay.map_or("Aucune PB", |id| a.doc.alias(id)),
        )?;
        self.rect(x + 100, y, 76, 22, PANEL)?;
        let side = if state.bottom { "BOTTOM" } else { "TOP" };
        self.text(x + 108, y + 16, WHITE, side)?;
        let search_width = (grid.area.width - 180).clamp(0, 360);
        self.rect(x + 180, y, search_width, 22, DARK)?;
        self.text_fit(
            x + 186,
            y + 16,
            search_width - 12,
            if state.filtering { ACTIVE } else { MUTED },
            if state.filter.is_empty() && !state.filtering {
                "/ Rechercher un appareil ou une prise"
            } else {
                &state.filter
            },
        )?;
        let ports = state.ports(&a.doc);
        let columns: Vec<_> = (state.column_offset..state.column_offset + grid.columns)
            .map_while(|col| state.end(&a.doc, col))
            .map(|end| cabled.attached(&end))
            .collect();
        self.rect(x, y + 25, grid.area.width, Grid::TOP - 26, PANEL)?;
        self.text_fit(x + 6, y + 45, Grid::LABEL - 10, MUTED, "APPAREIL / PRISE")?;
        for (index, attached) in columns.iter().enumerate() {
            let at = x + Grid::LABEL + index as i32 * Grid::CELL_W;
            let col = state.column_offset + index;
            let color = if col == state.column { PICKED } else { MUTED };
            let label = format!("{}{:02}", &side[..1], col + 1);
            self.text(at + 6, y + 45, color, &label)?;
            if attached.is_some() {
                self.rect(at + 30, y + 39, 3, 5, TEAL)?;
            }
        }
        let selected = state.selected_rows();
        for (index, port) in ports
            .iter()
            .skip(state.row_offset)
            .take(grid.rows)
            .enumerate()
        {
            let row = index + state.row_offset;
            let at = y + Grid::TOP + index as i32 * Grid::CELL_H;
            let member = selected.contains(&row);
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
            let label = format!("{} / {}", a.doc.alias(port.unit), socket.label);
            self.text_fit(
                x + 7,
                at + 14,
                Grid::LABEL - 13,
                if member { PICKED } else { MUTED },
                &label,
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
                    let marker = if a.doc.cables[&id].insert_y.is_some() {
                        'Y'
                    } else if a.doc.multipair_for(id).is_some() {
                        'M'
                    } else {
                        'C'
                    };
                    self.text(left + 4, at + 14, TEAL, &format!("{marker}{id:03}"))?;
                }
            }
        }
        self.clear_clip()
    }
}
