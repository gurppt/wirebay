use super::*;
use crate::{
    app::dock::{DockTab, DOCK_ROW, FIELDS, RAIL, TABS, TAB_H},
    commands::Command,
};

impl Surface<'_> {
    pub(super) fn dock(&self, a: &App) -> Result<()> {
        use crate::locale::text as tr;
        let edge = a.canvas_area().right();
        let rail = a.width - RAIL;
        let height = a.height - FOOT - HEADER;
        self.rect(edge, HEADER, a.width - edge, height, DARK)?;
        for (i, &(tab, name)) in TABS.iter().enumerate() {
            let y = HEADER + i as i32 * TAB_H;
            let active = a.dock.open && a.dock.tab == tab;
            self.rect(
                rail + 1,
                y + 1,
                RAIL - 2,
                TAB_H - 2,
                if active { TEAL_DARK } else { PANEL },
            )?;
            let name = tr(["menu.View", "ui.studio", "ui.colors", "ui.item"][i], name);
            let start = y + (TAB_H - name.chars().count().min(8) as i32 * 7) / 2 + 6;
            for (j, c) in name.to_uppercase().chars().take(8).enumerate() {
                self.small_text(
                    rail + 7,
                    start + j as i32 * 7,
                    if active { WHITE } else { MUTED },
                    &c.to_string(),
                )?;
            }
        }
        if !a.dock.open || rail - edge < 48 {
            return Ok(());
        }
        self.rect(edge, HEADER, 3, height, RIM)?;
        let x = edge + 9;
        let w = rail - x - 6;
        let title = TABS.iter().find(|t| t.0 == a.dock.tab).unwrap().1;
        if let Some((_, name)) = a
            .frame_name
            .as_ref()
            .filter(|_| a.dock.tab == DockTab::Item)
        {
            self.text_input(x, HEADER + 20, w, 1, name)?;
        } else {
            self.text(x, HEADER + 20, TEAL, title)?;
        }
        if a.dock.tab == DockTab::Studio {
            for (row, key) in FIELDS.iter().enumerate() {
                let area = a.studio_field(row);
                self.rect(area.x, area.y, area.width, area.height, PANEL)?;
                let label = tr(
                    ["ui.studio_name", "ui.engineer", "ui.location", "ui.notes"][row],
                    key,
                );
                self.small_text(area.x + 4, area.y + 8, MUTED, &label)?;
                let rows = ((area.height - 11) / crate::text_input::LINE).max(1) as usize;
                if let Some((_, input)) = a.studio_edit.as_ref().filter(|(index, _)| *index == row)
                {
                    self.text_input(area.x + 4, area.y + 20, area.width - 8, rows, input)?;
                } else if row == 3 {
                    let display =
                        crate::text_input::TextInput::new(a.dock.studio[row].clone(), 4096, true);
                    self.text_input(area.x + 4, area.y + 20, area.width - 8, rows, &display)?;
                } else {
                    self.text_fit(
                        area.x + 4,
                        area.y + 20,
                        area.width - 8,
                        WHITE,
                        &a.dock.studio[row],
                    )?;
                }
            }
            self.text_fit(
                x,
                a.studio_field(3).bottom() + 17,
                w,
                MUTED,
                &format!(
                    "{} / {}",
                    a.doc.count(),
                    crate::locale::cable_count(a.doc.cables.len())
                ),
            )?;
        } else {
            for (row, &cmd) in a.dock_actions().iter().enumerate() {
                let active = match cmd {
                    Command::ToggleFrontFocus => a.dock.front_focus,
                    Command::FoldLinks => a.suspended_relations.is_some(),
                    Command::ToggleGrid => a.dock.grid,
                    Command::ToggleLinks => a.show_rear_links,
                    Command::ToggleIds => a.dock.ids,
                    Command::ToggleBridges => a.dock.bridges,
                    Command::ToggleConnectorIcons => a.show_connector_icons,
                    _ => false,
                };
                let y = HEADER + 30 + row as i32 * DOCK_ROW;
                self.rect(
                    x,
                    y,
                    w,
                    DOCK_ROW - 3,
                    if active { TEAL_DARK } else { PANEL },
                )?;
                self.text_fit(
                    x + 4,
                    y + 15,
                    w - 8,
                    if a.available(cmd) { WHITE } else { RIM },
                    &cmd.label(),
                )?;
            }
            if a.dock.tab == DockTab::Item && a.dock_actions().is_empty() {
                self.text_fit(x, HEADER + 48, w, MUTED, "Sélectionner un objet")?;
            }
            if a.dock.tab == DockTab::Colors {
                for (area, color) in a.dock_palette() {
                    self.rect(area.x, area.y, area.width, area.height, color)?;
                }
            }
        }
        Ok(())
    }
}

impl Surface<'_> {
    pub(super) fn folded_links(&self, a: &App) -> Result<()> {
        if !a.show_rear_links || !a.frames.values().any(|f| f.folded) {
            return Ok(());
        }
        #[derive(Ord, PartialOrd, Eq, PartialEq, Copy, Clone)]
        enum Member {
            Frame(u32),
            Unit(UnitId),
        }
        let member = |u| a.folded_owner(u).map_or(Member::Unit(u), Member::Frame);
        let mut groups = BTreeMap::new();
        for (&pair, ids) in &a.rear_links {
            let (left, right) = (member(pair.0), member(pair.1));
            if left == right || matches!((left, right), (Member::Unit(_), Member::Unit(_))) {
                continue;
            }
            let (members, signal) = groups
                .entry((left.min(right), left.max(right)))
                .or_insert_with(|| (std::collections::BTreeSet::<u32>::new(), None));
            members.extend(ids.iter().copied());
            if a.signal.is_some() {
                for id in ids {
                    if let Some(s) = a.rear_cable_signal(pair, &a.doc.cables[id]) {
                        if *signal != Some(ERROR) {
                            *signal = Some(signal_color(s));
                        }
                    }
                }
            }
        }
        let center = |m| match m {
            Member::Frame(id) => {
                let b = a.frame_bounds(&a.frames[&id]).unwrap();
                p(f64::from(b.x + b.width / 2), f64::from(b.y + b.height / 2))
            }
            Member::Unit(id) => {
                let b = &a.layout.blocks[&id];
                a.camera.screen(b.pos + b.size * 0.5)
            }
        };
        for ((left, right), (ids, signal)) in groups {
            let from = center(left);
            let to = center(right);
            let col = signal.unwrap_or(RIM);
            self.line(&[point(from), point(to)], col)?;
            let at = (from + to) * 0.5;
            let label = format!("×{}", ids.len());
            let w = label.chars().count() as i32 * 5 + 6;
            self.rect(at.x as i32 - w / 2, at.y as i32 - 6, w, 12, DARK)?;
            self.small_text(at.x as i32 - w / 2 + 3, at.y as i32 + 3, col, &label)?;
        }
        Ok(())
    }
}
