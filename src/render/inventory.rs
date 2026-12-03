use super::{App, Result, Surface, AMBER, BG, DARK, MUTED, PANEL, RIM, SELECTED, TEAL, WHITE};
use crate::app::{inventory_table, stock_cell, TablePanel, INVENTORY_ACTIONS};
use wirebay::document::inventory::CableSpec;

impl Surface<'_> {
    pub(super) fn inventory_panel(&self, a: &App) -> Result<()> {
        let state = a.inventory.as_ref().unwrap();
        let panel = inventory_table(a.width, a.height);
        let b = panel.bounds;
        let list = panel.list;
        let close = panel.close;
        self.rect(b.x, b.y, b.width, b.height, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, b.height - 2, DARK)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        let title = match (state.individual, state.cover_presets) {
            (true, _) => "CORDONS / INSTALLATION COURANTE",
            (false, true) => "INVENTAIRE / COUVERTURE DES PRESETS",
            (false, false) => "INVENTAIRE / INSTALLATION COURANTE",
        };
        self.text(b.x + 9, b.y + 16, TEAL, title)?;
        if !state.individual {
            for (index, (tab, label)) in crate::app::InventoryPanel::tabs(b)
                .into_iter()
                .zip(["Tous", "Arrière", "Façade"])
                .enumerate()
            {
                self.rect(
                    tab.x,
                    tab.y,
                    tab.width,
                    tab.height,
                    if state.face == index { SELECTED } else { PANEL },
                )?;
                self.text(tab.x + 7, tab.y + 12, WHITE, label)?;
            }
            let totals =
                state
                    .data
                    .rows
                    .values()
                    .fold((0u64, 0u64, 0u64), |(required, owned, buy), q| {
                        (
                            required + u64::from(q.required(state.cover_presets)),
                            owned + u64::from(q.owned),
                            buy + u64::from(q.to_buy(state.cover_presets)),
                        )
                    });
            self.text_fit(
                b.x + 275,
                b.y + 38,
                b.width - 284,
                TEAL,
                &format!(
                    "TOTAL  {} requis  /  {} en stock  /  {} à acheter",
                    totals.0, totals.1, totals.2
                ),
            )?;
            let filter = crate::app::InventoryPanel::filter_button(b);
            self.rect(
                filter.x,
                filter.y,
                filter.width,
                filter.height,
                if state.purchases_only { SELECTED } else { DARK },
            )?;
            self.text(
                filter.x + 5,
                filter.y + 13,
                WHITE,
                if state.purchases_only {
                    "À acheter"
                } else {
                    "Toutes références"
                },
            )?;
        }
        self.rect(close.x, close.y, close.width, close.height, DARK)?;
        self.text(close.x + 13, close.y + 13, WHITE, "Fermer")?;
        self.rect(list.x, list.y, list.width, list.height, BG)?;
        let total = if state.individual {
            a.doc.cables.len()
        } else {
            state.rows().count()
        };
        let draw_row = |index: usize| {
            let y = list.y + index as i32 * TablePanel::ROW;
            if state.offset + index == state.selected {
                self.rect(list.x, y, list.width, TablePanel::ROW, SELECTED)?;
            } else if index.is_multiple_of(2) {
                self.rect(list.x, y, list.width, TablePanel::ROW, DARK)?;
            }
            Ok::<_, Box<dyn std::error::Error>>(y + 15)
        };
        let cell = |y, start, end, color, value: &str| {
            self.text_fit(
                list.x + 5 + start * list.width / 100,
                y,
                (end - start) * list.width / 100 - 8,
                color,
                value,
            )
        };
        if state.individual {
            let columns = [0, 9, 17, 47, 77, 100];
            for (i, label) in ["ID", "FACE", "DÉPART", "ARRIVÉE", "FICHES"]
                .into_iter()
                .enumerate()
            {
                cell(list.y - 7, columns[i], columns[i + 1], MUTED, label)?;
            }
            for (row, (&id, cable)) in a
                .doc
                .cables
                .iter()
                .skip(state.offset)
                .take(panel.rows())
                .enumerate()
            {
                let spec = CableSpec::from(cable);
                let label = spec.label();
                let from = a.doc.cable_address(&cable.a);
                let to = a.doc.cable_address(&cable.b);
                let id = format!("C{id:03}");
                let values = [
                    id.as_str(),
                    if cable.is_front() { "Front" } else { "Rear" },
                    &from,
                    &to,
                    &label,
                ];
                let y = draw_row(row)?;
                for (i, value) in values.into_iter().enumerate() {
                    cell(y, columns[i], columns[i + 1], WHITE, value)?;
                }
            }
        } else {
            let columns = [0, 22, 36, 45, 56, 67, 78, 89, 100];
            let front = if state.cover_presets {
                "FR. MAX"
            } else {
                "FRONT"
            };
            for (i, label) in [
                "FICHES",
                "LONGUEUR",
                "REAR",
                front,
                "REQUIS",
                "EN STOCK",
                "À ACHETER",
                "EXCÉDENT",
            ]
            .into_iter()
            .enumerate()
            {
                cell(list.y - 7, columns[i], columns[i + 1], MUTED, label)?;
            }
            for (row, (spec, q)) in state
                .rows()
                .skip(state.offset)
                .take(panel.rows())
                .enumerate()
            {
                let cover = state.cover_presets;
                let need = q.to_buy(cover);
                let values = [
                    spec.label(),
                    spec.length_mm
                        .map_or_else(|| "À mesurer".into(), wirebay::document::inventory::metres),
                    q.rear.to_string(),
                    (if cover { q.peak_front } else { q.front }).to_string(),
                    q.required(cover).to_string(),
                    q.owned.to_string(),
                    need.to_string(),
                    q.remaining(cover).to_string(),
                ];
                let y = draw_row(row)?;
                let area = stock_cell(list, row);
                let edit = state
                    .stock
                    .as_ref()
                    .filter(|form| !form.new && row + state.offset == state.selected);
                self.rect(area.x, area.y, area.width, area.height, DARK)?;
                self.rim(area, if edit.is_some() { super::ACTIVE } else { RIM })?;
                let count =
                    edit.map_or_else(|| q.owned.to_string(), |form| format!("{}_", form.quantity));
                for (i, value) in values.iter().enumerate() {
                    let color = if i == 6 && need > 0 {
                        AMBER
                    } else if i == 1 && spec.length_mm.is_none() {
                        MUTED
                    } else {
                        WHITE
                    };
                    cell(
                        y,
                        columns[i],
                        columns[i + 1],
                        color,
                        if i == 5 { &count } else { value },
                    )?;
                }
            }
        }
        let stock = state.stock.as_ref();
        let notice = if !state.notice.is_empty() {
            state.notice.clone()
        } else if stock.is_some_and(|form| form.new) {
            "Choisir les fiches / Tab change de champ / longueur facultative".into()
        } else if stock.is_some() {
            "Entrée : valider   Tab : cellule suivante   Échap : annuler".into()
        } else if state.individual {
            a.doc.cables.iter().nth(state.selected).map_or_else(
                || "Aucun cordon dans l’installation".into(),
                |(&id, cable)| {
                    format!(
                        "{} / {}{}",
                        a.doc.physical_cable_length(id).map_or_else(
                            || "Longueur à mesurer".into(),
                            wirebay::document::inventory::metres
                        ),
                        a.cable_label(id),
                        cable
                            .insert_y
                            .as_ref()
                            .map_or_else(String::new, |y| format!(
                                " / Return {}",
                                a.doc.cable_address(&y.return_end)
                            )),
                    )
                },
            )
        } else if state.face != 0 {
            "Filtre par face / Stock et achats calculés sur l’ensemble de l’installation".into()
        } else if state.cover_presets && state.data.unavailable_presets > 0 {
            format!("Pic Front par référence, presets exclusifs / {} preset(s) indisponible(s) écarté(s)", state.data.unavailable_presets)
        } else if state.cover_presets {
            "Rear + pic Front par référence / Les presets sont exclusifs".into()
        } else {
            format!("{total} références / Le stock inclut les câbles installés")
        };
        cell(
            b.bottom() - 69,
            0,
            100,
            if state.notice.is_empty() {
                MUTED
            } else {
                AMBER
            },
            &notice,
        )?;
        if let Some(form) = stock.filter(|form| form.new) {
            let fields = form.fields(&panel);
            for (i, text) in [
                format!("Longueur mm  {}", form.length),
                format!("Possédé  {}", form.quantity),
                format!("Voies  {}", form.lanes),
            ]
            .into_iter()
            .enumerate()
            {
                if (i == 0 && !form.new) || (i == 2 && !form.has_capacity()) {
                    continue;
                }
                let area = fields[i];
                let enabled = form.field == i;
                self.rect(
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    if enabled { SELECTED } else { PANEL },
                )?;
                let cursor = if enabled { "_" } else { "" };
                self.text_fit(
                    area.x + 5,
                    area.y + 15,
                    area.width - 10,
                    WHITE,
                    &format!("{text}{cursor}"),
                )?;
            }
        }
        let form_labels = stock.map(|form| form.actions());
        for (index, (area, mut label)) in
            panel.actions.into_iter().zip(INVENTORY_ACTIONS).enumerate()
        {
            if let Some(form) = stock {
                if index != 4 && (!form.new || form_labels.as_ref().unwrap()[index].is_empty()) {
                    continue;
                }
                label = &form_labels.as_ref().unwrap()[index];
            } else if index == 3 && state.individual {
                label = "Références";
            }
            if index == 0 && state.cover_presets {
                label = "Presets inclus";
            }
            if index == 4 && state.individual && stock.is_none() {
                label = "Exporter le câblage";
            }
            let enabled = !state.individual || index > 2;
            self.rect(area.x, area.y, area.width, area.height, PANEL)?;
            self.text_fit(
                area.x + 6,
                area.y + 15,
                area.width - 12,
                if enabled { WHITE } else { RIM },
                label,
            )?;
        }
        Ok(())
    }
}
