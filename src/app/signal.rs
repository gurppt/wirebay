use super::{App, Hit, View};
use crate::{
    commands::{Chord, ENTER, ESC},
    document::{End, Role},
    instance::Instrument,
    layout::{Viewport, P},
};
use wirebay::simulation::{simulate_with_flow, Contact, Signal, Terminal};

impl App {
    pub(crate) fn animation_visible(&self) -> bool {
        self.animate_signal
            && self.relation_picker.is_none()
            && self.menu.is_none()
            && self.context_menu.is_none()
            && self.cable_context.is_none()
            && self.matrix.is_none()
            && self.source_picker.is_none()
            && self.preferences_dialog.is_none()
            && self.bay_dialog.is_none()
            && self.connect_to.is_none()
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
                if self.signal_sources.iter().any(|source| {
                    let face = if source.end.is_front() {
                        View::Front
                    } else {
                        View::Rear
                    };
                    let camera = self.camera_for(face);
                    (face == self.view || self.split.is_some())
                        && (face == View::Front || self.folded_owner(source.end.unit).is_none())
                        && simulation.is_active_source(source)
                        && self
                            .layout_for(face)
                            .blocks
                            .get(&source.end.unit)
                            .is_some_and(|block| block.ports_visible(camera))
                        && camera
                            .viewport
                            .contains(camera.screen(self.layout_for(face).anchor(&source.end)))
                }) {
                    return true;
                }
                let visible = |face, points: &[P]| {
                    let area = self.camera_for(face).viewport;
                    let bounds = crate::selection::Rect {
                        a: crate::layout::p(area.x.into(), area.y.into()),
                        b: crate::layout::p(area.right().into(), area.bottom().into()),
                    };
                    let mut length = 0.;
                    let mut intersects = false;
                    for line in points.windows(2) {
                        let d = line[1] - line[0];
                        length += d.x.hypot(d.y);
                        intersects |= bounds.intersects_segment(line[0], line[1]);
                    }
                    intersects && length >= 12.
                };
                if (self.view == View::Front || self.split.is_some())
                    && self.front_paths().any(|path| {
                        simulation.front_flows_from_a(path.id).is_some()
                            && visible(View::Front, &path.points)
                    })
                {
                    return true;
                }
                (self.view == View::Rear || self.split.is_some())
                    && (self.rear_geometry().paths.iter().any(|path| {
                        simulation.rear_flows_from_a(path.id).is_some()
                            && visible(View::Rear, &path.points)
                    }) || self.show_rear_links
                        && self.rear_badges().iter().any(|(pair, _)| {
                            let (a, b, _) = self.rear_line(*pair);
                            !self.open_relations.contains(pair)
                                && visible(View::Rear, &[a, b])
                                && self.aggregate_flow(*pair).is_some()
                        }))
            })
    }

    pub(crate) fn aggregate_flow(&self, pair: super::DevicePair) -> Option<(bool, Vec<usize>)> {
        let sim = self.signal.as_ref()?;
        let mut direction = None;
        let mut sources = Vec::new();
        for &id in &self.rear_links[&pair] {
            let cable = &self.doc.cables[&id];
            let Some(signal) = self.rear_cable_signal(pair, cable) else {
                continue;
            };
            let from_a = sim.rear_flows_from_a(id)?;
            let forward = from_a == (cable.a.unit == pair.0);
            if direction.is_some_and(|prior| prior != forward) {
                return None;
            }
            direction = Some(forward);
            for &source in &signal.confirmed {
                if sources.len() < 3 && !sources.contains(&source) {
                    sources.push(source);
                }
            }
        }
        direction.map(|forward| (forward, sources))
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

    pub fn source_picker_bounds(&self) -> Viewport {
        let width = self.width.saturating_sub(24).clamp(1, 298);
        let height = 34 + Instrument::ALL.len() as i32 * 22;
        Viewport {
            x: (self.width - width) / 2,
            y: (self.height - height) / 2,
            width,
            height,
        }
    }

    pub(super) fn source_press(&mut self, button: u8, at: P) {
        if button != 1 {
            return;
        }
        let bounds = self.source_picker_bounds();
        let row = at.y as i32 - bounds.y - 27;
        if bounds.contains(at) && row >= 0 {
            if let Some(&instrument) = Instrument::ALL.get((row / 22) as usize) {
                self.add_instrument(instrument);
            }
        } else {
            self.source_picker = None;
        }
    }

    pub(super) fn source_key(&mut self, chord: Chord) {
        let index = self.source_picker.unwrap();
        let count = Instrument::ALL.len();
        match chord.key() {
            ESC => self.source_picker = None,
            ENTER => self.add_instrument(Instrument::ALL[index]),
            0xff52 => self.source_picker = Some((index + count - 1) % count),
            0xff54 => self.source_picker = Some((index + 1) % count),
            _ => (),
        }
    }

    pub(super) fn add_instrument(&mut self, instrument: Instrument) {
        self.source_picker = None;
        let name = (1..)
            .map(|i| format!("{} {i}", instrument.label()))
            .find(|name| {
                !self
                    .doc
                    .units()
                    .any(|id| self.doc.name(id).eq_ignore_ascii_case(name))
            })
            .unwrap();
        match self
            .doc
            .install_source(instrument, name, self.view == View::Front)
        {
            Ok(unit) => {
                self.signal_sources.extend(
                    self.doc
                        .device(unit)
                        .unwrap()
                        .sockets
                        .iter()
                        .map(|socket| Terminal::jack(End::new(unit, &socket.id))),
                );
                self.place_unit(unit);
                self.status = format!(
                    "{} / {} sortie(s) de simulation",
                    self.doc.name(unit),
                    instrument.channels()
                );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn stereo_and_typed_source_presets_reopen_with_the_same_ports() {
        let mut app = App::with_document(1024, 600, Document::empty());
        app.show(View::Rear);
        app.execute(crate::commands::Command::AddStereoSource);
        let stereo = app.doc.units().next().unwrap();
        assert_eq!(app.signal_sources.len(), 2);
        app.add_instrument(Instrument::Mic);
        let microphone = app.doc.units().last().unwrap();
        let file = std::env::temp_dir().join(format!(
            "wirebay-stereo-source-{}.wirebay.json",
            std::process::id()
        ));
        use wirebay::document::project::Project;
        app.project().save(&file, true).unwrap();
        let project = Project::load(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(project.sources, app.signal_sources);
        assert_eq!(project.document.device(stereo).unwrap().sockets.len(), 2);
        assert_eq!(
            project.document.device(microphone).unwrap().sockets[0].connector_kind(),
            crate::document::ConnectorKind::XlrMale,
        );
    }

    #[test]
    fn four_outputs_on_front_survive_undo_preset_and_saved_project() {
        let mut doc = Document::empty();
        let bay = doc.install_patchbay(8).unwrap();
        let mut app = App::with_document(1024, 600, doc);
        app.show(View::Front);
        app.add_instrument(Instrument::Mpc);
        let unit = app.doc.units().last().unwrap();
        let outputs = app.signal_sources.clone();
        assert_eq!(outputs.len(), 4);
        assert!(app.front_layout.blocks.contains_key(&unit));
        assert!(!app.layout.blocks.contains_key(&unit));
        app.undo(false);
        assert!(app.signal_sources.is_empty());
        app.undo(true);
        assert_eq!(app.signal_sources, outputs);
        let from = outputs[0].end.clone();
        let to = End::new(bay, "front-bottom-1");
        app.doc.connect(from.clone(), to.clone()).unwrap();
        app.doc
            .set_normal_mode(bay, 1, Some(crate::document::NormalMode::HalfNormal));
        app.doc
            .swap_preset("MPC".into(), Some(app.doc.capture_patch()));
        app.toggle_signal();
        assert!(app
            .signal_at(&to)
            .is_some_and(|signal| signal.confirmed.contains(&0)));
        let file = std::env::temp_dir().join(format!(
            "wirebay-front-source-{}.wirebay.json",
            std::process::id()
        ));
        wirebay::document::project::Project {
            document: app.doc,
            sources: outputs.clone(),
            tests: vec![],
            layout: Default::default(),
        }
        .save(&file, true)
        .unwrap();
        let p = wirebay::document::project::Project::load(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(p.sources, outputs);
        assert_eq!(p.document.instrument(unit), Some(Instrument::Mpc));
        assert_eq!(p.document.presets()["MPC"].cord_count(), 1);
    }
}
