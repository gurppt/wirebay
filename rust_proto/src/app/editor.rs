use super::*;
use crate::{paint::Rect, patchbay::Side};
use std::collections::BTreeSet;
use wirebay::{
    document::{Definition, Role},
    model_relation::{Behavior, Relation},
};

mod ui;
use ui::{Action, Panel};

pub(super) struct Editor {
    unit: UnitId,
    draft: Definition,
    selected: BTreeSet<usize>,
    route: Option<usize>,
    ports_offset: usize,
    routes_offset: usize,
    ports_open: bool,
    routes_open: bool,
    side: Side,
    cam: Camera,
    pan: Option<(i32, i32)>,
    field: Option<(Field, String, bool)>,
    notice: String,
}

#[derive(Clone, Copy)]
enum Field {
    Name,
    Series,
    Labels,
    Group,
    Condition,
    Copy,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Name => "Model name",
            Self::Series => "Group | Count | Input / Output / Passive / Insert | Connector",
            Self::Labels => "Port label / series prefix",
            Self::Group => "Port group",
            Self::Condition => "Route condition",
            Self::Copy => "Name of new library copy",
        }
    }
}

impl Editor {
    fn begin_field(&mut self, field: Field) {
        let port = self
            .selected
            .first()
            .and_then(|&i| self.draft.sockets.get(i));
        let initial = match field {
            Field::Name => self.draft.name.clone(),
            Field::Series => "LINE | 2 | Input | TRS".into(),
            Field::Labels => port.map_or_else(String::new, |s| s.label.clone()),
            Field::Group => port.map_or_else(String::new, |s| s.group.clone()),
            Field::Condition => self
                .route
                .map_or_else(String::new, |i| self.draft.relations[i].condition.clone()),
            Field::Copy => "New model copy".into(),
        };
        self.field = Some((field, initial, true));
    }

    fn commit_field(&mut self, field: Field, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() && !matches!(field, Field::Condition) {
            return Err("Enter a value".into());
        }
        match field {
            Field::Name => self.draft.name = text.into(),
            Field::Series => {
                let parts: Vec<_> = text.split('|').map(str::trim).collect();
                let [name, count, role, connector] = parts.as_slice() else {
                    return Err("Use GROUP | COUNT | ROLE | CONNECTOR".into());
                };
                let role = match role.to_ascii_lowercase().as_str() {
                    "input" | "in" => Role::Input,
                    "output" | "out" => Role::Output,
                    "passive" => Role::Passive,
                    "insert" => Role::Insert,
                    _ => return Err("Role: Input, Output, Passive or Insert".into()),
                };
                let count = count.parse().map_err(|_| "Invalid port count")?;
                self.draft.add_series(name, count, role, connector)?;
            }
            Field::Labels | Field::Group => {
                let batch = self.selected.len() > 1;
                for (n, &index) in self.selected.iter().enumerate() {
                    let port = &mut self.draft.sockets[index];
                    match field {
                        Field::Labels if batch => port.label = format!("{text} {:02}", n + 1),
                        Field::Labels => port.label = text.into(),
                        _ => port.group = text.into(),
                    }
                }
            }
            Field::Condition => {
                let route = self.route.ok_or("Select a route")?;
                self.draft.relations[route].condition = text.into();
            }
            Field::Copy => {
                let directory = wirebay::paths::config_directory()
                    .ok_or("No portable configuration directory")?;
                let file = wirebay::model_library::path(&directory.join("devices"), text)?;
                return wirebay::model_library::create_model(&file, text, &self.draft);
            }
        }
        Ok(())
    }

    fn add_route(&mut self) -> Result<(), String> {
        if self.selected.len() != 2 {
            return Err("Select exactly one input and one output (Ctrl+click)".into());
        }
        let port = |role| {
            self.selected
                .iter()
                .map(|&i| &self.draft.sockets[i])
                .find(|port| port.role == role)
                .map(|port| port.id.clone())
        };
        let from = port(Role::Input).ok_or("Select an input and an output (Ctrl+click)")?;
        let to = port(Role::Output).ok_or("Select an input and an output (Ctrl+click)")?;
        self.draft.add_relation(Relation {
            from,
            to,
            behavior: Behavior::Through,
            condition: String::new(),
            enabled: true,
        })?;
        self.route = Some(self.draft.relations.len() - 1);
        Ok(())
    }

    fn remove_ports(&mut self) -> Result<(), String> {
        if self.selected.iter().any(|&i| {
            let id = &self.draft.sockets[i].id;
            self.draft
                .relations
                .iter()
                .any(|r| r.from == *id || r.to == *id)
                || self
                    .draft
                    .series_inserts
                    .iter()
                    .any(|insert| insert.socket == *id)
        }) {
            return Err("Remove the internal route or insert first".into());
        }
        for &i in self.selected.iter().rev() {
            self.draft.sockets.remove(i);
        }
        self.selected.clear();
        self.ports_offset = self
            .ports_offset
            .min(self.draft.sockets.len().saturating_sub(1));
        Ok(())
    }

    fn cycle_ports(&mut self, role: bool) {
        let Some(&first) = self.selected.first() else {
            return;
        };
        let port = &self.draft.sockets[first];
        let next_role = match port.role {
            Role::Input => Role::Output,
            Role::Output => Role::Passive,
            Role::Passive => Role::Insert,
            Role::Insert => Role::Input,
        };
        let types = ["TRS", "TS", "XLRF", "XLRM", "RCA (genre a verifier)"];
        let next_type = types
            .iter()
            .position(|&value| value == port.connector)
            .map_or(types[0], |index| types[(index + 1) % types.len()]);
        for &index in &self.selected {
            let port = &mut self.draft.sockets[index];
            if role {
                port.role = next_role;
            } else {
                port.connector = next_type.into();
            }
        }
    }

    fn action(&mut self, action: Action) {
        match action {
            Action::Name => self.begin_field(Field::Name),
            Action::Series => self.begin_field(Field::Series),
            Action::Label => self.begin_field(Field::Labels),
            Action::Group => self.begin_field(Field::Group),
            Action::Condition => self.begin_field(Field::Condition),
            Action::Copy => self.begin_field(Field::Copy),
            Action::Face => {
                self.side = if self.side == Side::Rear {
                    Side::Front
                } else {
                    Side::Rear
                }
            }
            Action::Ports => self.ports_open = !self.ports_open,
            Action::Routes => self.routes_open = !self.routes_open,
            Action::Role => self.cycle_ports(true),
            Action::Connector => self.cycle_ports(false),
            Action::RemovePort => {
                self.notice = self
                    .remove_ports()
                    .err()
                    .unwrap_or_else(|| "Ports removed from draft".into())
            }
            Action::AddRoute => {
                self.notice = self
                    .add_route()
                    .err()
                    .unwrap_or_else(|| "Internal route added to draft".into())
            }
            Action::RemoveRoute => {
                if let Some(i) = self.route.take() {
                    self.draft.relations.remove(i);
                    self.routes_offset = self
                        .routes_offset
                        .min(self.draft.relations.len().saturating_sub(1));
                }
            }
            Action::Behavior => {
                if let Some(i) = self.route {
                    self.draft.relations[i].behavior = self.draft.relations[i].behavior.next();
                }
            }
            Action::Enable => {
                if let Some(i) = self.route {
                    self.draft.relations[i].enabled = !self.draft.relations[i].enabled;
                }
            }
            Action::Apply | Action::Close => unreachable!("editor session action"),
        }
    }
}

impl State {
    pub(super) fn open_editor(&mut self, unit: UnitId) {
        let Some(project) = &self.project else { return };
        let doc = &project.document;
        if doc.is_bay(unit) || doc.instrument(unit).is_some() {
            return;
        }
        let Some(definition) = doc.device(unit) else {
            return;
        };
        self.matrix = None;
        self.editor = Some(Editor {
            unit,
            draft: definition.clone(),
            selected: BTreeSet::new(),
            route: None,
            ports_offset: 0,
            routes_offset: 0,
            ports_open: true,
            routes_open: true,
            side: self.bay.side,
            cam: scene::initial_camera(self.cam.viewport),
            pan: None,
            field: None,
            notice: "Ctrl-click ports to select a group or the endpoints of a route".into(),
        });
    }

    fn apply_editor(&mut self) {
        let (Some(editor), Some(project)) = (&mut self.editor, &mut self.project) else {
            return;
        };
        let doc = &mut project.document;
        let unit = editor.unit;
        let compatible = |cable| editor.draft.preserves_cable(doc, unit, cable);
        if !self.history.entries().all(|edit| match edit {
            Edit::Cords(record) => record.cables().all(compatible),
            Edit::Units {
                removed: Some(record),
                ..
            } => record.cables().all(compatible),
            _ => true,
        }) {
            editor.notice = "A port referenced by undo history must keep its type".into();
            return;
        }
        let Some(before) = doc.device(unit).cloned() else {
            return;
        };
        let after = editor.draft.clone();
        let mut edit = None;
        editor.notice = match doc.apply_definition(unit, after.clone()) {
            Ok(()) => {
                if before != after {
                    edit = Some(Edit::Definition {
                        unit,
                        before: Box::new(before),
                        after: Box::new(after),
                    });
                }
                "Applied to the studio".into()
            }
            Err(error) => error,
        };
        if let Some(edit) = edit {
            self.push_edit(edit);
            self.selected_port = None;
            self.wiring.clear();
            self.status = "MODULE DEFINITION APPLIED / UNSAVED".into();
        }
    }

    pub(super) fn editor_key(&mut self, sym: u32, ctrl: bool) -> bool {
        let Some(editor) = &mut self.editor else {
            return false;
        };
        if let Some((field, input, selected)) = &mut editor.field {
            match sym {
                0xff1b => editor.field = None,
                0xff0d => {
                    let field = *field;
                    let input = input.clone();
                    match editor.commit_field(field, &input) {
                        Ok(()) => {
                            editor.notice = if matches!(field, Field::Copy) {
                                "Library copy created".into()
                            } else {
                                "Draft updated | Apply to use in this studio".into()
                            };
                            editor.field = None;
                        }
                        Err(error) => editor.notice = error,
                    }
                }
                0x61 | 0x41 if ctrl => *selected = true,
                0xff08 => {
                    if std::mem::take(selected) {
                        input.clear();
                    } else {
                        input.pop();
                    }
                }
                _ if !ctrl => {
                    if let Some(ch) = text_symbol(sym) {
                        if std::mem::take(selected) {
                            input.clear();
                        }
                        if input.len() < 512 {
                            input.push(ch);
                        }
                    }
                }
                _ => {}
            }
        } else if sym == 0xff1b {
            self.editor = None;
        } else if sym == 0xff0d {
            self.apply_editor();
        }
        true
    }

    pub(super) fn editor_press(&mut self, e: ButtonPressEvent, size: (i32, i32)) -> bool {
        let Some(editor) = &mut self.editor else {
            return false;
        };
        if editor.field.is_some() {
            return true;
        }
        let point = (e.event_x.into(), e.event_y.into());
        let panel = Panel::new(size);
        if e.detail == 1 {
            if let Some(action) = panel.action_at(point) {
                match action {
                    Action::Apply => self.apply_editor(),
                    Action::Close => self.editor = None,
                    _ => editor.action(action),
                }
            } else if let Some(row) = panel.port_at(point).filter(|_| editor.ports_open) {
                let i = row + editor.ports_offset;
                if i < editor.draft.sockets.len() {
                    if !e.state.contains(KeyButMask::CONTROL) {
                        editor.selected.clear();
                    }
                    if !editor.selected.insert(i) {
                        editor.selected.remove(&i);
                    }
                }
            } else if let Some(row) = panel.route_at(point).filter(|_| editor.routes_open) {
                let i = row + editor.routes_offset;
                editor.route = (i < editor.draft.relations.len()).then_some(i);
            }
        } else if e.detail == 2 && panel.preview.contains(point) {
            editor.pan = Some(point);
        } else if matches!(e.detail, 4 | 5) {
            let step = if e.detail == 4 { -3 } else { 3 };
            if panel.preview.contains(point) {
                editor.cam.viewport = panel.preview;
                editor
                    .cam
                    .anchor_zoom(point, if e.detail == 4 { 1.25 } else { 0.8 });
            } else if panel.port_at(point).is_some() {
                editor.ports_offset = editor.ports_offset.saturating_add_signed(step).min(
                    editor
                        .draft
                        .sockets
                        .len()
                        .saturating_sub(panel.port_count()),
                );
            } else if panel.route_at(point).is_some() {
                editor.routes_offset = editor.routes_offset.saturating_add_signed(step).min(
                    editor
                        .draft
                        .relations
                        .len()
                        .saturating_sub(panel.route_count()),
                );
            }
        }
        true
    }

    pub(super) fn editor_pointer(&mut self, point: Option<(i32, i32)>) -> bool {
        if let Some(editor) = &mut self.editor {
            if let Some(last) = editor.pan {
                if let Some((x, y)) = point {
                    editor.cam.x -= f64::from(x - last.0) / editor.cam.zoom;
                    editor.cam.y -= f64::from(y - last.1) / editor.cam.zoom;
                }
                editor.pan = point;
                return true;
            }
        }
        false
    }

    pub(super) fn draw_editor(
        &self,
        frame: &mut Frame,
        pal: &scene::Palette,
        atlas: &atlas::Atlas,
    ) {
        if let Some(editor) = &self.editor {
            ui::draw(frame, pal, atlas, editor);
        }
    }
}
