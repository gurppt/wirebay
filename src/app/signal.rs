use super::{App, Hit, View};
use crate::document::{Definition, End, Role};
use wirebay::simulation::{simulate_with_flow, Contact, Signal, Terminal};

impl App {
    pub(crate) fn animation_visible(&self) -> bool {
        self.animate_signal
            && (self.view == View::Front || self.split.is_some())
            && self.files.dialog.is_none()
            && self.shortcuts.is_none()
            && !self.paths.open
            && self.label_editor.is_none()
            && self.inventory.is_none()
            && self.multipair_panel.is_none()
            && self.presets.is_none()
            && self.cable_props.is_none()
            && self.catalog.is_none()
            && self.editor.is_none()
            && self.about.is_none()
            && self.signal.as_ref().is_some_and(|simulation| {
                let camera = self.front_camera;
                let area = camera.viewport;
                simulation.front_flows().any(|(id, _)| {
                    let cable = &self.doc.cables[&id];
                    let a = camera.screen(self.front_layout.anchor(&cable.a));
                    let b = camera.screen(self.front_layout.anchor(&cable.b));
                    a.x.max(b.x) >= f64::from(area.x)
                        && a.y.max(b.y) >= f64::from(area.y)
                        && a.x.min(b.x) < f64::from(area.right())
                        && a.y.min(b.y) < f64::from(area.bottom())
                        && (b.x - a.x).hypot(b.y - a.y) >= 12.
                })
            })
    }

    pub(super) fn toggle_animation(&mut self) {
        self.animate_signal = !self.animate_signal;
        self.signal_frame = 0;
        self.refresh_signal();
    }

    pub(super) fn signal_candidate(&self) -> Option<Terminal> {
        let end = match &self.hover {
            Some(Hit::Pin(end)) => end,
            _ => self.port_context.as_ref()?,
        };
        self.source_terminal(end)
    }

    pub(super) fn source_terminal(&self, end: &End) -> Option<Terminal> {
        let contact = match self.doc.socket(end)?.role {
            Role::Output => Contact::Jack,
            Role::Insert => {
                let cable = &self.doc.cables[&self.doc.attached(end)?];
                if cable.a != *end || cable.insert_y.is_none() {
                    return None;
                }
                Contact::Send
            }
            _ => return None,
        };
        Some(Terminal {
            end: end.clone(),
            contact,
        })
    }

    pub(super) fn toggle_signal_source(&mut self) {
        if let Some(terminal) = self.signal_candidate() {
            if let Some(index) = self
                .signal_sources
                .iter()
                .position(|source| source == &terminal)
            {
                self.signal_sources.remove(index);
            } else {
                self.signal_sources.push(terminal);
            }
            self.refresh_signal();
            self.status = format!("{} sources configurees", self.signal_sources.len());
        }
    }

    pub(super) fn add_signal_source(&mut self, channels: usize) {
        let mut definition = Definition::new("Source factice");
        definition
            .add_series("OUT", channels, Role::Output, "TRS")
            .unwrap();
        let index = (1..)
            .find(|index| {
                let name = format!("Source {index}");
                !self
                    .doc
                    .units()
                    .any(|id| self.doc.name(id).eq_ignore_ascii_case(&name))
            })
            .unwrap();
        match self
            .doc
            .install("source-factice", format!("Source {index}"), definition)
        {
            Ok(unit) => {
                self.signal_sources.extend(
                    (1..=channels)
                        .map(|channel| Terminal::jack(End::new(unit, format!("user-{channel}")))),
                );
                self.place_unit(unit);
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn toggle_signal(&mut self) {
        if self.signal.take().is_none() {
            self.signal = Some(simulate_with_flow(
                &self.doc,
                &self.signal_sources,
                self.animate_signal,
            ));
            self.status = "Simulation active".into();
        } else {
            self.status = "Simulation arretee".into();
        }
        self.paths.refresh(self.signal.as_ref());
    }

    pub(crate) fn refresh_signal(&mut self) {
        if self.signal.is_some() {
            self.signal = Some(simulate_with_flow(
                &self.doc,
                &self.signal_sources,
                self.animate_signal,
            ));
        }
        self.paths.refresh(self.signal.as_ref());
    }

    pub(crate) fn signal_at(&self, end: &End) -> Option<&Signal> {
        self.signal
            .as_ref()?
            .contacts(end)
            .filter(|s| s.conflict || !s.confirmed.is_empty() || !s.possible.is_empty())
            .max_by_key(|s| (s.conflict, s.confirmed.len(), s.possible.len()))
    }

    pub(crate) fn insert_signal_hint(&self, end: &End) -> Option<String> {
        let simulation = self.signal.as_ref()?;
        let describe = |contact| {
            let signal = simulation.contact(end, contact)?;
            Some(if signal.conflict {
                "conflit".into()
            } else if signal.confirmed.is_empty() && !signal.possible.is_empty() {
                "?".into()
            } else {
                signal.confirmed.len().to_string()
            })
        };
        Some(format!(
            "Send {} / Return {}",
            describe(Contact::Send)?,
            describe(Contact::Return)?
        ))
    }
}
