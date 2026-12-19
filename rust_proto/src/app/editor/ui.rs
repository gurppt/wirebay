use super::*;
use crate::paint::Face;

const ROW: i32 = 19;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Apply,
    Close,
    Copy,
    Name,
    Face,
    Ports,
    Routes,
    Series,
    Label,
    Group,
    Role,
    Connector,
    RemovePort,
    AddRoute,
    RemoveRoute,
    Behavior,
    Condition,
    Enable,
}

pub(super) struct Panel {
    area: Rect,
    pub preview: Rect,
    ports: Rect,
    routes: Rect,
}

impl Panel {
    pub fn new((width, height): (i32, i32)) -> Self {
        let area = Rect {
            x: 8,
            y: 28,
            w: (width - 16).max(1),
            h: (height - 56).max(1),
        };
        let preview = Rect {
            x: area.x + 7,
            y: area.y + 32,
            w: area.w - 14,
            h: (area.h / 4).min(135),
        };
        let top = preview.y + preview.h + 27;
        let height = (area.y + area.h - top - 109).max(ROW);
        let ports = Rect {
            x: preview.x,
            y: top,
            w: (preview.w - 8) / 2,
            h: height,
        };
        let routes = Rect {
            x: ports.x + ports.w + 8,
            ..ports
        };
        Self {
            area,
            preview,
            ports,
            routes,
        }
    }

    fn controls(&self) -> impl Iterator<Item = (Rect, Action, &'static str)> + '_ {
        use Action::*;
        let header = [
            (Name, "Model name"),
            (Face, "Rear / Front"),
            (Copy, "Save model copy"),
            (Apply, "Apply / Enter"),
            (Close, "Close / Esc"),
        ];
        let row_buttons = |list: Rect, items: [(Action, &'static str); 6]| {
            let width = list.w / 3;
            items
                .into_iter()
                .enumerate()
                .map(move |(i, (action, text))| {
                    (
                        Rect {
                            x: list.x + (i % 3) as i32 * width,
                            y: list.y + list.h + 4 + (i / 3) as i32 * 23,
                            w: width - 2,
                            h: 21,
                        },
                        action,
                        text,
                    )
                })
        };
        let header_width = self.preview.w / 5;
        header
            .into_iter()
            .enumerate()
            .map(move |(i, (action, text))| {
                (
                    Rect {
                        x: self.preview.x + i as i32 * header_width,
                        y: self.area.y + 6,
                        w: header_width - 2,
                        h: 22,
                    },
                    action,
                    text,
                )
            })
            .chain([
                (
                    Rect {
                        y: self.ports.y - 22,
                        h: 20,
                        ..self.ports
                    },
                    Ports,
                    "Ports / fold",
                ),
                (
                    Rect {
                        y: self.routes.y - 22,
                        h: 20,
                        ..self.routes
                    },
                    Routes,
                    "Internal routes / fold",
                ),
            ])
            .chain(row_buttons(
                self.ports,
                [
                    (Series, "Add series"),
                    (Label, "Label(s)"),
                    (Group, "Group"),
                    (Role, "Cycle role"),
                    (Connector, "Connector"),
                    (RemovePort, "Remove ports"),
                ],
            ))
            .chain(row_buttons(
                self.routes,
                [
                    (AddRoute, "Link selected"),
                    (Behavior, "Behavior"),
                    (Condition, "Condition"),
                    (Enable, "Enable / disable"),
                    (RemoveRoute, "Remove route"),
                    (Routes, "Fold list"),
                ],
            ))
    }

    pub fn action_at(&self, point: (i32, i32)) -> Option<Action> {
        self.controls()
            .find(|(rect, _, _)| rect.contains(point))
            .map(|(_, action, _)| action)
    }

    pub fn port_at(&self, point: (i32, i32)) -> Option<usize> {
        self.ports
            .contains(point)
            .then_some(((point.1 - self.ports.y) / ROW) as usize)
            .filter(|&i| i < self.port_count())
    }

    pub fn route_at(&self, point: (i32, i32)) -> Option<usize> {
        self.routes
            .contains(point)
            .then_some(((point.1 - self.routes.y) / ROW) as usize)
            .filter(|&i| i < self.route_count())
    }

    pub fn port_count(&self) -> usize {
        (self.ports.h / ROW) as usize
    }
    pub fn route_count(&self) -> usize {
        (self.routes.h / ROW) as usize
    }
}

pub(super) fn draw(f: &mut Frame, pal: &scene::Palette, atlas: &atlas::Atlas, editor: &Editor) {
    let panel = Panel::new((f.width, f.height));
    let screen = Rect {
        x: 0,
        y: 0,
        w: f.width,
        h: f.height,
    };
    f.clip(screen);
    f.frame(panel.area, pal.panel, pal.border, pal.accent);
    for (rect, action, text) in panel.controls() {
        let active = matches!(action, Action::Apply);
        row(f, pal, rect, text, active);
    }
    let cam = Camera {
        viewport: panel.preview,
        ..editor.cam
    };
    studio::draw_draft(f, cam, pal, atlas, &editor.draft, editor.side, editor.route);
    f.clip(screen);
    if editor.ports_open {
        for (i, port) in editor
            .draft
            .sockets
            .iter()
            .enumerate()
            .skip(editor.ports_offset)
            .take(panel.port_count())
        {
            let rect = Rect {
                y: panel.ports.y + (i - editor.ports_offset) as i32 * ROW,
                h: ROW - 1,
                ..panel.ports
            };
            let role = match port.role {
                Role::Input => "IN",
                Role::Output => "OUT",
                Role::Passive => "PASS",
                Role::Insert => "INS",
            };
            let label = format!(
                "{:<4} {} / {} / {}",
                role, port.label, port.group, port.connector
            );
            row(f, pal, rect, &label, editor.selected.contains(&i));
        }
    }
    if editor.routes_open {
        for (i, route) in editor
            .draft
            .relations
            .iter()
            .enumerate()
            .skip(editor.routes_offset)
            .take(panel.route_count())
        {
            let rect = Rect {
                y: panel.routes.y + (i - editor.routes_offset) as i32 * ROW,
                h: ROW - 1,
                ..panel.routes
            };
            let label_for = |id: &str| editor.draft.sockets.iter().find(|socket| socket.id == id);
            let label = format!(
                "{} {} → {} / {} {}",
                if route.enabled { "+" } else { "-" },
                label_for(&route.from).map_or(route.from.as_str(), |s| s.label.as_str()),
                label_for(&route.to).map_or(route.to.as_str(), |s| s.label.as_str()),
                route.behavior.label(),
                route.condition
            );
            row(f, pal, rect, &label, editor.route == Some(i));
        }
    }
    let y = panel.area.y + panel.area.h;
    if let Some((field, input, selected)) = &editor.field {
        paint::screen_text(
            f,
            panel.preview.x,
            y - 53,
            &format!("{}  |  Enter to confirm / Esc to cancel", field.label()),
            Face::Body,
            panel.preview.w,
            pal.text,
        );
        row(
            f,
            pal,
            Rect {
                y: y - 37,
                h: 19,
                ..panel.preview
            },
            input,
            *selected,
        );
    }
    paint::screen_text(
        f,
        panel.preview.x,
        y - 16,
        &editor.notice,
        Face::Body,
        panel.preview.w,
        pal.text,
    );
}

fn row(f: &mut Frame, pal: &scene::Palette, rect: Rect, text: &str, active: bool) {
    f.frame(
        rect,
        if active { pal.accent } else { pal.chrome },
        pal.border,
        pal.panel,
    );
    paint::screen_text(
        f,
        rect.x + 5,
        rect.y + 3,
        text,
        Face::Body,
        rect.w - 10,
        if active { pal.canvas } else { pal.text },
    );
}
