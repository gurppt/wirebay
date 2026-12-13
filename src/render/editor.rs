use super::*;
use crate::{
    document::Role,
    editor::{Editor, EditorTab, BUTTON_H, CONNECTORS, LIST_Y, PORT_ROW_H, ROW_H},
};

impl Surface<'_> {
    pub(super) fn catalog(&self, a: &App, cat: &crate::catalog::Catalog) -> Result<()> {
        let split = crate::catalog::catalog_split(a.width);
        let bottom = a.height - 70;
        self.rect(0, 0, a.width, a.height, BG)?;
        self.rect(0, 0, a.width, 38, DARK)?;
        self.text(12, 24, TEAL, "BIBLIOTHEQUE HARDWARE")?;
        self.text(
            a.width - 180,
            24,
            MUTED,
            &format!("{} MODELES", cat.visible.len()),
        )?;
        self.rect(a.width - 100, 7, 90, 24, PANEL)?;
        self.text(a.width - 92, 23, WHITE, "Fermer / Esc")?;
        self.rect(12, 52, split - 24, 28, DARK)?;
        if cat.query.value.is_empty() && !cat.searching {
            self.text_fit(22, 71, split - 170, MUTED, "/ Nom, fabricant…")?;
        } else {
            self.text_input(22, 71, split - 170, 1, &cat.query)?;
        }
        self.rect(split - 140, 52, 128, 28, PANEL)?;
        self.text_fit(
            split - 131,
            71,
            112,
            TEAL,
            &format!("{}  >", cat.category_name()),
        )?;
        self.rect(12, 86, split - 24, 24, PANEL)?;
        self.text(22, 102, WHITE, "MODELE")?;
        self.text(split - 135, 102, WHITE, "SOURCE")?;
        if cat.visible.is_empty() {
            self.text(12, LIST_Y + 14, MUTED, "Aucun modèle correspondant")?;
        }
        for (i, entry) in cat
            .visible
            .iter()
            .map(|&i| &cat.entries[i])
            .skip(cat.offset)
            .take(((bottom - LIST_Y) / ROW_H).max(1) as usize)
            .enumerate()
        {
            let absolute = cat.offset + i;
            let y = LIST_Y + i as i32 * ROW_H;
            if cat.selected == Some(absolute) {
                self.rect(6, y, split - 18, ROW_H, SELECTED)?;
            }
            self.text(
                12,
                y + 14,
                if cat.selected == Some(absolute) {
                    WHITE
                } else {
                    MUTED
                },
                &entry.definition.name,
            )?;
            self.text(
                split - 135,
                y + 14,
                MUTED,
                if entry.local {
                    "LOCAL"
                } else if entry.key.starts_with("generic-") {
                    "GÉNÉRIQUE"
                } else {
                    "EMBARQUE"
                },
            )?;
        }
        self.rect(split, 38, a.width - split, bottom - 38, PANEL)?;
        self.text(split + 16, 68, TEAL, "DETAIL DU MODELE")?;
        if let Some(entry) = cat.entry() {
            let def = &entry.definition;
            self.text(split + 16, 98, AMBER, &def.name)?;
            self.text(
                split + 16,
                122,
                MUTED,
                if entry.local {
                    "Modele local / reutilisable"
                } else {
                    "Modele embarque / reutilisable"
                },
            )?;
            let inputs = def.sockets.iter().filter(|s| s.role == Role::Input).count();
            let outputs = def.sockets.len() - inputs;
            if let Some(bay) = &entry.bay {
                self.text_fit(
                    split + 16,
                    150,
                    a.width - split - 32,
                    MUTED,
                    &format!("Patchbay TRS / {} paires", bay.config.modes.len()),
                )?;
                self.text_fit(
                    split + 16,
                    170,
                    a.width - split - 32,
                    MUTED,
                    &bay.config.manufacturer,
                )?;
            } else {
                self.text(
                    split + 16,
                    150,
                    MUTED,
                    &format!("Entrees                 {inputs}"),
                )?;
                self.text(
                    split + 16,
                    170,
                    MUTED,
                    &format!("Sorties                 {outputs}"),
                )?;
            }
            self.text(split + 16, 202, TEAL, "APERCU")?;
            self.rect(split + 16, 214, a.width - split - 32, 104, DARK)?;
            let cx = (split + a.width) / 2;
            self.rect(cx - 78, 244, 156, 44, PANEL)?;
            self.text(cx - 68, 270, WHITE, &def.name)?;
            let shown = inputs.min(6) as i32;
            for n in 0..shown {
                self.rect(cx - 81, 247 + n * 6, 6, 3, TEAL)?;
            }
            let shown = outputs.min(6) as i32;
            for n in 0..shown {
                self.rect(cx + 75, 247 + n * 6, 6, 3, AMBER)?;
            }
            self.text(
                split + 16,
                340,
                MUTED,
                &format!("{} chemins internes", def.relations.len()),
            )?;
        } else {
            self.text(split + 16, 98, MUTED, "Choisir un modele a gauche")?;
        }
        self.rect(12, bottom, 118, 28, PANEL)?;
        self.text(34, bottom + 19, WHITE, "NOUVEAU")?;
        self.rect(136, bottom, 118, 28, PANEL)?;
        self.text(162, bottom + 19, WHITE, "EDITER")?;
        self.rect(a.width - 210, bottom, 198, 28, TEAL_DARK)?;
        self.text(a.width - 194, bottom + 19, TEAL, "+ PLACER DANS LE STUDIO")?;
        self.rect(0, a.height - FOOT, a.width, FOOT, DARK)?;
        self.text_fit(12, a.height - 9, a.width - 24, MUTED, &cat.notice)
    }
    pub(super) fn model_editor(&self, a: &App, ed: &Editor) -> Result<()> {
        let (w, h) = (a.width, a.height);
        let menu = w - 220;
        self.rect(0, 0, w, h, BG)?;
        self.rect(0, 0, w, 38, DARK)?;
        self.text(12, 24, TEAL, "MODELE HARDWARE")?;
        self.text(
            160,
            24,
            WHITE,
            &format!(
                "{}  /  Brouillon",
                ed.target.map_or("Bibliotheque", |u| a.doc.alias(u))
            ),
        )?;
        self.rect(w - 100, 7, 90, 24, PANEL)?;
        self.text(w - 92, 23, WHITE, "Fermer / Esc")?;
        for (i, (tab, label)) in [
            (EditorTab::Definition, "01 DEFINITION"),
            (EditorTab::Connectors, "02 CONNECTIQUE"),
            (EditorTab::Routing, "03 ROUTAGE INTERNE"),
        ]
        .iter()
        .enumerate()
        {
            let x = 12 + i as i32 * ((w - 24) / 3);
            let width = (w - 30) / 3;
            self.rect(
                x,
                44,
                width,
                28,
                if ed.tab == *tab { TEAL_DARK } else { PANEL },
            )?;
            self.text(x + 18, 63, if ed.tab == *tab { TEAL } else { MUTED }, label)?;
        }
        if ed.tab == EditorTab::Definition {
            self.text(20, 104, TEAL, "IDENTITE DU MODELE")?;
            self.text(20, 136, MUTED, "MODELE")?;
            self.rect(118, 116, w - 138, 28, DARK)?;
            self.text(130, 136, WHITE, &ed.draft.name)?;
            self.text(20, 174, MUTED, "CLE LOCALE")?;
            self.rect(118, 154, w - 138, 28, DARK)?;
            self.text(
                130,
                174,
                WHITE,
                if ed.library_key.is_empty() {
                    "Non enregistre"
                } else {
                    &ed.library_key
                },
            )?;
            self.text(20, 220, TEAL, "RESUME")?;
            let inputs = ed
                .draft
                .sockets
                .iter()
                .filter(|s| s.role == Role::Input)
                .count();
            self.text(
                20,
                248,
                WHITE,
                &format!(
                    "{} ENTREES     {} SORTIES     {} CHEMINS INTERNES",
                    inputs,
                    ed.draft.sockets.len() - inputs,
                    ed.draft.relations.len()
                ),
            )?;
            self.hardware_actions(a, ed)?;
            return Ok(());
        }
        if let Some(r) = &ed.relations {
            use crate::relations::RelationPage;
            let subtitle = match r.page {
                RelationPage::List => "CHEMINS DECLARES",
                RelationPage::Source => "CHOISIR UNE ENTREE",
                RelationPage::Destination => "CHOISIR UNE SORTIE",
            };
            self.text(12, 96, TEAL, subtitle)?;
            if r.page == RelationPage::List {
                for (i, link) in ed
                    .draft
                    .relations
                    .iter()
                    .enumerate()
                    .skip(r.scroll)
                    .take(Editor::rows(h))
                {
                    let label = |id: &str| {
                        ed.draft
                            .sockets
                            .iter()
                            .find(|p| p.id == id)
                            .unwrap()
                            .label
                            .as_str()
                    };
                    self.text(
                        12,
                        LIST_Y + (i - r.scroll) as i32 * ROW_H + 14,
                        if r.selected == Some(i) { PICKED } else { WHITE },
                        &format!(
                            "{}  >  {}    /    {}{}",
                            label(&link.from),
                            label(&link.to),
                            link.behavior.label(),
                            if link.behavior == crate::relations::Behavior::Switch {
                                if link.enabled {
                                    "  [ON]"
                                } else {
                                    "  [OFF]"
                                }
                            } else {
                                ""
                            }
                        ),
                    )?;
                }
                if ed.draft.relations.is_empty() {
                    self.text(12, LIST_Y + 14, MUTED, "Aucun chemin interne declare")?;
                }
            } else {
                for (i, s) in r
                    .choices(&ed.draft)
                    .skip(r.scroll)
                    .take(Editor::rows(h))
                    .enumerate()
                {
                    self.text(
                        12,
                        LIST_Y + i as i32 * ROW_H + 14,
                        WHITE,
                        &format!("{}   /   {}", s.label, s.group),
                    )?;
                }
            }
            if r.page == RelationPage::List {
                self.hardware_preview(a, ed)?;
            }
            self.rect(menu, 82, 220, h - 156, PANEL)?;
            for (i, label) in [
                "Choisir le depart",
                "Choisir l'arrivee",
                r.behavior.label(),
                "Ajouter le chemin",
                "Supprimer le chemin",
                "Éditer la condition…",
                if r.enabled {
                    "Route commutable : ON"
                } else {
                    "Route commutable : OFF"
                },
                "Modifier le chemin choisi",
                "Générer les routes principales",
            ]
            .iter()
            .enumerate()
            {
                let y = LIST_Y + i as i32 * BUTTON_H;
                self.rect(menu + 6, y, 208, BUTTON_H - 3, DARK)?;
                self.text(menu + 12, y + 16, WHITE, label)?;
            }
            self.text_fit(
                12,
                h - 82,
                w - 24,
                TEAL,
                &format!(
                    "Départ  {}    Arrivée  {}",
                    r.from.as_deref().unwrap_or("?"),
                    r.to.as_deref().unwrap_or("?")
                ),
            )?;
            self.hardware_actions(a, ed)?;
            return Ok(());
        }
        let preview = crate::editor::preview_bounds(w, h);
        let table = preview.x - 10;
        self.rect(12, 82, table - 12, 25, PANEL)?;
        self.text(20, 99, WHITE, "ID")?;
        self.text(72, 99, WHITE, "LABEL")?;
        self.text(table * 44 / 100, 99, WHITE, "DIRECTION")?;
        self.text(table * 57 / 100, 99, WHITE, "CONNECTEUR")?;
        self.text(table * 76 / 100, 99, WHITE, "GROUPE")?;
        for (i, sock) in ed
            .draft
            .sockets
            .iter()
            .enumerate()
            .skip(ed.scroll)
            .take(Editor::port_rows(h))
        {
            let y = LIST_Y + (i - ed.scroll) as i32 * PORT_ROW_H;
            let baseline = y + PORT_ROW_H / 2 + 4;
            let col = if ed.selected.contains(&i) {
                AMBER
            } else {
                WHITE
            };
            if ed.selected.contains(&i) {
                self.rect(12, y, table - 12, PORT_ROW_H, SELECTED)?;
            }
            self.text(20, baseline, MUTED, &format!("{:02}", i + 1))?;
            self.text_fit(72, baseline, table * 44 / 100 - 80, col, &sock.label)?;
            self.text(
                table * 44 / 100,
                baseline,
                col,
                if sock.role == Role::Input {
                    "IN"
                } else {
                    "OUT"
                },
            )?;
            let connector_x = table * 57 / 100;
            if let Some(frame) = super::bitmap::connector_frame(sock.connector_kind(), false) {
                self.draw_connector(
                    Point {
                        x: (connector_x + CONNECTOR_SIZE / 2) as i16,
                        y: (y + PORT_ROW_H / 2) as i16,
                    },
                    frame,
                    self.window_viewport(),
                )?;
            }
            self.text(
                connector_x + CONNECTOR_SIZE + 4,
                baseline,
                col,
                sock.connector_kind().short(),
            )?;
            self.text_fit(
                table * 76 / 100,
                baseline,
                table * 24 / 100 - 4,
                MUTED,
                &sock.group,
            )?;
        }
        self.hardware_preview(a, ed)?;
        let controls_y = h - 100;
        let series = [
            "Nom de serie",
            "Nombre de prises",
            "Role",
            "Connecteur",
            "+ Ajouter au modele",
            "Retour au modele",
        ];
        let actions: &[&str] = if ed.port_tools {
            &crate::editor_ports::PORT_ACTIONS
        } else if ed.series_tools {
            &series
        } else {
            &[
                "+ PORT",
                "+ SERIE",
                "EDITER SELECTION",
                "SUPPRIMER",
                "MONTER",
                "DESCENDRE",
            ]
        };
        for (i, label) in actions.iter().enumerate() {
            let bw = (w - 30) / actions.len() as i32;
            let x = 12 + i as i32 * (bw + 1);
            let y = controls_y;
            let value = match (ed.series_tools, i) {
                (true, 0) => format!("Nom : {}", ed.series),
                (true, 1) => format!("Nombre : {}", ed.count),
                (true, 2) => format!(
                    "Role : {}",
                    if ed.role == Role::Input { "IN" } else { "OUT" }
                ),
                (true, 3) => format!("Connecteur : {}", CONNECTORS[ed.connector]),
                _ => label.to_string(),
            };
            let primary = ed.series_tools && i == 4;
            self.rect(x, y, bw, 26, if primary { TEAL_DARK } else { DARK })?;
            self.text(x + 8, y + 18, if primary { TEAL } else { WHITE }, &value)?;
        }
        if ed.field.is_some() {
            self.rect(18, h - 140, w - 36, 26, DARK)?;
            self.text_input(28, h - 122, w - 56, 1, &ed.input)?;
        }
        self.hardware_actions(a, ed)
    }

    fn hardware_actions(&self, a: &App, ed: &Editor) -> Result<()> {
        for (index, label) in crate::editor::MODEL_ACTIONS.iter().enumerate() {
            let b = crate::editor::model_button(a.width, a.height, index);
            self.rect(
                b.x,
                b.y,
                b.width,
                b.height,
                if index >= 3 { TEAL_DARK } else { PANEL },
            )?;
            self.text_fit(
                b.x + 8,
                b.y + 18,
                b.width - 16,
                if index == 3 && ed.target.is_none() {
                    MUTED
                } else {
                    WHITE
                },
                label,
            )?;
        }
        if ed.field.is_some() && ed.tab != EditorTab::Connectors {
            self.rect(18, a.height - 111, a.width - 36, 24, DARK)?;
            self.text_input(28, a.height - 94, a.width - 56, 1, &ed.input)?;
        }
        self.rect(0, a.height - FOOT, a.width, FOOT, DARK)?;
        self.text_fit(
            12,
            a.height - 9,
            a.width - 24,
            if ed.dirty() { AMBER } else { MUTED },
            &ed.notice,
        )
    }
    fn hardware_preview(&self, a: &App, ed: &Editor) -> Result<()> {
        let (block, camera) = a.editor_preview(ed);
        let area = camera.viewport;
        if area.width < 80 || area.height < 60 {
            return Ok(());
        }
        self.rect(area.x, area.y, area.width, area.height, DARK)?;
        self.rim(area, RIM)?;
        self.text_fit(
            area.x + 8,
            area.y + 17,
            area.width - 16,
            TEAL,
            if ed.relations.is_some() {
                "Glisser une entrée vers une sortie"
            } else {
                "APERÇU REAR"
            },
        )?;
        self.clip(area)?;
        let accent = ed.color.map_or_else(
            || ed.target.map_or(TEAL, |unit| device_color(a, unit)),
            |index| a.device_palette()[index],
        );
        for (index, &color) in a
            .device_palette()
            .iter()
            .enumerate()
            .filter(|_| ed.relations.is_none())
        {
            let at = crate::editor::preview_swatch(area, index);
            self.rect(at.x, at.y, at.width, at.height, color)?;
            if ed.color == Some(index) || ed.color.is_none() && color == accent {
                self.rim(at, WHITE)?;
            }
        }
        let title = ed
            .target
            .map_or(ed.draft.name.as_str(), |unit| a.doc.name(unit));
        self.hardware_shape(super::hardware::HardwareTile {
            block: &block,
            camera: &camera,
            title,
            alias: &ed.library_key,
            accent,
            selected: false,
        })?;
        if let Some(routes) = &ed.relations {
            let anchors: BTreeMap<_, _> = block
                .pins
                .iter()
                .map(|pin| {
                    (
                        pin.end.socket.as_str(),
                        (camera.screen(pin.offset), pin.direction),
                    )
                })
                .collect();
            for (index, route) in ed.draft.relations.iter().enumerate() {
                if let Some((&(from, source_direction), &(to, destination_direction))) = anchors
                    .get(route.from.as_str())
                    .zip(anchors.get(route.to.as_str()))
                {
                    let points =
                        crate::app::cord_curve(from, source_direction, to, destination_direction);
                    let ink = if routes.selected == Some(index) {
                        PICKED
                    } else if !route.enabled {
                        RIM
                    } else if route.behavior == crate::relations::Behavior::Control {
                        VIOLET
                    } else {
                        TEAL
                    };
                    self.canvas_cord(
                        points,
                        &camera,
                        ink,
                        routes.selected == Some(index),
                        [true, true],
                        a.preferences.cable_thickness,
                    )?;
                }
            }
        }
        for pin in &block.pins {
            let at = camera.screen(pin.offset);
            let Some((index, port)) = ed
                .draft
                .sockets
                .iter()
                .enumerate()
                .find(|(_, socket)| socket.id == pin.end.socket)
            else {
                continue;
            };
            let room = (block.pin_pitch(pin) * camera.zoom) as i32;
            let selected = ed.relations.as_ref().map_or_else(
                || ed.selected.contains(&index),
                |routes| {
                    routes.from.as_deref() == Some(&port.id)
                        || routes.to.as_deref() == Some(&port.id)
                },
            );
            let color = if selected { PICKED } else { MUTED };
            if let Some(frame) = connector_icon_fits(a.show_connector_icons, f64::from(room))
                .then(|| super::bitmap::connector_frame(port.connector_kind(), selected))
                .flatten()
            {
                self.draw_connector(point(at), frame, area)?;
            } else {
                self.dot(point(at), 2, color, selected)?;
            }
            if selected {
                self.dot(point(at), 7, PICKED, false)?;
            }
            if room >= 13 && block.size.y * camera.zoom > 42. {
                let y = at.y as i32 - 9;
                let label = if port.label.chars().count() as i32 * i32::from(SMALL_CELL) + 2 <= room
                {
                    port.label.clone()
                } else {
                    format!("{:02}", pin.slot + 1)
                };
                let x = at.x as i32 - label.chars().count() as i32 * i32::from(SMALL_CELL) / 2;
                self.small_text(x, y, color, &label)?;
            }
        }
        self.clear_clip()
    }
}
