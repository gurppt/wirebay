use super::*;
use crate::paint::{Color, Face};

pub(super) fn draw(
    frame: &mut Frame,
    pal: &scene::Palette,
    project: &Project,
    matrix: &Matrix,
    sidebar: i32,
) {
    let area = scene::viewport(frame.width, frame.height, sidebar);
    let doc = &project.document;
    let index = doc.cabled_ports();
    frame.clip(area);
    frame.rect(area, pal.canvas);
    let bar = Rect { h: 24, ..area };
    frame.rect(bar, pal.panel);
    label(frame, bar, 6, "<", pal.text);
    label(frame, bar, 28, doc.alias(matrix.bay), pal.text);
    label(frame, bar, 116, ">", pal.text);
    label(
        frame,
        bar,
        143,
        if matrix.bottom { "BOTTOM" } else { "TOP" },
        pal.accent,
    );
    let search = format!(
        "{}SEARCH: {}",
        if matrix.filtering { "> " } else { "" },
        matrix.query
    );
    label(frame, bar, 231, &search, pal.text);

    let columns: Vec<_> = (matrix.column..)
        .map_while(|col| matrix_model::end(doc, matrix.bay, matrix.bottom, col))
        .take(((area.w - LABEL) / COL).max(0) as usize)
        .collect();
    for (col, end) in columns.iter().enumerate() {
        let rect = Rect {
            x: area.x + LABEL + col as i32 * COL,
            y: area.y + 25,
            w: COL - 1,
            h: 23,
        };
        let preview = matrix.targets.contains(end);
        frame.rect(rect, if preview { pal.blue } else { pal.panel });
        label(
            frame,
            rect,
            3,
            &format!(
                "{}{:02}",
                if matrix.bottom { 'B' } else { 'T' },
                matrix.column + col + 1
            ),
            if preview { pal.canvas } else { pal.text },
        );
    }

    let hover = matrix.hover.and_then(|(row, col)| {
        let source = matrix.rows.get(row)?.port()?;
        let target = columns.get(col.checked_sub(matrix.column)?)?;
        Some((row, col, matrix_model::cell(doc, source, target)))
    });
    for (local, row) in matrix
        .rows
        .iter()
        .skip(matrix.row)
        .take(((area.h - TOP) / ROW).max(0) as usize)
        .enumerate()
    {
        let absolute = matrix.row + local;
        let rect = Rect {
            y: area.y + TOP + local as i32 * ROW,
            h: ROW - 1,
            ..area
        };
        let port = match row {
            MatrixRow::Device(id, count) => {
                frame.rect(rect, pal.panel);
                let fold = if matrix.folded.contains(id) && matrix.query.is_empty() {
                    '+'
                } else {
                    '-'
                };
                label(
                    frame,
                    rect,
                    5,
                    &format!("{fold} {} ({count})", doc.name(*id)),
                    pal.text,
                );
                continue;
            }
            MatrixRow::Port(port) => port,
        };
        let Some(socket) = doc.socket(port) else {
            continue;
        };
        let selected = matrix.selected.contains(port);
        frame.rect(rect, if selected { pal.panel } else { pal.canvas });
        label(
            frame,
            Rect {
                w: LABEL - 1,
                ..rect
            },
            17,
            &socket.label,
            if selected { pal.accent } else { pal.text },
        );
        let attached = index.attached(port);
        for (col, to) in columns.iter().enumerate() {
            let rect = Rect {
                x: rect.x + LABEL + col as i32 * COL,
                w: COL - 1,
                ..rect
            };
            let existing = attached.filter(|_| attached == index.attached(to));
            let hot = hover
                .as_ref()
                .filter(|(row, column, _)| absolute == *row && matrix.column + col == *column);
            frame.rect(Rect { w: 1, ..rect }, pal.border);
            if let Some((_, _, state)) = hot {
                let (color, symbol) = match state {
                    Cell::Connected(_) => (pal.active, "V"),
                    Cell::Possible => (pal.blue, "+"),
                    Cell::Blocked(_) => (pal.error, "X"),
                };
                frame.frame(rect, pal.canvas, color, color);
                label(frame, rect, 9, symbol, color);
            } else if let Some(id) = existing {
                let cable = &doc.cables[&id];
                let mark = if cable.third_end().is_some() {
                    "Y"
                } else if doc.multipair_for(id).is_some() {
                    "M"
                } else {
                    "C"
                };
                label(frame, rect, 9, mark, pal.accent);
            }
        }
    }
}

fn label(frame: &mut Frame, rect: Rect, left: i32, s: &str, color: Color) {
    paint::screen_text(
        frame,
        rect.x + left,
        rect.y + 3,
        s,
        Face::Body,
        rect.w - left - 2,
        color,
    );
}
