use super::App;
use crate::{
    commands::{Chord, ENTER, ESC},
    document::{End, PatchColor, PatchLabelOverride},
    layout::{Viewport, P},
    text_input::{TextField, TextInput},
};

pub const LABEL_COLORS: [PatchColor; 4] = [
    PatchColor::Palette(0),
    PatchColor::Palette(1),
    PatchColor::Palette(2),
    PatchColor::Palette(3),
];

pub struct LabelEditor {
    pub end: End,
    pub color: PatchColor,
    pub(crate) values: [TextInput; 2],
    pub field: usize,
}

pub struct LabelPanel {
    pub bounds: Viewport,
    pub close: Viewport,
    pub fields: [Viewport; 2],
    pub colors: [Viewport; LABEL_COLORS.len()],
    pub actions: [Viewport; 2],
}

impl LabelPanel {
    pub fn new(width: i32, height: i32) -> Self {
        let w = (width - 24).clamp(1, 520);
        let b = Viewport {
            x: (width - w) / 2,
            y: (height - 160) / 2,
            width: w,
            height: 160,
        };
        let row = |x, y, width| Viewport {
            x: b.x + x,
            y: b.y + y,
            width,
            height: 22,
        };
        Self {
            bounds: b,
            close: row(w - 72, 2, 68),
            fields: [row(100, 39, w - 112), row(100, 68, w - 112)],
            colors: std::array::from_fn(|i| row(100 + i as i32 * 33, 99, 27)),
            actions: [row(12, 129, 128), row(w - 140, 129, 128)],
        }
    }
}

impl App {
    pub(super) fn label_port(&self) -> Option<End> {
        let port = self.connection_source()?;
        if !self.doc.is_bay(port.unit) {
            return None;
        }
        let mut end = port.clone();
        if let Some(position) = port.socket.strip_prefix("front-") {
            end.socket = format!("rear-{position}");
        }
        self.doc.socket(&end)?;
        Some(end)
    }

    pub(super) fn open_label_editor(&mut self) {
        let Some(end) = self.label_port() else { return };
        let value = self.doc.patch_label(&end).map_or_else(
            || PatchLabelOverride {
                label: String::new(),
                group: String::new(),
                color: PatchColor::Teal,
            },
            |p| PatchLabelOverride {
                label: p.label,
                group: p.group,
                color: p.color,
            },
        );
        self.reset_edit();
        self.label_editor = Some(LabelEditor {
            end,
            color: value.color,
            values: [
                TextInput::new(value.label, 48, false),
                TextInput::new(value.group, 48, false),
            ],
            field: 0,
        });
    }

    fn finish_label(&mut self, apply: bool) {
        let editor = self.label_editor.as_ref().unwrap();
        let value = apply.then(|| PatchLabelOverride {
            label: editor.values[0].value.trim().into(),
            group: editor.values[1].value.trim().into(),
            color: editor.color,
        });
        self.edit_label(editor.end.clone(), value);
        self.status = if apply {
            "Étiquette personnalisée"
        } else {
            "Étiquette automatique restaurée"
        }
        .into();
    }

    pub(super) fn label_press(&mut self, at: P, extend: bool) {
        let panel = LabelPanel::new(self.width, self.height);
        let ed = self.label_editor.as_mut().unwrap();
        if panel.close.contains(at) || !panel.bounds.contains(at) {
            self.label_editor = None;
        } else if let Some(field) = panel.fields.iter().position(|v| v.contains(at)) {
            ed.field = field;
            let area = panel.fields[field];
            self.begin_text_selection(
                TextField::Label(field),
                Viewport {
                    x: area.x + 6,
                    y: area.y + 6,
                    width: area.width - 12,
                    height: 14,
                },
                at,
                extend,
            );
        } else if let Some(index) = panel.colors.iter().position(|v| v.contains(at)) {
            ed.color = LABEL_COLORS[index];
        } else if let Some(index) = panel.actions.iter().position(|v| v.contains(at)) {
            self.finish_label(index == 1);
        }
    }

    pub(super) fn label_key(&mut self, chord: Chord, sym: u32) {
        let editor = self.label_editor.as_mut().unwrap();
        match chord.key() {
            ESC => self.label_editor = None,
            ENTER => self.finish_label(true),
            0xff09 => editor.field = 1 - editor.field,
            _ => {
                editor.values[editor.field].key(chord, sym);
            }
        }
    }
}
