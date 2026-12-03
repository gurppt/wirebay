use super::{patchbay::BayGraphic, *};
use crate::app::{BayDialog, BayPanel, BayTab, BAY_FIELDS, BAY_MODES, LABEL_COLORS};

impl Surface<'_> {
    pub(super) fn bay_dialog(&self, a: &App, editor: &BayDialog) -> Result<()> {
        let panel = BayPanel::new(a.width, a.height);
        let b = panel.b;
        self.rect(b.x, b.y, b.width, b.height, BG)?;
        self.rim(b, RIM)?;
        self.rect(b.x + 1, b.y + 1, b.width - 2, 23, PANEL)?;
        let caption = if editor.unit.is_some() {
            "WIREBAY / ÉDITER PATCHBAY"
        } else {
            "WIREBAY / NOUVELLE PATCHBAY"
        };
        self.text(b.x + 9, b.y + 17, WHITE, caption)?;
        self.text(b.right() - 15, b.y + 17, MUTED, "×")?;
        self.clip(b)?;
        for (i, label) in ["DÉFINITION", "NORMALISATION", "ÉTIQUETTES"]
            .into_iter()
            .enumerate()
        {
            let area = panel.tabs()[i];
            let active = editor.tab == [BayTab::Definition, BayTab::Normalize, BayTab::Labels][i];
            self.bay_button(area, label, if active { TEAL_DARK } else { PANEL }, WHITE)?;
        }
        let accent = editor.color.map_or_else(
            || editor.unit.map_or(TEAL, |unit| bay_color(a, unit)),
            |i| a.preferences.devices[i],
        );
        if editor.tab == BayTab::Definition {
            for (i, (area, value)) in panel.fields().into_iter().zip(editor.fields()).enumerate() {
                self.text_fit(b.x + 9, area.y + 15, 110, MUTED, BAY_FIELDS[i])?;
                self.bay_field(area, value, editor.field == i && editor.save_name.is_none())?;
            }
            let ox = panel.options()[0].x;
            self.text(ox, b.y + 72, TEAL, "COULEUR DU MODULE")?;
            self.text(b.x + 10, b.y + 201, MUTED, "Connectique  TRS")?;
            for (i, area) in panel.palette().into_iter().enumerate() {
                self.rect(
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    a.preferences.devices[i],
                )?;
                if editor.color == Some(i)
                    || editor.color.is_none() && a.preferences.devices[i] == accent
                {
                    self.rim(area, WHITE)?;
                }
            }
            self.bay_button(
                panel.options()[0],
                if editor.horizontal {
                    "Rear : horizontale"
                } else {
                    "Rear : verticale"
                },
                PANEL,
                WHITE,
            )?;
            let mode = editor.initial.map_or("Indéterminé", |mode| mode.name());
            self.bay_button(
                panel.options()[1],
                &format!("Nouvelles paires : {mode}"),
                PANEL,
                WHITE,
            )?;
        } else {
            let mode_ink = |mode| match mode {
                Some(crate::document::NormalMode::HalfNormal) => TEAL,
                Some(crate::document::NormalMode::Normal) => AMBER,
                Some(crate::document::NormalMode::Thru) => BLUE,
                None => PANEL,
            };
            if editor.tab == BayTab::Labels {
                self.bay_button(
                    panel.area(8, 54, 118, 24),
                    if editor.bottom {
                        "RANGÉE BOTTOM"
                    } else {
                        "RANGÉE TOP"
                    },
                    PANEL,
                    WHITE,
                )?;
            } else {
                self.text(
                    b.x + 9,
                    b.y + 70,
                    MUTED,
                    "Shift : plage   Ctrl : ajouter ou retirer   Ctrl+A : tout sélectionner",
                )?;
            }
            for i in 0..panel.visible_pairs() {
                let pair = editor.offset + i;
                if pair >= editor.pairs() {
                    break;
                }
                let area = panel.pair_cell(i);
                let mode = editor.config.modes.get(pair).copied().flatten();
                let number = format!("{:02}", pair + 1);
                self.small_text(area.x + 5, area.y + 10, MUTED, &number)?;
                let swatch = Viewport {
                    y: area.y + 14,
                    height: 36,
                    ..area
                };
                self.bay_button(
                    swatch,
                    mode.map_or("?", |value| value.abbreviation()),
                    mode_ink(mode),
                    if mode.is_some() { DARK } else { WHITE },
                )?;
                if editor.cursor == pair
                    || editor.tab == BayTab::Normalize && editor.selected.contains(&pair)
                {
                    self.rim(swatch, PICKED)?;
                }
            }
            if editor.tab == BayTab::Normalize {
                let count = editor.selected.len();
                self.text(
                    b.x + 9,
                    b.y + 153,
                    PICKED,
                    &format!("{count} paire(s) sélectionnée(s)  /  {}", editor.address()),
                )?;
                for (i, (area, mode)) in panel.mode_buttons().into_iter().zip(BAY_MODES).enumerate()
                {
                    let shortcuts = ["H", "N", "T", "U"];
                    let label = format!(
                        "{}  {}",
                        shortcuts[i],
                        mode.map_or("Indéterminé", |value| value.name())
                    );
                    self.bay_button(
                        area,
                        &label,
                        mode_ink(mode),
                        if mode.is_some() { DARK } else { WHITE },
                    )?;
                }
            } else {
                let label = a.bay_label(editor);
                self.text(b.x + 9, b.y + 153, PICKED, &editor.address())?;
                for (i, (area, value)) in panel
                    .label_fields()
                    .into_iter()
                    .zip([label.label.as_str(), label.group.as_str()])
                    .enumerate()
                {
                    self.text(
                        b.x + 9,
                        area.y + 15,
                        MUTED,
                        if i == 0 { "Connecteur" } else { "Groupe" },
                    )?;
                    self.bay_field(area, value, editor.field == i && editor.save_name.is_none())?;
                }
                self.bay_button(panel.area(8, 227, 98, 22), "Label auto", PANEL, WHITE)?;
                for (i, color) in LABEL_COLORS.into_iter().enumerate() {
                    let area = panel.area(120 + i as i32 * 31, 227, 26, 22);
                    self.rect(
                        area.x,
                        area.y,
                        area.width,
                        area.height,
                        label_color(a, color),
                    )?;
                    if label.color == color {
                        self.rim(area, WHITE)?;
                    }
                }
            }
        }
        let mut preview = panel.preview();
        if editor.tab == BayTab::Labels {
            preview.y += 32;
            preview.height -= 32;
        }
        if editor.save_name.is_none() {
            self.bay_preview(a, editor, preview, accent)?;
        } else if let Some(name) = &editor.save_name {
            self.text(
                preview.x + 6,
                preview.y + 20,
                TEAL,
                "NOM DU MODÈLE DANS LA BIBLIOTHÈQUE",
            )?;
            self.bay_field(
                Viewport {
                    y: preview.y + 29,
                    height: 24,
                    ..preview
                },
                name,
                true,
            )?;
        }
        let [cancel, save, apply] = panel.footer();
        self.text_fit(
            b.x + 9,
            cancel.y - 7,
            b.width - 18,
            if editor.error.is_empty() {
                MUTED
            } else {
                AMBER
            },
            if editor.error.is_empty() {
                "Ctrl+Tab : onglets    Entrée : appliquer    Échap : fermer"
            } else {
                &editor.error
            },
        )?;
        self.bay_button(cancel, "Annuler", PANEL, WHITE)?;
        if editor.save_name.is_none() {
            self.bay_button(save, "Sauver modèle…", PANEL, WHITE)?;
        }
        self.bay_button(
            apply,
            if editor.save_name.is_some() {
                "Enregistrer"
            } else {
                "Appliquer"
            },
            TEAL_DARK,
            WHITE,
        )?;
        self.clear_clip()
    }

    fn bay_button(&self, area: Viewport, label: &str, fill: u32, text: u32) -> Result<()> {
        self.rect(area.x, area.y, area.width, area.height, fill)?;
        self.text_fit(
            area.x + 7,
            area.y + area.height / 2 + 4,
            area.width - 14,
            text,
            label,
        )
    }

    fn bay_field(&self, area: Viewport, value: &str, active: bool) -> Result<()> {
        self.rect(area.x, area.y, area.width, area.height, DARK)?;
        self.rim(area, if active { ACTIVE } else { RIM })?;
        self.text_fit(area.x + 7, area.y + 15, area.width - 14, WHITE, value)
    }

    fn bay_preview(&self, a: &App, editor: &BayDialog, area: Viewport, accent: u32) -> Result<()> {
        self.text(area.x + 2, area.y - 4, TEAL, "APERÇU REAR")?;
        self.rect(area.x, area.y, area.width, area.height, DARK)?;
        self.rim(area, RIM)?;
        let unit = editor.unit.unwrap_or(UnitId(0));
        let pairs = editor.pairs();
        let mut config = editor.config.clone();
        config.modes.resize(pairs, editor.initial);
        let definition = config.definition();
        let title = format!(
            "{} / {} {}",
            config.alias, config.manufacturer, config.model
        );
        let block = Block::from_definition(
            &definition,
            pairs,
            unit,
            &title,
            p(0., 0.),
            editor.horizontal,
            false,
        );
        let zoom = ((f64::from(area.width - 18) / block.size.x)
            .min(f64::from(area.height - 18) / block.size.y))
        .max(0.01);
        let mut camera = Camera::new(area);
        camera.zoom = zoom;
        camera.origin = p(
            (block.size.x - f64::from(area.width) / zoom) / 2.,
            (block.size.y - f64::from(area.height) / zoom) / 2.,
        );
        self.patchbay_shape(
            a,
            BayGraphic {
                block: &block,
                camera: &camera,
                unit,
                face: View::Rear,
                accent,
                alias: &config.alias,
                title: &title,
                draft: Some(editor),
            },
            &a.doc.cabled_ports(),
        )?;
        let radius = if block.size.x * zoom > 150. && block.pin_pitch(&block.pins[0]) * zoom >= 7. {
            3
        } else {
            1
        };
        for pin in &block.pins {
            let at = point(camera.screen(pin.offset));
            let occupied = a.doc.occupied(&pin.end);
            self.dot(at, radius, accent, occupied)?;
        }
        Ok(())
    }
}
