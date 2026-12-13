use super::{
    App, Hit, Result, Surface, View, AMBER, BG, DARK, MUTED, PANEL, PICKED, RIM, SELECTED, TEAL,
    WHITE,
};
use crate::app::{MultPanel, TablePanel, MULTIPAIR_ACTIONS, MULTIPAIR_WIDTH};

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
                    "M{:03} / {} / {} voies",
                    editor.id,
                    editor.pair.name,
                    editor.pair.lanes.len()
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
                let plugs = editor.pair.lane_plugs(*lane);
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
                        &format!("{}  {}", plugs.0.short(), a.doc.cable_address(left)),
                    )?;
                    self.text_fit(
                        middle,
                        y,
                        list.right() - middle - 8,
                        WHITE,
                        &format!("{}  {}", plugs.1.short(), a.doc.cable_address(right)),
                    )?;
                } else {
                    let state = if lane.is_some() {
                        "Débranchée"
                    } else {
                        "Libre"
                    };
                    self.text(list.x + 42, y, MUTED, state)?;
                    self.text(list.x + 120, y, MUTED, plugs.0.short())?;
                    self.text(middle, y, MUTED, plugs.1.short())?;
                }
            }
            for (i, (area, label)) in MultPanel::fields(&panel)
                .into_iter()
                .zip(["Nom", "Voies", "m"])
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
                let value = MultPanel::text_area(&panel, i);
                self.text_fit(area.x + 6, area.y + 15, 34, MUTED, label)?;
                self.text_input(value.x, value.y + 9, value.width, 1, &editor.fields[i])?;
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
                        editor
                            .pair
                            .color
                            .map_or(TEAL, |n| a.device_palette()[[0, 3, 2, 1][n]]),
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
            "R : inverser A/B / Ctrl+↑↓ : ordonner / Longueur commune en m"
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

    pub(super) fn multipair_fanout(&self, a: &App) -> Result<()> {
        let mut marker_budget = 32;
        for ribbon in a.ribbons_for_camera(a.camera_for(View::Rear)) {
            self.multipair_ribbon(a, &ribbon, &mut marker_budget)?;
        }
        Ok(())
    }

    fn multipair_ribbon(
        &self,
        a: &App,
        ribbon: &crate::app::Ribbon,
        marker_budget: &mut usize,
    ) -> Result<()> {
        let selected = a
            .selected_multipair()
            .is_some_and(|(id, _)| id == ribbon.id)
            || a.hover == Some(Hit::Ribbon(ribbon.id))
            || ribbon
                .branches
                .iter()
                .any(|lane| a.hover == Some(Hit::Cable(lane.0)));
        let color = ribbon
            .color
            .map_or(TEAL, |n| a.device_palette()[[0, 3, 2, 1][n]]);
        let (start, end) = (ribbon.start, ribbon.end);
        let camera = a.camera_for(View::Rear);
        let viewport = camera.viewport;
        let phase = a
            .ribbon_transition
            .as_ref()
            .filter(|t| t.id == ribbon.id)
            .map_or(1., |t| t.progress());
        if phase < 1. {
            for &(id, _, lane) in &ribbon.branches {
                let ink = self.cord_ink(
                    super::cable_color(a, &a.doc.cables[&id]),
                    a.selected_multipair().is_some() && !selected,
                );
                let path =
                    ribbon.animated_lane_path(lane, camera, a.preferences.cable_slack, phase);
                self.canvas_cord(
                    path,
                    camera,
                    ink,
                    selected,
                    [true, true],
                    a.preferences.cable_thickness,
                )?;
            }
            return Ok(());
        }
        for (id, _, left, right) in ribbon.fanouts() {
            let ink = self.cord_ink(
                super::cable_color(a, &a.doc.cables[&id]),
                a.selected_multipair().is_some() && !selected,
            );
            self.canvas_cord(
                left,
                camera,
                ink,
                selected,
                [true, false],
                a.preferences.cable_thickness,
            )?;
            self.canvas_cord(
                right,
                camera,
                ink,
                selected,
                [false, true],
                a.preferences.cable_thickness,
            )?;
        }
        let trunk_width = crate::app::Ribbon::trunk_width(camera.zoom, selected)
            + crate::layout::logical_stroke(
                f64::from(a.preferences.cable_thickness.saturating_sub(2)),
                camera.zoom,
                0,
            );
        self.physical_stroke([start, end], camera, color, trunk_width, selected)?;
        if let Some(simulation) = &a.signal {
            for &(id, reversed, [from, exit_a, exit_b, to]) in &ribbon.branches {
                if *marker_budget == 0 {
                    break;
                }
                let cable = &a.doc.cables[&id];
                if let (Some(forward), Some(signal)) = (
                    simulation.rear_branch_from_a(id, false),
                    a.signal_at(&cable.a),
                ) {
                    *marker_budget -= 1;
                    self.signal_marks(
                        &[from, exit_a, start, end, exit_b, to],
                        forward != reversed,
                        signal.confirmed.iter().copied(),
                        a.signal_frame + u64::from(id) % 17,
                        viewport,
                    )?;
                }
            }
        }
        let label = format!(
            "MP{:02}  {}/{}",
            ribbon.id,
            ribbon.branches.len(),
            ribbon.capacity
        );
        self.scene_label(
            (start + end) * 0.5,
            camera,
            if selected { PICKED } else { color },
            &label,
        )
    }
}
