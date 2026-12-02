use super::{
    p, point, App, Result, Surface, AMBER, BG, DARK, MUTED, PAINT, PANEL, RIM, SELECTED, TEAL,
    WHITE,
};
use crate::app::{MultPanel, TablePanel, MULTIPAIR_ACTIONS, MULTIPAIR_WIDTH};
use std::collections::BTreeSet;

impl Surface<'_> {
    pub(super) fn multipair_panel(&self, a: &App) -> Result<()> {
        let state = a.multipair_panel.as_ref().unwrap();
        let panel = TablePanel::new(a.width, a.height, MULTIPAIR_WIDTH);
        let b = panel.bounds;
        let close = panel.close;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        let title = state.editor.as_ref().map_or_else(
            || "MULTIPAIRES PHYSIQUES".into(),
            |editor| {
                format!(
                    "M{:03} / {} / {} × {}",
                    editor.id,
                    editor.pair.name,
                    editor.pair.left.short(),
                    editor.pair.right.short()
                )
            },
        );
        self.text_fit(b.x + 9, b.y + 16, b.width - 85, TEAL, &title)?;
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 13, close.y + 13, WHITE, "Fermer")?;
        let list = panel.list;
        self.rect(list.x, list.y, list.width, list.height, BG)?;
        let row = |index: usize| {
            let y = list.y + index as i32 * TablePanel::ROW;
            if state.offset + index == state.selected {
                self.rect(list.x, y, list.width, TablePanel::ROW, SELECTED)?;
            }
            Ok::<_, Box<dyn std::error::Error>>(y + 15)
        };
        let middle = list.x + list.width / 2;
        if let Some(editor) = &state.editor {
            self.text(list.x + 6, list.y - 7, MUTED, "VOIE   CÂBLE      DÉPART")?;
            self.text(middle, list.y - 7, MUTED, "ARRIVÉE")?;
            for (i, lane) in editor
                .pair
                .lanes
                .iter()
                .enumerate()
                .skip(state.offset)
                .take(panel.rows())
            {
                let y = row(i - state.offset)?;
                self.text(list.x + 6, y, TEAL, &format!("{:02}", i + 1))?;
                if let Some((lane, cable)) =
                    lane.and_then(|lane| a.doc.cables.get(&lane.cable).map(|cable| (lane, cable)))
                {
                    let (left, right) = if lane.reversed {
                        (&cable.b, &cable.a)
                    } else {
                        (&cable.a, &cable.b)
                    };
                    self.text(list.x + 42, y, MUTED, &format!("C{:03}", lane.cable))?;
                    self.text_fit(
                        list.x + 120,
                        y,
                        middle - list.x - 128,
                        WHITE,
                        &a.doc.cable_address(left),
                    )?;
                    self.text_fit(
                        middle,
                        y,
                        list.right() - middle - 8,
                        WHITE,
                        &a.doc.cable_address(right),
                    )?;
                } else {
                    self.text(list.x + 42, y, MUTED, "Libre")?;
                }
            }
            for (i, (area, (label, value))) in MultPanel::fields(&panel)
                .into_iter()
                .zip([
                    ("Nom", editor.pair.name.as_str()),
                    ("Voies", &editor.capacity),
                    ("mm", &editor.length),
                ])
                .enumerate()
            {
                let active = editor.field == Some(i);
                self.rect(
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    if active { SELECTED } else { PANEL },
                )?;
                let cursor = if active { "_" } else { "" };
                self.text_fit(
                    area.x + 6,
                    area.y + 15,
                    area.width - 12,
                    WHITE,
                    &format!("{label}  {value}{cursor}"),
                )?;
            }
            for (i, (area, label)) in panel.actions.into_iter().zip(MULTIPAIR_ACTIONS).enumerate() {
                self.rect(area.x, area.y, area.width, area.height, PANEL)?;
                let color = if i == 3 && !a.doc.multipairs().contains_key(&editor.id) {
                    RIM
                } else {
                    WHITE
                };
                self.text(area.x + 6, area.y + 15, color, label)?;
                if i == 2 {
                    self.rect(
                        area.right() - 23,
                        area.y + 6,
                        12,
                        10,
                        editor.pair.color.map_or(TEAL, |n| PAINT[n]),
                    )?;
                }
            }
        } else {
            self.text(list.x + 6, list.y - 7, MUTED, "ID       NOM")?;
            self.text(middle, list.y - 7, MUTED, "VOIES ET FICHES")?;
            for (i, (&id, pair)) in a
                .doc
                .multipairs()
                .iter()
                .skip(state.offset)
                .take(panel.rows())
                .enumerate()
            {
                let y = row(i)?;
                self.text(list.x + 6, y, TEAL, &format!("M{id:03}"))?;
                self.text_fit(list.x + 60, y, middle - list.x - 65, WHITE, &pair.name)?;
                self.text_fit(
                    middle,
                    y,
                    list.right() - middle - 8,
                    MUTED,
                    &format!("{} / {}", pair.connected(&a.doc), pair.spec().label()),
                )?;
            }
            if !a.doc.multipairs().is_empty() {
                for (i, label) in [(3, "Voir la nappe"), (4, "Éditer")] {
                    let area = panel.actions[i];
                    self.rect(area.x, area.y, area.width, area.height, PANEL)?;
                    self.text(area.x + 6, area.y + 15, WHITE, label)?;
                }
            }
        }
        let notice = if !state.notice.is_empty() {
            state.notice.as_str()
        } else if state.editor.is_some() {
            "Vérifier l’ordre des voies et saisir la capacité et la longueur communes"
        } else {
            "Câblage → Assembler / éditer un multipaire depuis une sélection de câbles"
        };
        self.text_fit(
            list.x + 6,
            b.bottom() - 69,
            list.width - 12,
            if state.notice.is_empty() {
                MUTED
            } else {
                AMBER
            },
            notice,
        )
    }

    pub(super) fn multipair_fanout(&self, a: &App, selected: &BTreeSet<u32>) -> Result<()> {
        let Some(pair) = a.shown_multipair.and_then(|id| a.doc.multipairs().get(&id)) else {
            return Ok(());
        };
        if selected.is_empty()
            || selected.len() != pair.connected(&a.doc)
            || selected
                .iter()
                .any(|id| !pair.member_ids().any(|member| member == *id))
        {
            return Ok(());
        }
        let mut anchors = Vec::with_capacity(selected.len());
        let mut left = p(0., 0.);
        let mut right = p(0., 0.);
        for lane in pair.lanes.iter().flatten() {
            let Some(cable) = a.doc.cables.get(&lane.cable) else {
                continue;
            };
            let (x, y) = if lane.reversed {
                (&cable.b, &cable.a)
            } else {
                (&cable.a, &cable.b)
            };
            let (x, y) = (
                a.camera.screen(a.layout.anchor(x)),
                a.camera.screen(a.layout.anchor(y)),
            );
            anchors.push((x, y));
            left = left + x;
            right = right + y;
        }
        let n = anchors.len() as f64;
        let dock = |t| {
            p(
                (left.x + (right.x - left.x) * t) / n,
                (left.y + (right.y - left.y) * t) / n,
            )
        };
        let (start, end) = (dock(0.30), dock(0.70));
        let color = pair.color.map_or(TEAL, |n| PAINT[n]);
        for (x, y) in anchors {
            self.line(&[point(x), point(start)], color)?;
            self.line(&[point(end), point(y)], color)?;
        }
        let delta = end - start;
        let side = if delta.x.abs() > delta.y.abs() {
            p(0., 1.)
        } else {
            p(1., 0.)
        };
        for offset in [p(0., 0.), side, p(-side.x, -side.y)] {
            self.line(&[point(start + offset), point(end + offset)], color)?;
        }
        Ok(())
    }
}
