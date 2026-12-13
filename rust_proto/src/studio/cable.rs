use super::*;
use std::collections::BTreeMap;

type Relation = (UnitId, UnitId);

fn relation(project: &Project, id: u32, cable: &Cable, side: Side) -> Option<Relation> {
    let doc = &project.document;
    if cable.a.is_front() != (side == Side::Front)
        || cable.b.is_front() != (side == Side::Front)
        || cable.third_end().is_some()
        || doc.multipair_for(id).is_some()
        || cable.a.unit == cable.b.unit
    {
        return None;
    }
    let (a, b) = (cable.a.unit, cable.b.unit);
    Some((a.min(b), a.max(b)))
}

pub(super) fn draw_all(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    selected: Option<&End>,
    side: Side,
) {
    let selected_id = selected.and_then(|end| project.document.attached(end));
    let mut groups: BTreeMap<Relation, Vec<(u32, &Cable)>> = BTreeMap::new();
    for (&id, cable) in &project.document.cables {
        if let Some(key) = relation(project, id, cable, side) {
            groups.entry(key).or_default().push((id, cable));
        } else if Some(id) != selected_id {
            draw(f, cam, pal, project, (id, cable), false, side);
        }
    }
    for ((a, b), links) in groups {
        let expanded = project.layout.unfolded.contains(&a)
            || project.layout.unfolded.contains(&b)
            || links.iter().any(|(id, _)| Some(*id) == selected_id);
        if links.len() > 1 && !expanded {
            let (id, cable) = links[0];
            draw(f, cam, pal, project, (id, cable), false, side);
            if let (Some(start), Some(end)) = (
                anchor(project, &cable.a, side),
                anchor(project, &cable.b, side),
            ) {
                let center = cam.point(
                    (start.0 + end.0) as f64 / 2.,
                    (start.1 + end.1) as f64 / 2. + 22.,
                );
                if layout::contains(cam.viewport, center) {
                    p::screen_text(
                        f,
                        center.0 - 10,
                        center.1 - 7,
                        &format!("×{}", links.len()),
                        Face::Micro,
                        38,
                        pal.text,
                    );
                }
            }
        } else {
            for (id, cable) in links {
                if Some(id) != selected_id {
                    draw(f, cam, pal, project, (id, cable), false, side);
                }
            }
        }
    }
    if let Some(id) = selected_id {
        if let Some(cable) = project.document.cables.get(&id) {
            draw(f, cam, pal, project, (id, cable), true, side);
        }
    }
}

pub(super) fn anchor(project: &Project, end: &End, side: Side) -> Option<(i32, i32)> {
    if end.is_front() != (side == Side::Front) {
        return None;
    }
    let doc = &project.document;
    for (unit, row) in layout::racks(project)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free(project))
    {
        if unit != end.unit {
            continue;
        }
        let mut position = None;
        ports(doc, end.unit, row, side, |socket, point| {
            if socket.id == end.socket {
                position = Some(point);
            }
        });
        return position;
    }
    None
}

pub(super) fn draw(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    (id, cable): (u32, &Cable),
    highlight: bool,
    side: Side,
) {
    let Some(start) = anchor(project, &cable.a, side) else {
        return;
    };
    let color = pal.cables[cable.color.unwrap_or(id as usize) % pal.cables.len()];
    for other in [Some(&cable.b), cable.third_end()].into_iter().flatten() {
        let Some(finish) = anchor(project, other, side) else {
            continue;
        };
        let extent = Rect {
            x: start.0.min(finish.0) - 60,
            y: start.1.min(finish.1) - 60,
            w: (start.0 - finish.0).abs() + 120,
            h: (start.1 - finish.1).abs() + 120,
        };
        if !cam.visible(extent) {
            continue;
        }
        let drop = start.1.max(finish.1) + 42;
        p::curve(
            f,
            cam,
            [start, (start.0, drop), (finish.0, drop), finish],
            if highlight { 3 } else { 2 },
            color,
            if highlight { pal.text } else { pal.border },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_relations_group_only_plain_physical_cables_on_the_same_face() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let mut counts = BTreeMap::new();
        for (&id, cable) in &project.document.cables {
            if let Some(key) = relation(&project, id, cable, Side::Rear) {
                *counts.entry(key).or_insert(0_usize) += 1;
            }
            assert!(relation(&project, id, cable, Side::Front).is_none());
        }
        assert!(counts.values().any(|&count| count >= 4));
    }
}
