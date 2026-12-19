use super::*;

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
        self.exit_armed = false;
        self.status = format!(
            "MODE {pair:02}: {} → {} | UNSAVED / CTRL Z UNDO",
            before.map_or("?", NormalMode::abbreviation),
            next_mode.abbreviation()
        );
    }

    pub(super) fn push_edit(&mut self, edit: Edit) {
        if self.undo.len() == 32 {
            self.undo.pop_front();
        }
        self.undo.push_back(edit);
        self.redo.clear();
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
        let previous = doc.attached(&from);
        match doc.drop_end(&from, to.clone()) {
            Ok(id) => {
                let edit = if previous.is_some() {
                    Edit::Repatch {
                        id,
                        from,
                        to: to.clone(),
                    }
                } else {
                    Edit::Create(vec![(id, doc.cables[&id].clone())])
                };
                self.push_edit(edit);
                self.selected_port = Some(to);
                self.refresh_bay();
                self.exit_armed = false;
                self.status = format!(
                    "CABLE #{id} {} / UNSAVED | CTRL Z UNDO",
                    if previous.is_some() {
                        "REPATCHED"
                    } else {
                        "CREATED"
                    }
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
        let cable = doc.cables[&id].clone();
        let routes = project
            .layout
            .routes
            .iter()
            .filter(|((cable_id, _), _)| *cable_id == id)
            .map(|(key, drawing)| (*key, drawing.clone()))
            .collect();
        project
            .layout
            .routes
            .retain(|(cable_id, _), _| *cable_id != id);
        doc.cables.remove(&id);
        self.push_edit(Edit::Disconnect { id, cable, routes });
        self.selected_port = Some(from);
        self.refresh_bay();
        self.exit_armed = false;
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
                self.push_edit(Edit::Remove {
                    units,
                    removed: Some(removed),
                });
                self.selected_units.clear();
                self.selected_port = None;
                self.refresh_bay();
            }
            Err(error) => self.status = format!("REMOVE FAILED: {error}"),
        }
    }

    pub(super) fn step_edit(&mut self, redo: bool) {
        let entry = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        let Some(mut entry) = entry else {
            self.status = "NOTHING TO UNDO / REDO".into();
            return;
        };
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let doc = &mut project.document;
        let outcome = match &mut entry {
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
            Edit::Repatch { id, from, to } => {
                let (source, dest) = if redo { (from, to) } else { (to, from) };
                if doc.attached(source) != Some(*id) {
                    Err("cable changed outside history")
                } else {
                    doc.drop_end(source, dest.clone()).map(|_| ())
                }
            }
            Edit::Create(entries) => {
                if redo {
                    if entries.iter().any(|(id, cable)| {
                        doc.cables.contains_key(id)
                            || cable.ends().any(|end| doc.occupied(end))
                            || doc.validate_drop(&cable.a, &cable.b).is_err()
                    }) {
                        Err("new cable no longer valid")
                    } else {
                        doc.cables.extend(entries.iter().cloned());
                        Ok(())
                    }
                } else if entries
                    .iter()
                    .all(|(id, cable)| doc.cables.get(id) == Some(cable))
                {
                    for (id, _) in entries {
                        doc.cables.remove(id);
                    }
                    Ok(())
                } else {
                    Err("new cable changed outside history")
                }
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
            Edit::Disconnect { id, cable, routes } => {
                if redo {
                    if doc.cables.get(id) != Some(cable) {
                        Err("cable changed outside history")
                    } else {
                        doc.cables.remove(id);
                        for (key, _) in routes {
                            project.layout.routes.remove(key);
                        }
                        Ok(())
                    }
                } else if doc.cables.contains_key(id)
                    || cable
                        .ends()
                        .any(|end| doc.socket(end).is_none() || doc.occupied(end))
                    || routes
                        .iter()
                        .any(|(key, _)| project.layout.routes.contains_key(key))
                {
                    Err("disconnected cable cannot be restored")
                } else {
                    doc.cables.insert(*id, cable.clone());
                    project.layout.routes.extend(routes.iter().cloned());
                    Ok(())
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
            Edit::Remove { units, removed } => {
                if redo {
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
            if redo {
                self.redo.push(entry);
            } else {
                self.undo.push_back(entry);
            }
            self.status = format!("UNDO / REDO FAILED: {error}");
            return;
        }
        let description = match &entry {
            Edit::Mode(mode) => format!("MODE {}", mode.pair),
            Edit::Repatch { id, from, to } => {
                self.selected_port = Some(if redo { to.clone() } else { from.clone() });
                format!("CABLE #{id}")
            }
            Edit::Create(entries) => {
                if let [(id, cable)] = entries.as_slice() {
                    self.selected_port = Some(if redo {
                        cable.b.clone()
                    } else {
                        cable.a.clone()
                    });
                    format!("CABLE #{id}")
                } else {
                    self.selected_port = None;
                    format!("{} CABLES", entries.len())
                }
            }
            Edit::Multipair { id, .. } => format!("MP{id:02}"),
            Edit::Disconnect { id, cable, .. } => {
                self.selected_port = Some(cable.a.clone());
                format!("CABLE #{id}")
            }
            Edit::MoveRack { id, .. } => format!("RACK {id}"),
            Edit::Arrange { positions, .. } => format!("{} MODULE(S)", positions.len()),
            Edit::Unfold { before, .. } => format!("RELATIONS / {} MODULE(S)", before.len()),
            Edit::Remove { units, .. } => {
                self.selected_units.clear();
                if !redo {
                    self.selected_units.extend(units.iter().copied());
                }
                self.selected_port = None;
                format!("REMOVE {} MODULE(S)", units.len())
            }
        };
        if redo {
            self.undo.push_back(entry);
        } else {
            self.redo.push(entry);
        }
        self.refresh_bay();
        self.wiring.clear();
        self.exit_armed = false;
        self.status = format!(
            "{} / {}{}",
            description,
            if redo { "REDO" } else { "UNDO" },
            if self.modified() { " / UNSAVED" } else { "" }
        );
    }

    pub(super) fn save_copy(&mut self) {
        let (Some(project), Some(path)) = (&self.project, &self.save_as) else {
            self.status = "SAVE NEEDS --save-as /NEW/PATH (NO OVERWRITE)".into();
            return;
        };
        if !self.modified() {
            self.status = "NO CHANGES TO SAVE".into();
            return;
        }
        let replace = self.saved_copy.is_some();
        if let Some(baseline) = &self.saved_copy {
            match std::fs::read(path) {
                Ok(bytes) if &bytes == baseline => {}
                Ok(_) => {
                    self.status = "SAVE REFUSED: COPY CHANGED OUTSIDE WIREBAY".into();
                    return;
                }
                Err(error) => {
                    self.status = format!("SAVE REFUSED: CANNOT CHECK COPY: {error}");
                    return;
                }
            }
        }
        match project.save(path, replace) {
            Ok(()) => match std::fs::read(path) {
                Ok(bytes) => {
                    self.saved_copy = Some(bytes);
                    self.saved_revision = project.revision().ok();
                    self.status = format!("SAVED COPY: {}", path.display());
                    self.exit_armed = false;
                }
                Err(error) => {
                    self.status = format!("SAVED BUT COPY CANNOT BE READ BACK: {error}");
                }
            },
            Err(error) => self.status = format!("SAVE FAILED (SOURCE UNTOUCHED): {error}"),
        }
    }

    pub(super) fn may_exit(&mut self) -> bool {
        if self.modified() && !self.exit_armed {
            self.status = "UNSAVED EDITS: CTRL S SAVE COPY / Q AGAIN DISCARD SESSION".into();
            self.exit_armed = true;
            false
        } else {
            true
        }
    }
}
