use super::{
    i, point, App, Result, Surface, View, AMBER, BG, DARK, ERROR, MUTED, PANEL, RIM, SELECTED,
    TEAL, WHITE,
};
use crate::app::{outcome_label, PathPanel};
use wirebay::simulation::PathOutcome;

fn outcome_color(outcome: PathOutcome) -> u32 {
    match outcome {
        PathOutcome::Reached => TEAL,
        PathOutcome::Inactive => MUTED,
        PathOutcome::Indeterminate => AMBER,
        PathOutcome::Broken | PathOutcome::Conflict | PathOutcome::MissingPort => ERROR,
    }
}

impl Surface<'_> {
    pub(super) fn path_panel(&self, a: &App) -> Result<()> {
        let panel = PathPanel::new(a.width, a.height);
        let b = panel.bounds;
        let close = panel.close;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        self.text(b.x + 9, b.y + 16, TEAL, "TESTS DE TRAJET")?;
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 13, close.y + 13, WHITE, "Fermer")?;
        let list = panel.list;
        let outcome_x = panel.outcome_x();
        self.text(list.x + 6, list.y - 7, MUTED, "NOM DU TEST")?;
        self.text(outcome_x, list.y - 7, MUTED, "DIAGNOSTIC")?;
        self.rect(list.x, list.y, list.width, list.height, BG)?;
        for (row, case) in a
            .paths
            .cases
            .iter()
            .skip(a.paths.offset)
            .take(panel.rows())
            .enumerate()
        {
            let y = list.y + row as i32 * PathPanel::ROW;
            if a.paths.offset + row == a.paths.selected {
                self.rect(list.x, y, list.width, PathPanel::ROW, SELECTED)?;
            }
            self.text_fit(
                list.x + 6,
                y + 15,
                outcome_x - list.x - 12,
                WHITE,
                &case.test.name,
            )?;
            self.text_fit(
                outcome_x,
                y + 15,
                list.right() - outcome_x - 6,
                outcome_color(case.result.outcome),
                outcome_label(&case.result),
            )?;
        }
        for (index, (area, label)) in panel
            .actions
            .into_iter()
            .zip(["Nouveau", "Renommer", "Supprimer", "Localiser"])
            .enumerate()
        {
            let enabled = a.paths.rename.is_none() && (index == 0 || !a.paths.cases.is_empty());
            self.rect(area.x, area.y, area.width, area.height, PANEL)?;
            self.text_fit(
                area.x + 5,
                area.y + 15,
                area.width - 10,
                if enabled { WHITE } else { RIM },
                label,
            )?;
        }
        let y = b.bottom() - 42;
        if let Some(name) = &a.paths.rename {
            self.rect(list.x, y - 13, list.width, 19, SELECTED)?;
            self.text_fit(
                list.x + 5,
                y,
                list.width - 10,
                AMBER,
                &format!("Nom   {name}_   / Entree : valider"),
            )?;
        } else if let Some(case) = a.paths.cases.get(a.paths.selected) {
            let port = |end: &crate::document::End| {
                format!(
                    "{} {}",
                    a.doc.alias(end.unit),
                    a.doc.socket(end).map_or("?", |socket| &socket.label)
                )
            };
            self.text_fit(
                list.x + 5,
                y,
                list.width - 10,
                MUTED,
                &format!(
                    "{}  >  {}    /    {} passage(s)",
                    port(&case.test.source.end),
                    port(&case.test.destination.end),
                    case.test.via.len()
                ),
            )?;
        } else {
            self.text_fit(
                list.x + 5,
                y,
                list.width - 10,
                MUTED,
                "Nouveau / Choisir une source, les passages et la destination",
            )?;
        }
        Ok(())
    }

    pub(super) fn path_marker(&self, a: &App, face: View) -> Result<()> {
        let Some(case) = a.paths.located.and_then(|index| a.paths.cases.get(index)) else {
            return Ok(());
        };
        let result = &case.result;
        let end = &result.location;
        if end.is_front() != (face == View::Front) || a.doc.socket(end).is_none() {
            return Ok(());
        }
        if face == View::Rear {
            if let Some(id) = a.folded_owner(end.unit) {
                if let Some(frame) = a.frame_bounds(&a.frames[&id]) {
                    let ink = outcome_color(result.outcome);
                    self.small_text(frame.right() - 10, frame.bottom() - 6, ink, "!")?;
                }
                return Ok(());
            }
        }
        let anchor = a.camera_for(face).screen(a.layout_for(face).anchor(end));
        let color = outcome_color(result.outcome);
        self.dot(point(anchor), 9, color, false)?;
        if matches!(
            result.outcome,
            PathOutcome::Broken | PathOutcome::Conflict | PathOutcome::Indeterminate
        ) {
            let (x, y) = (i(anchor.x) + 18, i(anchor.y) - 13);
            let p = |dx, dy| x11rb::protocol::xproto::Point {
                x: x + dx,
                y: y + dy,
            };
            self.line(&[p(0, -6), p(-6, 5), p(6, 5), p(0, -6)], color)?;
            self.small_text(i32::from(x) - 2, i32::from(y) + 4, color, "!")?;
        }
        Ok(())
    }
}
