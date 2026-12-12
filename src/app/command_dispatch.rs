use super::{App, Menu, Selection, SplitAxis, View};
use crate::{
    commands::{menu_entries, Chord, Command, ENTER, ESC, F10},
    layout::{Viewport, MENU_BAR, P},
};

const MENUS: [Menu; 7] = [
    Menu::File,
    Menu::Edit,
    Menu::Module,
    Menu::Cable,
    Menu::View,
    Menu::Simulation,
    Menu::Inventory,
];
pub(crate) const MENU_ROW: i32 = 19;
pub(crate) const MENU_PADDING: i32 = 3;

impl App {
    pub fn load_shortcuts(&mut self) {
        let Some(path) = crate::commands::Keymap::config_path() else {
            return;
        };
        match crate::commands::Keymap::load(&path) {
            Ok(map) => self.keymap = map,
            Err(error) => {
                self.status = format!("Raccourcis par defaut / {error}");
                self.keymap_error = Some(error);
            }
        }
    }

    pub fn menu_bounds(&self, menu: Menu) -> Viewport {
        let width = self.width.clamp(1, 320);
        Viewport {
            x: self.menu_x(menu).min(self.width - width).max(0),
            y: MENU_BAR,
            width,
            height: menu_entries(menu).len() as i32 * MENU_ROW + MENU_PADDING * 2,
        }
    }

    pub(super) fn menu_at(&self, menu: Menu, at: P) -> Option<usize> {
        let bounds = self.menu_bounds(menu);
        let y = at.y as i32 - bounds.y - MENU_PADDING;
        (bounds.contains(at) && y >= 0 && at.y < f64::from(bounds.bottom() - MENU_PADDING))
            .then_some((y / MENU_ROW) as usize)
    }

    pub(crate) fn cable_menu_actions(&self) -> impl Iterator<Item = Command> + '_ {
        super::CABLE_ACTIONS
            .into_iter()
            .filter(|&command| self.available(command))
    }

    pub fn available(&self, command: Command) -> bool {
        use Command::*;
        if self.drag.is_some() {
            return false;
        }
        let device = matches!(self.sel, Selection::Unit(unit) if !self.doc.is_bay(unit) && self.doc.instrument(unit).is_none() && self.view == View::Rear);
        match command {
            CreateFrame => match &self.sel {
                Selection::None => true,
                Selection::Unit(unit) => self.frame_for(*unit).is_none(),
                Selection::Units(ids) => ids.iter().all(|&unit| self.frame_for(unit).is_none()),
                _ => false,
            },
            AlignLeft | AlignRight | AlignCenter | DistributeX | DistributeY => {
                if self.view != View::Rear {
                    return false;
                }
                let ids = match &self.sel {
                    Selection::Units(ids) => ids,
                    Selection::Frame(id) => match self.frames.get(id) {
                        Some(frame) => &frame.members,
                        None => return false,
                    },
                    _ => return false,
                };
                ids.len() >= 2
                    && ids
                        .iter()
                        .all(|&u| !self.move_locked(u) && self.rack_for(u).is_none())
            }
            FoldFrame | RenameFrame | LockFrame | ColorFrame | DissolveFrame | AddFrameMembers
            | RemoveFrameMembers => self
                .frame_target
                .and_then(|id| self.frames.get(&id))
                .is_some_and(|frame| {
                    if self.view == View::Front && frame.rack.is_none() {
                        return false;
                    }
                    let members = self.selected_units();
                    match command {
                        AddFrameMembers => {
                            !frame.locked
                                && !members.is_empty()
                                && members.iter().all(|u| {
                                    frame.members.contains(u) || self.frame_for(*u).is_none()
                                })
                                && !members.is_subset(&frame.members)
                        }
                        RemoveFrameMembers => !frame.locked && !members.is_disjoint(&frame.members),
                        _ => true,
                    }
                }),
            Undo => self.history.can_step(false),
            Redo => self.history.can_step(true),
            Delete => matches!(
                self.sel,
                Selection::Unit(_)
                    | Selection::Units(_)
                    | Selection::Frame(_)
                    | Selection::Cable(_)
                    | Selection::Group(_)
            ),
            AssembleMultipair => {
                self.view == View::Rear
                    && matches!(&self.sel,Selection::Group(ids) if ids.len()>=2)
                    && self.selected_multipair().is_none()
            }
            EditMultipair | DissolveMultipair => {
                self.view == View::Rear && self.selected_multipair().is_some()
            }
            CableAutoColor | CableColor1 | CableColor2 | CableColor3 | CableColor4 => false,
            CableProps => {
                matches!(self.sel, Selection::Cable(_) | Selection::Group(_))
            }
            GoCableSource | GoCableDestination => self.selected_ids().len() == 1,
            FoldLinks => true,
            AddCableGuide | RemoveCableGuide | ResetCableDrawing => {
                self.view == View::Rear
                    && matches!(self.sel, Selection::Cable(id) if self.detailed_route(id).is_some_and(|key| match command {
                        AddCableGuide | ResetCableDrawing => true,
                        RemoveCableGuide => self.cable_cursor.is_some_and(|at| self.guide_hit(key, at).is_some()),
                        _ => false,
                    }))
            }
            EditRouting => device,
            Duplicate => self.view == View::Rear && matches!(self.sel, Selection::Unit(_)),
            SaveModel => {
                device || matches!(self.sel, Selection::Unit(unit) if self.doc.is_bay(unit))
            }
            EditPatchLabel => self.label_port().is_some(),
            ExportStikbay => self.doc.units().any(|unit| self.doc.is_bay(unit)),
            ExportSingleStikbay => {
                matches!(self.sel, Selection::Unit(unit) if self.doc.is_bay(unit))
            }
            RenameModule => {
                matches!(self.sel, Selection::Unit(unit) if self.doc.instrument(unit).is_none())
            }
            EditModule => {
                !matches!(self.sel, Selection::Unit(unit) if self.doc.instrument(unit).is_some())
            }
            CycleColor => {
                self.view == View::Rear
                    && matches!(self.sel, Selection::Unit(_) | Selection::Units(_))
            }
            MatrixDenser | MatrixLarger | MatrixFit => self.matrix.is_some(),
            Rotate => {
                self.view == View::Rear
                    && matches!(self.sel, Selection::Unit(unit) if self.rack_for(unit).is_none())
            }
            InsertY | DistributionY | UnknownDistributionY => {
                self.view == View::Rear && self.matrix.is_none()
            }
            ToggleLinks => self.view == View::Rear,
            ConnectTo => {
                (self.matrix.is_some()
                    || matches!(self.sel, Selection::Ports(_))
                    || self.connection_source().is_some())
                    && self.y_draft.is_none()
            }
            CommitRange => self.range_start.is_some() && !self.range_targets.is_empty(),
            RangePolicy => self.matrix.is_some() || matches!(self.sel, Selection::Ports(_)),
            ToggleSignalSource => self.signal_candidate().is_some(),
            ToggleSignal => self.signal.is_some() || !self.signal_sources.is_empty(),
            AnimateSignal => cfg!(unix),
            ClearSignalSources => !self.signal_sources.is_empty(),
            _ => true,
        }
    }

    pub(super) fn menu_action(&mut self, menu: Menu, index: usize) {
        if menu == Menu::Simulation && index == 0 {
            self.execute(Command::AddSignalSource);
            return;
        }
        self.menu = None;
        if let Some(command) = menu_entries(menu).get(index) {
            self.execute(*command);
        }
    }

    pub(crate) fn execute(&mut self, command: Command) {
        use Command::*;
        if !self.available(command) {
            return;
        }
        match command {
            Catalog => self.open_catalog(),
            Updates => self.open_updates(),
            About => {
                self.hover = None;
                self.about = Some(super::About::load());
            }
            NewProject => self.new_project(),
            OpenProject => self.open_file_dialog(),
            SaveProject => self.save_file(),
            SaveProjectAs => self.save_file_as(),
            Quit => self.request_quit(),
            NewPatchbay => self.open_bay_dialog(None),
            Shortcuts => self.open_shortcuts(),
            Preferences => self.open_preferences(),
            Undo => self.undo(false),
            Redo => self.undo(true),
            Delete => self.delete(),
            NewModule => {
                self.editor = Some(crate::editor::Editor::new(
                    None,
                    String::new(),
                    crate::document::Definition::new("Nouveau modele"),
                ))
            }
            EditModule => self.open_editor(),
            EditRouting => {
                self.open_editor();
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Routing;
                    editor.relations = Some(Default::default());
                }
            }
            RenameModule => {
                let Selection::Unit(unit) = self.sel else {
                    return;
                };
                if self.doc.is_bay(unit) {
                    self.open_bay_dialog(Some(unit));
                    return;
                }
                self.open_editor();
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Definition;
                    editor.start(crate::editor::Field::RenameInstance);
                    editor.input = self.doc.name(unit).into();
                    editor.notice = "Nom de l'instance, puis Entree pour valider".into();
                }
            }
            Duplicate => self.duplicate_selected_unit(),
            SaveModel => {
                self.open_editor();
                if self.bay_dialog.is_some() {
                    self.bay_model_prompt();
                }
                if let Some(editor) = &mut self.editor {
                    editor.tab = crate::editor::EditorTab::Definition;
                    editor.start(crate::editor::Field::LibraryKey);
                }
            }
            ModuleMenu => self.toggle_menu(Menu::Module),
            CycleColor => self.cycle_module_color(),
            AddCableGuide | RemoveCableGuide | ResetCableDrawing => self.edit_route_action(command),
            FoldLinks => {
                if let Some(mut all) = self.suspended_relations.take() {
                    all.append(&mut self.open_relations);
                    self.open_relations = all;
                    self.status = "Relations dépliées restaurées".into();
                } else {
                    self.suspended_relations = Some(std::mem::take(&mut self.open_relations));
                    self.status =
                        "Relations repliées / Cliquer sur ×N pour déplier une relation".into();
                }
            }
            GoCableSource | GoCableDestination => {
                let id = *self.selected_ids().first().unwrap();
                let cable = &self.doc.cables[&id];
                let is_output = |end: &crate::document::End| {
                    self.doc
                        .socket(end)
                        .is_some_and(|s| s.role == crate::document::Role::Output)
                };
                let from_a = self
                    .signal
                    .as_ref()
                    .and_then(|sim| {
                        if cable.is_front() {
                            sim.front_flows_from_a(id)
                        } else {
                            sim.rear_flows_from_a(id)
                        }
                    })
                    .unwrap_or_else(|| is_output(&cable.a) || !is_output(&cable.b));
                let at = if from_a == (command == GoCableSource) {
                    &cable.a
                } else {
                    &cable.b
                }
                .clone();
                self.focus_port(&at);
                self.select_cable(id);
            }
            CableProps if self.selected_multipair().is_some() => self.open_multipair(),
            CableProps => self.open_cable_props(),
            InsertY => self.toggle_insert_y(),
            DistributionY => self.start_y(super::YKind::Distribution(
                wirebay::document::DistributionPinout::BalancedMono,
            )),
            UnknownDistributionY => self.start_y(super::YKind::Distribution(
                wirebay::document::DistributionPinout::Unknown,
            )),
            ConnectTo if self.matrix.is_some() => self.matrix_address(),
            ConnectTo => self.open_connect_to(),
            RangePolicy => self.range_policy(),
            CommitRange => self.commit_range(),
            CableAutoColor | CableColor1 | CableColor2 | CableColor3 | CableColor4 => (),
            FoldFrame | CreateFrame | RenameFrame | ColorFrame | LockFrame | AddFrameMembers
            | RemoveFrameMembers | DissolveFrame => self.change_frame(command),
            AlignLeft | AlignRight | AlignCenter | DistributeX | DistributeY => {
                self.arrange(command)
            }
            Overview => self.overview(),
            Matrix => self.toggle_matrix(),
            MatrixDenser => self.change_matrix_density(-1, false, false),
            MatrixLarger => self.change_matrix_density(1, false, false),
            MatrixFit => self.change_matrix_density(0, true, false),
            ToggleParc => {
                self.dock.left = !self.dock.left;
                self.update_viewports();
            }
            ToggleDock => {
                self.dock.open = !self.dock.open;
                self.update_viewports();
            }
            ToggleFrontFocus => self.dock.front_focus = !self.dock.front_focus,
            ToggleGrid => self.dock.grid = !self.dock.grid,
            ToggleBridges => self.dock.bridges = !self.dock.bridges,
            ToggleIds => self.dock.ids = !self.dock.ids,
            ToggleLinks => self.show_rear_links = !self.show_rear_links,
            ToggleConnectorIcons => {
                self.show_connector_icons = !self.show_connector_icons;
                self.status = if self.show_connector_icons {
                    "Icônes de connectique"
                } else {
                    "Points de connexion"
                }
                .into();
            }
            Rear => self.show(View::Rear),
            Front => self.show(View::Front),
            Rotate => self.rotate(),
            Split if self.split.is_some() => self.show(self.view),
            Split => {
                self.matrix = None;
                self.set_split(Some(self.last_split));
            }
            SplitSide => {
                self.matrix = None;
                self.set_split(Some(SplitAxis::SideBySide));
            }
            SplitStack => {
                self.matrix = None;
                self.set_split(Some(SplitAxis::Stacked));
            }
            AddSignalSource => self.source_picker = Some(0),
            AddMonoSource => self.add_instrument(crate::instance::Instrument::Synth),
            AddStereoSource => self.add_instrument(crate::instance::Instrument::StereoSynth),
            AddQuadSource => self.add_instrument(crate::instance::Instrument::Drum),
            ToggleSignalSource => self.toggle_signal_source(),
            ToggleSignal => self.toggle_signal(),
            AnimateSignal => self.toggle_animation(),
            PathTests => self.open_path_tests(),
            AssembleMultipair => self.assemble_selection(),
            EditMultipair => self.open_multipair(),
            DissolveMultipair => self.dissolve_selection(),
            ListMultipairs => self.open_multipairs(),
            PatchPresets => self.open_presets(),
            Inventory => self.open_inventory(),
            ExportCsv => self.export_csv(),
            ExportPurchases => self.export_purchases(false),
            EditPatchLabel => self.open_label_editor(),
            ExportStikbay => self.export_stikbay_batch(),
            ExportSingleStikbay => {
                if let Selection::Unit(unit) = self.sel {
                    self.export_stikbay(unit);
                }
            }
            ClearSignalSources => {
                self.signal_sources.clear();
                self.refresh_signal();
                self.status = "Sources effacees".into();
            }
        }
    }

    pub fn dispatch_key(&mut self, chord: Chord, sym: u32) {
        if self.updates.open {
            self.update_key(chord);
        } else if self.relation_picker.is_some() {
            self.relation_picker_key(chord);
        } else if self.preferences_dialog.is_some() {
            self.preferences_key(chord, sym);
        } else if self.source_picker.is_some() {
            self.source_key(chord);
        } else if self.files.dialog.is_some() {
            self.file_key(chord, sym);
        } else if self.paths.open {
            self.path_key(chord, sym);
        } else if self.label_editor.is_some() {
            self.label_key(chord, sym);
        } else if self.multipair_panel.is_some() {
            self.multipair_key(chord, sym);
        } else if self.inventory.is_some() {
            self.inventory_key(chord, sym);
        } else if self.presets.is_some() {
            self.preset_key(chord, sym);
        } else if self.about.is_some() {
            if matches!(chord.key(), ESC | ENTER) {
                self.about = None;
            }
        } else if self.bay_dialog.is_some() {
            self.bay_key(chord, sym);
        } else if self.shortcuts.is_some() {
            self.shortcuts_key(chord, sym);
        } else if self.connect_to.is_some() {
            self.connect_key(chord, sym);
        } else if self.cable_props.is_some() {
            self.cable_props_key(chord, sym);
        } else if self.catalog.is_some() {
            self.catalog_key(chord, sym);
        } else if self.editor.is_some() {
            self.editor_key(chord, sym);
        } else if self.parc_search && self.menu.is_none() {
            match chord.key() {
                ESC => {
                    self.parc_filter = "".into();
                    self.parc_search = false;
                }
                ENTER => self.parc_search = false,
                _ => {
                    self.parc_filter.key(chord, sym);
                }
            }
            self.sidebar_offset = 0;
        } else if self.frame_name.is_some() && self.menu.is_none() {
            match chord.key() {
                ENTER => self.commit_frame_name(),
                ESC => self.frame_name = None,
                _ => {
                    self.frame_name.as_mut().unwrap().1.key(chord, sym);
                }
            }
        } else if self.studio_edit.is_some() && self.menu.is_none() {
            self.studio_key(chord, sym);
        } else if self.menu.is_none() && self.matrix.is_some() && self.matrix_key(chord, sym) {
            // The matrix consumed this key.
        } else if chord.key() == ESC {
            if self.menu.take().is_none()
                && self.context_menu.take().is_none()
                && self.cable_context.take().is_none()
                && !self.cancel_path_draft()
            {
                self.paths.located = None;
                self.cancel();
            }
        } else if self.drag.is_none() {
            if chord == Chord::new(F10, 0) {
                if self.menu.take().is_none() {
                    self.toggle_menu(Menu::File);
                }
                return;
            }
            if let Some(menu) = self.menu {
                match (chord.key(), chord.modifiers()) {
                    (0xff52, 0) => {
                        self.menu_row = (self.menu_row + menu_entries(menu).len() - 1)
                            % menu_entries(menu).len();
                        return;
                    }
                    (0xff54, 0) => {
                        self.menu_row = (self.menu_row + 1) % menu_entries(menu).len();
                        return;
                    }
                    (key @ (0xff51 | 0xff53), 0) => {
                        let at = MENUS.iter().position(|&x| x == menu).unwrap();
                        self.menu = Some(
                            MENUS[(at + if key == 0xff51 { MENUS.len() - 1 } else { 1 })
                                % MENUS.len()],
                        );
                        self.menu_row = 0;
                        return;
                    }
                    (ENTER, 0) => {
                        self.menu_action(menu, self.menu_row);
                        return;
                    }
                    _ => (),
                }
            }
            if let Some(command) = self.keymap.lookup(chord, |command| self.available(command)) {
                if command != Command::ModuleMenu {
                    self.menu = None;
                    self.context_menu = None;
                    self.cable_context = None;
                }
                self.execute(command);
            }
        }
    }
}
