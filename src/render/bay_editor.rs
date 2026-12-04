use super::{patchbay::BayGraphic, *};
use crate::app::{BayDialog, BayPanel, BayTab, BAY_FIELDS, LABEL_COLORS};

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
            let ink = if i == 1 && !editor.config.wiring.switched() {
                MUTED
            } else {
                WHITE
            };
            self.bay_button(area, label, if active { TEAL_DARK } else { PANEL }, ink)?;
        }
        let accent = editor.color.map_or_else(
            || editor.unit.map_or(TEAL, |unit| bay_color(a, unit)),
            |i| a.preferences.devices[i],
        );
        if editor.tab == BayTab::Definition {
            for (i, (area, value)) in panel.fields().into_iter().zip(editor.fields()).enumerate() {
                self.text_fit(b.x + 9, area.y + 15, 110, MUTED, BAY_FIELDS[i])?;
                let active = editor.field == i && editor.save_name.is_none();
                self.bay_field(area, value, active, editor.text.as_ref().filter(|_| active))?;
            }
            let ox = panel.options()[0].x;
            self.text(ox, b.y + 72, TEAL, "COULEUR DU MODULE")?;
            self.bay_button(
                panel.area(8, 185, 302, 22),
                match editor.config.wiring {
                    crate::instance::BayWiring::XlrFeedthrough => {
                        "XLR / Front F · Rear M / une rangée"
                    }
                    crate::instance::BayWiring::Px2000 => "Connectique TS / deux rangées",
                    _ => "Connectique TRS / deux rangées",
                },
                if editor.unit.is_none() { PANEL } else { DARK },
                WHITE,
            )?;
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
            if editor.config.wiring.switched() {
                let mode = editor.initial.map_or("Indéterminé", |mode| mode.name());
                self.bay_button(
                    panel.options()[1],
                    &format!("Nouvelles paires : {mode}"),
                    PANEL,
                    WHITE,
                )?;
            }
        } else {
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
                    super::patchbay::mode_ink(mode),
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
                for (area, (key, mode)) in panel.mode_buttons().into_iter().zip(editor.modes()) {
                    let label = format!(
                        "{}  {}",
                        char::from(key).to_ascii_uppercase(),
                        mode.map_or("Indéterminé", |value| value.name())
                    );
                    self.bay_button(
                        area,
                        &label,
                        super::patchbay::mode_ink(mode),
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
                    let active = editor.field == i && editor.save_name.is_none();
                    self.bay_field(area, value, active, editor.text.as_ref().filter(|_| active))?;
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
                editor.text.as_ref(),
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

    fn bay_field(
        &self,
        area: Viewport,
        value: &str,
        active: bool,
        edit: Option<&crate::text_input::TextInput>,
    ) -> Result<()> {
        self.rect(area.x, area.y, area.width, area.height, DARK)?;
        self.rim(area, if active { ACTIVE } else { RIM })?;
        if let Some(edit) = edit {
            self.text_input(area.x + 7, area.y + 15, area.width - 14, 1, edit)
        } else {
            self.text_fit(area.x + 7, area.y + 15, area.width - 14, WHITE, value)
        }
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
