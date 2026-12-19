use super::*;
use paint::Rect;
use std::collections::{BTreeMap, BTreeSet};
use wirebay::document::project::ProjectLayout;

#[derive(Clone, Copy)]
pub(super) enum Moving {
    Rack(u32),
    Module(UnitId),
}

pub(super) struct Preview {
    target: Moving,
    start: (i32, i32),
    origins: Vec<(UnitId, Rect)>,
    pub(super) layout: ProjectLayout,
    pub(super) lifted: Vec<(UnitId, Rect)>,
    pub(super) destination: Option<u32>,
    pub(super) conflict: bool,
    edit: Option<Edit>,
}

impl Edit {
    pub(super) fn apply_placement(
        &self,
        layout: &mut ProjectLayout,
        forward: bool,
    ) -> Result<(), &'static str> {
        match self {
            Self::MoveRack { id, before, after } => {
                let (expected, next) = if forward {
                    (before, after)
                } else {
                    (after, before)
                };
                let rack = layout
                    .frames
                    .get_mut(id)
                    .and_then(|frame| frame.rack.as_mut())
                    .filter(|rack| rack.origin == *expected)
                    .ok_or("rack changed outside history")?;
                rack.origin = *next;
            }
            Self::Arrange {
                positions,
                before,
                after,
            } => {
                let (expected, next, old, new) = if forward {
                    (before, after, 1, 2)
                } else {
                    (after, before, 2, 1)
                };
                let position = |change: &(UnitId, [f64; 2], [f64; 2]), side| {
                    if side == 1 {
                        change.1
                    } else {
                        change.2
                    }
                };
                if expected
                    .iter()
                    .any(|(id, frame)| layout.frames.get(id) != Some(frame))
                    || positions.iter().any(|change| {
                        layout.rear.get(&change.0).map(|p| p.position)
                            != Some(position(change, old))
                    })
                {
                    return Err("module placement changed outside history");
                }
                layout.frames.extend(next.iter().cloned());
                for change in positions {
                    layout.rear.get_mut(&change.0).unwrap().position = position(change, new);
                }
            }
            _ => unreachable!("only placement edits are applied to a layout"),
        }
        Ok(())
    }
}

impl State {
    pub(super) fn placement_view<'a>(&'a self, project: &'a Project) -> studio::PlacementView<'a> {
        studio::PlacementView {
            layout: self
                .preview
                .as_ref()
                .map_or(&project.layout, |preview| &preview.layout),
            lifted: self.preview.as_ref().map_or(&[], |preview| &preview.lifted),
            destination: self
                .preview
                .as_ref()
                .and_then(|preview| preview.destination),
            moving_rack: self
                .preview
                .as_ref()
                .and_then(|preview| match preview.target {
                    Moving::Rack(id) => Some(id),
                    Moving::Module(_) => None,
                }),
            conflict: self
                .preview
                .as_ref()
                .is_some_and(|preview| preview.conflict),
        }
    }

    pub(super) fn begin_preview(&mut self, target: Moving, start: (i32, i32)) {
        let Some(project) = &self.project else { return };
        let origins = match target {
            Moving::Rack(_) => Vec::new(),
            Moving::Module(unit) => {
                let singleton = BTreeSet::from([unit]);
                let selected = if self.selected_units.contains(&unit) {
                    &self.selected_units
                } else {
                    &singleton
                };
                studio::unit_rects(project)
                    .into_iter()
                    .filter(|(id, _)| selected.contains(id))
                    .collect()
            }
        };
        self.preview = Some(Preview {
            target,
            start,
            origins,
            layout: project.layout.clone(),
            lifted: Vec::new(),
            destination: None,
            conflict: false,
            edit: None,
        });
    }

    pub(super) fn preview_move(&mut self, end: (i32, i32)) {
        let destination_cam = self.projection_at(end).map(|pane| pane.camera);
        let (Some(project), Some(preview)) = (&self.project, &mut self.preview) else {
            return;
        };
        if let Some(old) = preview.edit.take() {
            old.apply_placement(&mut preview.layout, false)
                .expect("preview owns its layout");
        }
        let a = studio::world_point(self.cam, preview.start);
        let end_cam = destination_cam.unwrap_or(self.cam);
        let b = studio::world_point(end_cam, end);
        let translate = |x: i32, from: i32, to: i32, limit: i32| {
            x.saturating_add(to.saturating_sub(from))
                .clamp(-limit, limit)
        };
        preview.destination = None;
        preview.conflict = destination_cam.is_none();
        preview.lifted.clear();
        let edit = match preview.target {
            Moving::Rack(id) => {
                let frame = &project.layout.frames[&id];
                let before = frame.rack.as_ref().unwrap().origin;
                let delta =
                    |a, b| ((f64::from(b) - f64::from(a)) / studio::PLACEMENT_SCALE).round() as i32;
                let limit = i32::MAX / 4;
                let after = [
                    translate(before[0], 0, delta(a.0, b.0), limit),
                    translate(before[1], 0, delta(a.1, b.1), limit),
                ];
                preview.conflict |= frame.locked;
                Edit::MoveRack { id, before, after }
            }
            Moving::Module(_) => {
                preview.destination = studio::rack_at(project, end_cam, end);
                preview
                    .lifted
                    .extend(preview.origins.iter().map(|&(id, rect)| {
                        (
                            id,
                            Rect {
                                x: translate(rect.x, a.0, b.0, i32::MAX / 2),
                                y: translate(rect.y, a.1, b.1, i32::MAX / 2),
                                ..rect
                            },
                        )
                    }));
                let Some(edit) = arrange(project, preview, b) else {
                    preview.conflict = true;
                    return;
                };
                edit
            }
        };
        edit.apply_placement(&mut preview.layout, true)
            .expect("placement is planned from original");
        preview.conflict |= studio::placement_conflicts(
            project,
            &preview.layout,
            match preview.target {
                Moving::Rack(id) => Some(id),
                Moving::Module(_) => None,
            },
            &preview.lifted,
            preview.destination,
        );
        preview.edit = Some(edit);
    }

    pub(super) fn finish_preview(&mut self, end: (i32, i32)) {
        self.preview_move(end);
        let Some(preview) = self.preview.take() else {
            return;
        };
        if preview.conflict {
            self.status = "DROP BLOCKED / POSITION UNCHANGED".into();
            return;
        }
        let Some(edit) = preview.edit else { return };
        let changed = match &edit {
            Edit::MoveRack { before, after, .. } => before != after,
            Edit::Arrange {
                before,
                after,
                positions,
            } => before != after || positions.iter().any(|(_, a, b)| a != b),
            _ => unreachable!(),
        };
        if changed {
            let project = self.project.as_mut().unwrap();
            edit.apply_placement(&mut project.layout, true)
                .expect("document unchanged during drag");
            self.push_edit(edit);
            self.exit_armed = false;
            self.status = "PLACEMENT CHANGED / UNSAVED | CTRL Z UNDO".into();
        }
    }

    #[cfg(test)]
    pub(super) fn move_rack(&mut self, id: u32, start: (i32, i32), end: (i32, i32)) {
        self.begin_preview(Moving::Rack(id), start);
        self.finish_preview(end);
    }

    #[cfg(test)]
    pub(super) fn move_unit(&mut self, id: UnitId, start: (i32, i32), end: (i32, i32)) {
        self.begin_preview(Moving::Module(id), start);
        self.finish_preview(end);
    }

    pub(super) fn toggle_fold(&mut self) {
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let units: BTreeSet<_> = self
            .selected_units
            .iter()
            .copied()
            .chain(self.selected_port.iter().map(|end| end.unit))
            .chain(self.wiring.sources.iter().map(|end| end.unit))
            .collect();
        let before: Vec<_> = units
            .into_iter()
            .filter(|&unit| project.document.instance(unit).is_some())
            .map(|unit| (unit, project.layout.unfolded.contains(&unit)))
            .collect();
        if before.is_empty() {
            self.status = "SELECT A MODULE OR PORT TO FOLD / UNFOLD RELATIONS".into();
            return;
        }
        let after = before.iter().any(|&(_, unfolded)| !unfolded);
        for &(unit, _) in &before {
            if after {
                project.layout.unfolded.insert(unit);
            } else {
                project.layout.unfolded.remove(&unit);
            }
        }
        self.push_edit(Edit::Unfold { before, after });
        self.exit_armed = false;
        self.status = format!(
            "MODULE RELATIONS {} / CTRL Z UNDO",
            if after { "UNFOLDED" } else { "FOLDED" }
        );
    }
}

fn arrange(project: &Project, preview: &Preview, at: (i32, i32)) -> Option<Edit> {
    let units: BTreeSet<_> = preview.origins.iter().map(|&(id, _)| id).collect();
    let before: Vec<_> = project
        .layout
        .frames
        .iter()
        .filter(|(id, frame)| {
            Some(**id) == preview.destination || !frame.members.is_disjoint(&units)
        })
        .map(|(&id, frame)| (id, frame.clone()))
        .collect();
    let mut after: BTreeMap<_, _> = before.iter().cloned().collect();
    for frame in after.values_mut() {
        let rack = frame.rack.as_mut()?;
        if frame.locked || frame.folded {
            return None;
        }
        frame.members.retain(|unit| !units.contains(unit));
        rack.order.retain(|unit| !units.contains(unit));
    }
    if let Some(dest) = preview.destination {
        let frame = after.get_mut(&dest)?;
        let before = studio::insert_before(project, dest, frame, at);
        let rack = frame.rack.as_mut().unwrap();
        let index = before
            .and_then(|id| rack.order.iter().position(|&other| other == id))
            .unwrap_or(rack.order.len());
        rack.order
            .splice(index..index, preview.origins.iter().map(|&(id, _)| id));
        frame.members.extend(units);
    }
    let positions = preview
        .lifted
        .iter()
        .map(|&(id, rect)| {
            let old = project.layout.rear.get(&id)?.position;
            let new = if preview.destination.is_none() {
                [rect.x, rect.y].map(|value| f64::from(value) / studio::PLACEMENT_SCALE)
            } else {
                old
            };
            Some((id, old, new))
        })
        .collect::<Option<_>>()?;
    Some(Edit::Arrange {
        positions,
        before,
        after: after.into_iter().collect(),
    })
}
