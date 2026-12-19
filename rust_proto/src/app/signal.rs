use super::*;
use wirebay::simulation::{simulate_with_flow, Simulation, Terminal};

#[derive(Default)]
pub(super) struct SignalView {
    pub enabled: bool,
    pub result: Option<Simulation>,
}

impl State {
    pub(super) fn toggle_signal_view(&mut self) {
        if self.project.is_some() {
            self.signal.enabled = !self.signal.enabled;
            self.signal.result = None;
            self.status = if self.signal.enabled {
                "SIGNAL | RIGHT-CLICK AN OUTPUT TO TOGGLE ITS SOURCE".into()
            } else {
                "SIGNAL DISPLAY OFF".into()
            };
        }
    }

    pub(super) fn toggle_sources(&mut self, sources: Vec<Terminal>) {
        let Some(project) = &mut self.project else {
            return;
        };
        if sources.is_empty() {
            return;
        }
        let before = project.sources.clone();
        let turn_off = sources
            .iter()
            .all(|source| project.sources.contains(source));
        if turn_off {
            project.sources.retain(|source| !sources.contains(source));
        } else {
            for source in sources {
                if !project.sources.contains(&source) {
                    project.sources.push(source);
                }
            }
        }
        self.signal.enabled = true;
        self.status = format!(
            "{} TEST SOURCE(S) CONFIGURED / UNSAVED",
            project.sources.len()
        );
        self.push_edit(Edit::Sources(before));
    }

    pub(super) fn refresh_signal(&mut self) {
        if self.signal.enabled && self.signal.result.is_none() {
            if let Some(project) = &self.project {
                self.signal.result = Some(simulate_with_flow(
                    &project.document,
                    &project.sources,
                    false,
                ));
            }
        }
    }

    pub(super) fn signal_status(&self) -> Option<String> {
        let signal = self.signal.result.as_ref()?;
        let mut issues = Vec::new();
        if signal.feedback {
            issues.push("feedback");
        }
        if !signal.undefined_inputs.is_empty()
            || !signal.unresolved_inserts.is_empty()
            || !signal.unresolved_distributions.is_empty()
        {
            issues.push("unknown routes or wiring");
        }
        if !signal.rejected_sources.is_empty() {
            issues.push("unavailable sources");
        }
        let count = self.project.as_ref()?.sources.len();
        let info = if issues.is_empty() {
            "● active  ? possible  ! conflict".into()
        } else {
            issues.join(" / ")
        };
        Some(format!("{count} source(s) | {info}"))
    }
}
