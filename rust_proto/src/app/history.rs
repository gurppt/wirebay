use super::*;

impl State {
    pub(super) fn toggle_fold(&mut self) {
        let Some(unit) = self.selected_port.as_ref().map(|end| end.unit) else {
            self.status = "SELECT A PORT TO FOLD / UNFOLD ITS RELATIONS".into();
            return;
        };
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let before = project.layout.unfolded.contains(&unit);
        if before {
            project.layout.unfolded.remove(&unit);
        } else {
            project.layout.unfolded.insert(unit);
        }
        let name = project.document.alias(unit).to_owned();
        self.push_edit(Edit::Unfold { unit, before });
        self.exit_armed = false;
        self.status = format!(
            "MODULE {} RELATIONS {} / CTRL Z UNDO",
            name,
            if before { "FOLDED" } else { "UNFOLDED" }
        );
    }

    pub(super) fn move_rack(&mut self, id: u32, start: (i32, i32), end: (i32, i32)) {
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let (a, b) = (
            studio::world_point(self.cam, start),
            studio::world_point(self.cam, end),
        );
        let Some(frame) = project.layout.frames.get_mut(&id) else {
            return;
        };
        if frame.locked {
            return;
        }
        let Some(rack) = frame.rack.as_mut() else {
            return;
        };
        let before = rack.origin;
        let limit = i32::MAX / 4;
        let after = [
            (before[0] + b.0 - a.0).clamp(-limit, limit),
            (before[1] + b.1 - a.1).clamp(-limit, limit),
        ];
        if before == after {
            return;
        }
        rack.origin = after;
        self.push_edit(Edit::MoveRack { id, before, after });
        self.exit_armed = false;
        self.status = format!("RACK {id} MOVED / UNSAVED | CTRL Z UNDO");
    }

    pub(super) fn move_unit(&mut self, unit: UnitId, start: (i32, i32), end: (i32, i32)) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let source = project
            .layout
            .frames
            .iter()
            .find(|(_, frame)| frame.members.contains(&unit))
            .map(|(&id, frame)| (id, frame));
        if source.is_some_and(|(_, frame)| frame.locked || frame.rack.is_none()) {
            self.status = "LOCKED / NON-RACK FRAME: MOVE IN FULL EDITOR".into();
            return;
        }
        let target = studio::rack_at(project, self.cam, end);
        let Some(rect) = studio::unit_rect(project, unit) else {
            return;
        };
        let (a, b) = (
            studio::world_point(self.cam, start),
            studio::world_point(self.cam, end),
        );
        let before_id = source.map(|(id, _)| id);
        let affected: Vec<_> = project
            .layout
            .frames
            .iter()
            .filter(|(&id, _)| Some(id) == before_id || Some(id) == target)
            .map(|(&id, frame)| (id, frame.clone()))
            .collect();
        let old_position = project
            .layout
            .rear
            .get(&unit)
            .map(|p| p.position)
            .unwrap_or([f64::from(rect.x), f64::from(rect.y)]);
        let insert_before = target.and_then(|id| studio::insert_before(project, id, b));
        let Some(project) = self.project.as_mut() else {
            return;
        };
        if let Some(id) = before_id {
            let frame = &mut project.layout.frames.get_mut(&id).unwrap();
            frame.members.remove(&unit);
            frame
                .rack
                .as_mut()
                .unwrap()
                .order
                .retain(|member| *member != unit);
        }
        let mut new_position = old_position;
        if let Some(id) = target {
            let frame = &mut project.layout.frames.get_mut(&id).unwrap();
            frame.members.insert(unit);
            let order = &mut frame.rack.as_mut().unwrap().order;
            let index = insert_before
                .and_then(|before| order.iter().position(|&id| id == before))
                .unwrap_or(order.len());
            order.insert(index, unit);
        } else {
            let limit = f64::from(i32::MAX) / 4.;
            new_position = [
                f64::from(rect.x + b.0 - a.0).clamp(-limit, limit),
                f64::from(rect.y + b.1 - a.1).clamp(-limit, limit),
            ];
            if let Some(placement) = project.layout.rear.get_mut(&unit) {
                placement.position = new_position;
            }
        }
        let after: Vec<_> = affected
            .iter()
            .map(|(id, _)| (*id, project.layout.frames[id].clone()))
            .collect();
        if affected == after && old_position == new_position {
            return;
        }
        self.push_edit(Edit::Arrange {
            unit,
            before: affected,
            after,
            old_position,
            new_position,
        });
        self.exit_armed = false;
        self.status = "MODULE MOVED / UNSAVED | CTRL Z UNDO".into();
    }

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

    fn push_edit(&mut self, edit: Edit) {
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
                    Edit::Create {
                        id,
                        cable: doc.cables[&id].clone(),
                    }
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
        if doc.multipair_for(id).is_some()
            || cable.insert_y.is_some()
            || cable.distribution_y.is_some()
        {
            self.status = "ASSEMBLY: DISCONNECT IN FULL EDITOR".into();
            return;
        }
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

    pub(super) fn step_edit(&mut self, redo: bool) {
        let entry = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        let Some(entry) = entry else {
            self.status = "NOTHING TO UNDO / REDO".into();
            return;
        };
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let doc = &mut project.document;
        let outcome = match &entry {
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
            Edit::Create { id, cable } => {
                if redo {
                    if doc.cables.contains_key(id) || doc.validate_drop(&cable.a, &cable.b).is_err()
                    {
                        Err("new cable no longer valid")
                    } else {
                        doc.cables.insert(*id, cable.clone());
                        Ok(())
                    }
                } else if doc.cables.get(id) == Some(cable) {
                    doc.cables.remove(id);
                    Ok(())
                } else {
                    Err("new cable changed outside history")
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
                    || doc.validate_drop(&cable.a, &cable.b).is_err()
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
            Edit::MoveRack { id, before, after } => {
                let expected = if redo { before } else { after };
                let next = if redo { after } else { before };
                match project
                    .layout
                    .frames
                    .get_mut(id)
                    .and_then(|frame| frame.rack.as_mut())
                {
                    Some(rack) if rack.origin == *expected => {
                        rack.origin = *next;
                        Ok(())
                    }
                    _ => Err("rack changed outside history"),
                }
            }
            Edit::Arrange {
                unit,
                before,
                after,
                old_position,
                new_position,
            } => {
                let (expected, next, old, new) = if redo {
                    (before, after, old_position, new_position)
                } else {
                    (after, before, new_position, old_position)
                };
                let consistent = expected
                    .iter()
                    .all(|(id, frame)| project.layout.frames.get(id) == Some(frame))
                    && project
                        .layout
                        .rear
                        .get(unit)
                        .is_some_and(|p| p.position == *old);
                if consistent {
                    for (id, frame) in next {
                        project.layout.frames.insert(*id, frame.clone());
                    }
                    project.layout.rear.get_mut(unit).unwrap().position = *new;
                    Ok(())
                } else {
                    Err("module placement changed outside history")
                }
            }
            Edit::Unfold { unit, before } => {
                let expected = if redo { *before } else { !*before };
                let next = if redo { !*before } else { *before };
                if project.layout.unfolded.contains(unit) != expected {
                    Err("relation visibility changed outside history")
                } else {
                    if next {
                        project.layout.unfolded.insert(*unit);
                    } else {
                        project.layout.unfolded.remove(unit);
                    }
                    Ok(())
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
            Edit::Create { id, cable } => {
                self.selected_port = Some(if redo {
                    cable.b.clone()
                } else {
                    cable.a.clone()
                });
                format!("CABLE #{id}")
            }
            Edit::Disconnect { id, cable, .. } => {
                self.selected_port = Some(cable.a.clone());
                format!("CABLE #{id}")
            }
            Edit::MoveRack { id, .. } => format!("RACK {id}"),
            Edit::Arrange { unit, .. } => format!("MODULE {}", project.document.alias(*unit)),
            Edit::Unfold { unit, .. } => format!("RELATIONS {}", project.document.alias(*unit)),
        };
        if redo {
            self.undo.push_back(entry);
        } else {
            self.redo.push(entry);
        }
        self.refresh_bay();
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
