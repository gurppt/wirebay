use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Wiring {
    pub sources: Vec<End>,
    pub targets: Vec<End>,
    start: Option<End>,
    skip_busy: bool,
}

impl Wiring {
    pub fn invalid_start(&self) -> Option<&End> {
        self.start.as_ref().filter(|_| self.targets.is_empty())
    }

    pub fn clear(&mut self) -> bool {
        let changed = !self.sources.is_empty() || self.start.is_some();
        self.sources.clear();
        self.targets.clear();
        self.start = None;
        changed
    }
}

impl State {
    pub(super) fn toggle_wiring_port(&mut self, port: End) {
        if let Some(index) = self.wiring.sources.iter().position(|end| *end == port) {
            self.wiring.sources.remove(index);
        } else {
            self.wiring.sources.push(port);
        }
        self.selected_port = self.wiring.sources.last().cloned();
        self.selected_units.clear();
        self.wiring.start = None;
        self.update_range();
    }

    pub(super) fn preview_range(&mut self, start: End) {
        self.wiring.start = Some(start);
        self.update_range();
    }

    pub(super) fn toggle_range_policy(&mut self) {
        self.wiring.skip_busy = !self.wiring.skip_busy;
        self.update_range();
    }

    fn update_range(&mut self) {
        self.wiring.targets.clear();
        let Some(project) = &self.project else { return };
        let count = self.wiring.sources.len();
        let policy = if self.wiring.skip_busy {
            "SKIP BUSY"
        } else {
            "CONTIGUOUS"
        };
        self.status = if let Some(start) = &self.wiring.start {
            match project
                .document
                .plan_range(&self.wiring.sources, start, self.wiring.skip_busy)
            {
                Ok((targets, skipped)) => {
                    self.wiring.targets = targets;
                    format!("{count} LINKS | {skipped} SKIPPED | ENTER CONNECT | G POLICY")
                }
                Err(error) => format!("{error} | {policy} | G POLICY"),
            }
        } else if count > 0 {
            format!("{count} PORTS | CLICK FIRST REAR BAY JACK | CTRL M MULTIPAIR")
        } else {
            "PORT SELECTION CLEARED".into()
        };
    }

    pub(super) fn commit_range(&mut self) {
        let (Some(project), Some(start)) = (&mut self.project, &self.wiring.start) else {
            return;
        };
        let doc = &mut project.document;
        match doc.connect_range(&self.wiring.sources, start, self.wiring.skip_busy) {
            Ok(ids) => {
                let count = ids.len();
                let created = ids
                    .into_iter()
                    .map(|id| (id, doc.cables[&id].clone()))
                    .collect();
                self.push_edit(Edit::Create(created));
                self.wiring.clear();
                self.selected_port = None;
                self.refresh_bay();
                self.status = format!("{count} CABLES CREATED | CTRL Z UNDO");
            }
            Err(error) => self.status = error.into(),
        }
    }

    pub(super) fn edit_assembly(&mut self, dissolve: bool) {
        let Some(project) = &mut self.project else {
            return;
        };
        let doc = &mut project.document;
        let ids: BTreeSet<_> = self
            .wiring
            .sources
            .iter()
            .chain(self.selected_port.iter())
            .filter_map(|end| doc.attached(end))
            .collect();
        let change = (|| {
            if dissolve {
                let first = *ids.first().ok_or("Select a multipair lane")?;
                let (id, pair) = doc.multipair_for(first).ok_or("Select a multipair lane")?;
                if ids.len() != pair.member_ids().filter(|id| ids.contains(id)).count() {
                    return Err("Selection spans more than one assembly".into());
                }
                Ok((id, None))
            } else {
                let id = doc.next_multipair()?;
                let mut pair = doc.propose_multipair(&ids)?;
                pair.name = format!("MP{id:02}");
                Ok((id, Some(pair)))
            }
        })();
        let result = change.and_then(|(id, after)| {
            let before = doc.swap_multipair(id, after.clone())?;
            Ok((id, Edit::Multipair { id, before, after }))
        });
        match result {
            Ok((id, edit)) => {
                self.push_edit(edit);
                self.wiring.clear();
                let action = if dissolve {
                    "DISSOLVED / LANES STILL CONNECTED"
                } else {
                    "ASSEMBLED"
                };
                self.status = format!("MP{id:02} {action} | CTRL Z UNDO");
            }
            Err(error) => self.status = error,
        }
    }
}
