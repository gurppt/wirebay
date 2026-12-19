use super::*;

pub(super) struct CordEdit {
    records: cable_edits::CableRecords,
    drawings: cable_edits::Drawings,
    label: String,
    ports: [Option<End>; 2],
}

impl CordEdit {
    pub fn cables(&self) -> impl Iterator<Item = &wirebay::document::Cable> {
        self.records.iter().filter_map(|(_, cable)| cable.as_ref())
    }
}

impl State {
    pub(super) fn edit_mode(&mut self, pair: usize) {
        let (Some(p), Some(unit)) = (self.project.as_mut(), self.unit) else {
            return;
        };
        let doc = &mut p.document;
        let Some(wiring) = doc.bay_wiring(unit) else {
            return;
        };
        let choices = wiring.normal_modes();
        if choices.is_empty() {
            self.status = "MODE FIXED / NOT EDITABLE".into();
            return;
        }
        let before = doc.normal_mode(unit, pair);
        let next_mode = before
            .and_then(|m| choices.iter().position(|&v| v == m))
            .map_or(choices[0], |index| choices[(index + 1) % choices.len()]);
        let after = Some(next_mode);
        if !doc.set_normal_mode(unit, pair, after) {
            return;
        }
        self.push_edit(Edit::Mode(ModeChange {
            unit,
            pair,
            before,
            after,
        }));
        self.refresh_bay();
        self.status = format!(
            "MODE {pair:02}: {} → {} | UNSAVED / CTRL Z UNDO",
            before.map_or("?", NormalMode::abbreviation),
            next_mode.abbreviation()
        );
    }

    pub(super) fn push_edit(&mut self, edit: Edit) {
        if edit.affects_signal() {
            self.signal.result = None;
        }
        self.history.push(edit);
    }

    pub(super) fn record_cables(
        &mut self,
        records: cable_edits::CableRecords,
        label: String,
        ports: [Option<End>; 2],
    ) {
        let project = self.project.as_mut().expect("cable edits have a document");
        let drawings =
            cable_edits::remove_orphan_drawings(&project.document, &mut project.layout.routes);
        self.push_edit(Edit::Cords(CordEdit {
            records,
            drawings,
            label,
            ports,
        }));
    }

    pub(super) fn patch_ports(&mut self, from: End, to: End) {
        let Some(p) = self.project.as_mut() else {
            return;
        };
        let doc = &mut p.document;
        if from == to {
            self.status = "DRAG CANCELLED".into();
            return;
        }
        let previous = doc.attached(&from).map(|id| doc.cables[&id].clone());
        match doc.drop_end(&from, to.clone()) {
            Ok(id) => {
                let repatched = previous.is_some();
                self.record_cables(
                    vec![(id, previous)],
                    format!("CABLE #{id}"),
                    [Some(from), Some(to.clone())],
                );
                self.selected_port = Some(to);
                self.refresh_bay();
                self.status = format!(
                    "CABLE #{id} {} / UNSAVED | CTRL Z UNDO",
                    if repatched { "REPATCHED" } else { "CREATED" }
                );
            }
            Err(error) => self.status = format!("PATCH REJECTED: {error}"),
        }
    }

    pub(super) fn disconnect(&mut self, from: End) {
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let doc = &mut project.document;
        let Some(id) = doc.attached(&from) else {
            self.status = "FREE PORT / NOTHING TO DISCONNECT".into();
            return;
        };
        let cable = doc.cables.remove(&id);
        self.record_cables(
            vec![(id, cable)],
            format!("CABLE #{id}"),
            [Some(from.clone()), Some(from.clone())],
        );
        self.selected_port = Some(from);
        self.refresh_bay();
        self.status = format!("CABLE #{id} DISCONNECTED / UNSAVED | CTRL Z UNDO");
    }

    pub(super) fn delete_modules(&mut self) {
        if !self.overview || self.selected_units.is_empty() {
            return;
        }
        let project = self.project.as_mut().expect("canvas has document");
        let units: Vec<_> = self.selected_units.iter().copied().collect();
        match project.remove_modules(&units) {
            Ok(removed) => {
                self.status = format!("{} MODULE(S) REMOVED / CTRL Z UNDO", units.len());
                self.push_edit(Edit::Units {
                    units,
                    removed: Some(removed),
                    added: false,
                });
                self.selected_units.clear();
                self.selected_port = None;
                self.refresh_bay();
            }
            Err(error) => self.status = format!("REMOVE FAILED: {error}"),
        }
    }

    pub(super) fn step_edit(&mut self, redo: bool) {
        let Some(mut entry) = self.history.take(redo) else {
            self.status = "NOTHING TO UNDO / REDO".into();
            return;
        };
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let doc = &mut project.document;
        let outcome = match &mut entry {
            Edit::Sources(other) => {
                std::mem::swap(other, &mut project.sources);
                Ok(())
            }
            Edit::Stock {
                spec,
                before,
                after,
            } => {
                let (expected, value) = if redo {
                    (*before, *after)
                } else {
                    (*after, *before)
                };
                if doc.owned_stock(spec) == expected {
                    doc.set_stock(spec.clone(), value)
                } else {
                    Err("stock changed outside history")
                }
            }
            Edit::Definition {
                unit,
                before,
                after,
            } => {
                let (expected, next) = if redo {
                    (before, after)
                } else {
                    (after, before)
                };
                if doc.device(*unit) != Some(expected.as_ref()) {
                    Err("module definition changed outside history")
                } else {
                    doc.apply_definition(*unit, next.as_ref().clone())
                        .map_err(|_| "module definition is no longer valid")
                }
            }
            Edit::Mode(mode) => {
                let expected = if redo { mode.before } else { mode.after };
                let value = if redo { mode.after } else { mode.before };
                if doc.normal_mode(mode.unit, mode.pair) == expected
                    && doc.set_normal_mode(mode.unit, mode.pair, value)
                {
                    Ok(())
                } else {
                    Err("mode changed outside history")
                }
            }
            Edit::Cords(change) => {
                (change.records, change.drawings) = cable_edits::swap(
                    doc,
                    &mut project.layout.routes,
                    std::mem::take(&mut change.records),
                    std::mem::take(&mut change.drawings),
                );
                Ok(())
            }
            Edit::Multipair { id, before, after } => {
                let (expected, value) = if redo {
                    (before, after)
                } else {
                    (after, before)
                };
                if doc.multipairs().get(id) != expected.as_ref() {
                    Err("multipair changed outside history")
                } else {
                    doc.swap_multipair(*id, value.clone())
                        .map(|_| ())
                        .map_err(|_| "multipair is no longer valid")
                }
            }
            Edit::MoveRack { .. } | Edit::Arrange { .. } => {
                entry.apply_placement(&mut project.layout, redo)
            }
            Edit::Unfold { before, after } => {
                if before.iter().any(|(unit, unfolded)| {
                    project.layout.unfolded.contains(unit) != if redo { *unfolded } else { *after }
                }) {
                    Err("relation visibility changed outside history")
                } else {
                    for &(unit, unfolded) in before.iter() {
                        if if redo { *after } else { unfolded } {
                            project.layout.unfolded.insert(unit);
                        } else {
                            project.layout.unfolded.remove(&unit);
                        }
                    }
                    Ok(())
                }
            }
            Edit::Units {
                units,
                removed,
                added,
            } => {
                if redo != *added {
                    project
                        .remove_modules(units)
                        .map(|record| *removed = Some(record))
                } else {
                    let record = removed.take().expect("undo has the removed modules");
                    project.restore_modules(record).map_err(|record| {
                        *removed = Some(record);
                        "module or cable conflicts with the current project"
                    })
                }
            }
        };
        if let Err(error) = outcome {
            self.history.put(redo, entry);
            self.status = format!("UNDO / REDO FAILED: {error}");
            return;
        }
        let description = match &entry {
            Edit::Sources(_) => format!("{} TEST SOURCE(S)", project.sources.len()),
            Edit::Stock { spec, .. } => format!("STOCK {}", spec.label()),
            Edit::Definition { unit, .. } => format!("MODULE {}", project.document.alias(*unit)),
            Edit::Mode(mode) => format!("MODE {}", mode.pair),
            Edit::Cords(change) => {
                self.selected_port = change.ports[usize::from(redo)].clone();
                change.label.clone()
            }
            Edit::Multipair { id, .. } => format!("MP{id:02}"),
            Edit::MoveRack { id, .. } => format!("RACK {id}"),
            Edit::Arrange { positions, .. } => format!("{} MODULE(S)", positions.len()),
            Edit::Unfold { before, .. } => format!("RELATIONS / {} MODULE(S)", before.len()),
            Edit::Units { units, added, .. } => {
                self.selected_units.clear();
                if redo == *added {
                    self.selected_units.extend(units.iter().copied());
                }
                self.selected_port = None;
                format!(
                    "{} {} MODULE(S)",
                    if *added { "ADD" } else { "REMOVE" },
                    units.len()
                )
            }
        };
        if entry.affects_signal() {
            self.signal.result = None;
        }
        self.history.put(!redo, entry);
        self.refresh_bay();
        self.wiring.clear();
        if let Some(matrix) = &mut self.matrix {
            matrix.reset_preview();
        }
        self.status = format!(
            "{} / {}{}",
            description,
            if redo { "REDO" } else { "UNDO" },
            if self.modified() { " / UNSAVED" } else { "" }
        );
    }
}

impl Edit {
    fn affects_signal(&self) -> bool {
        matches!(
            self,
            Self::Sources(_)
                | Self::Definition { .. }
                | Self::Cords(_)
                | Self::Mode(_)
                | Self::Units { .. }
        )
    }
}
