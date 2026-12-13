use super::{
    App, Result, Surface, ACTIVE, BG, CYAN, DARK, ERROR, GREEN, MUTED, PANEL, PICKED, RIM,
    SELECTED, TEAL, WHITE,
};
use crate::app::{Matrix, MatrixGrid as Grid, MatrixRow};

fn rollover_state(
    doc: &crate::document::Document,
    source: &crate::document::End,
    target: &crate::document::End,
) -> (u32, &'static str) {
    if doc
        .attached(source)
        .is_some_and(|id| doc.attached(target) == Some(id))
    {
        (GREEN, "V")
    } else if doc
        .validate_ordered_connections(std::slice::from_ref(source), std::slice::from_ref(target))
        .is_ok()
    {
        (CYAN, "+")
    } else {
        (ERROR, "X")
    }
}

#[test]
fn rollover_uses_physical_connection_rules() {
    use crate::document::{Document, End};
    let mut doc = Document::empty();
    let first = doc.install_patchbay(4).unwrap();
    let second = doc.install_patchbay(4).unwrap();
    let a = End::new(first, "rear-top-1");
    let b = End::new(second, "rear-bottom-1");
    assert_eq!(rollover_state(&doc, &a, &b), (CYAN, "+"));
    assert_eq!(rollover_state(&doc, &a, &a), (ERROR, "X"));
    doc.connect(a.clone(), b.clone()).unwrap();
    assert_eq!(rollover_state(&doc, &a, &b), (GREEN, "V"));
    assert_eq!(
        rollover_state(&doc, &a, &End::new(second, "rear-bottom-2")),
        (ERROR, "X")
    );
}

impl Surface<'_> {
    pub(super) fn matrix(
        &self,
        a: &App,
        state: &Matrix,
        cabled: &crate::document::CabledPorts<'_>,
    ) -> Result<()> {
        let grid = a.matrix_grid();
        let x = grid.area.x;
        let y = grid.area.y;
        let bay = state.bay(&a.doc);
        let bays = state.bay_tabs(&a.doc).count();
        let sides = Grid::sides_at(bays);
        let search = state.search_area(&grid, &a.doc);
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
            let ink = if i == 1 && bay.is_some_and(|id| !a.doc.has_normalisation(id)) {
                MUTED
            } else {
                WHITE
            };
            self.text(at + 6, y + 16, ink, label)?;
        }
        self.rect(search.x, search.y, search.width, search.height, DARK)?;
        if state.filter.value.is_empty() && !state.filtering {
            self.text_fit(
                search.x + 6,
                y + 16,
                search.width - 12,
                MUTED,
                "/ Rechercher…",
            )?;
        } else {
            self.text_input(search.x + 6, y + 16, search.width - 12, 1, &state.filter)?;
        }
        if search.width > 0 {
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
        // Validate at most the single cell under the pointer. The operation
        // uses the same document rule as matrix_apply, without mutation.
        let rollover = state.hover.and_then(|(row, col)| {
            let source = rows.get(row)?.port()?;
            let target = state.end(&a.doc, col)?;
            let status = rollover_state(&a.doc, source, &target);
            Some((row, col, status.0, status.1))
        });
        let columns: Vec<_> = (state.column_offset..state.column_offset + grid.columns)
            .map_while(|col| state.end(&a.doc, col))
            .map(|end| cabled.attached(&end))
            .collect();
        self.rect(x, y + 25, grid.area.width, Grid::TOP - 26, PANEL)?;
        self.text_fit(x + 6, y + 45, grid.label - 10, MUTED, "APPAREIL / PRISE")?;
        let preview = match &a.drag {
            Some(crate::app::Drag::MatrixPatch {
                sources,
                target: Some((column, valid)),
            }) => {
                let targets = state.patch_targets(&a.doc, *column, sources.len(), a.skip_busy);
                Some((targets, if *valid { ACTIVE } else { ERROR }))
            }
            _ => None,
        };
        for (index, attached) in columns.iter().enumerate() {
            let at = x + grid.label + index as i32 * grid.cell_w;
            let col = state.column_offset + index;
            let conflict = state
                .conflict
                .as_ref()
                .is_some_and(|end| state.end(&a.doc, col).as_ref() == Some(end));
            let color = if conflict {
                self.rect(at, y + 29, grid.cell_w - 1, 2, ERROR)?;
                ERROR
            } else if let Some((_, color)) = preview.as_ref().filter(|(targets, _)| {
                state
                    .end(&a.doc, col)
                    .is_some_and(|end| targets.contains(&end))
            }) {
                self.rect(at, y + 29, grid.cell_w - 1, 2, *color)?;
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
            let at = y + Grid::TOP + index as i32 * grid.cell_h;
            let port = match entry {
                MatrixRow::Device(id, count) => {
                    self.rect(x, at, grid.area.width, grid.cell_h - 1, PANEL)?;
                    let color = super::device_color(a, *id);
                    self.rect(x + 2, at + 3, 3, grid.cell_h - 7, color)?;
                    let folded = state.folded.contains(id) && state.filter.value.is_empty();
                    let toggle = if folded { '+' } else { '-' };
                    self.text_fit(
                        x + 8,
                        at + 14,
                        grid.label - 13,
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
                grid.cell_h - 1,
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
                grid.label - 23,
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
                self.rect(x + grid.label - 6, at + 7, 3, 5, TEAL)?;
            }
            for (index, &other) in columns.iter().enumerate() {
                let col = index + state.column_offset;
                let left = x + grid.label + index as i32 * grid.cell_w;
                self.rect(left, at, 1, grid.cell_h, RIM)?;
                if member && col == state.column {
                    self.rect(left + 1, at, grid.cell_w - 2, grid.cell_h - 1, PANEL)?;
                }
                if let Some((_, _, color, symbol)) = rollover
                    .filter(|&(hover_row, hover_col, _, _)| hover_row == row && hover_col == col)
                {
                    self.rect(left + 1, at + 1, grid.cell_w - 2, grid.cell_h - 2, DARK)?;
                    self.rim(
                        crate::layout::Viewport {
                            x: left + 1,
                            y: at + 1,
                            width: grid.cell_w - 2,
                            height: grid.cell_h - 2,
                        },
                        color,
                    )?;
                    self.small_text(left + (grid.cell_w - 5) / 2, at + 13, color, symbol)?;
                    continue;
                }
                if let Some(id) = attached.filter(|_| attached == other) {
                    let highlighted = state.picking_cables && selected_cables.contains(&id);
                    if highlighted {
                        self.rect(left + 1, at, grid.cell_w - 2, grid.cell_h - 1, SELECTED)?;
                    }
                    let marker = if a.doc.cables[&id].third_end().is_some() {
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
                            x: x + grid.label + left as i32 * grid.cell_w,
                            y: y + Grid::TOP + top as i32 * grid.cell_h,
                            width: (right - left) as i32 * grid.cell_w,
                            height: (bottom - top) as i32 * grid.cell_h,
                        },
                        ACTIVE,
                    )?;
                }
            }
        }
        self.clear_clip()
    }
}
