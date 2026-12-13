use super::*;
use std::collections::BTreeMap;
use wirebay::document::Role;

type Relation = (UnitId, UnitId);

fn color(project: &Project, pal: &Palette, cable: &Cable) -> u32 {
    if let Some(slot) = cable.color {
        let palette = project
            .layout
            .device_palette
            .as_ref()
            .unwrap_or(&pal.devices);
        return palette[[5, 8, 7, 2][slot % 4]];
    }
    let doc = &project.document;
    let owner = match (doc.is_bay(cable.a.unit), doc.is_bay(cable.b.unit)) {
        (true, false) => cable.b.unit,
        (false, true) => cable.a.unit,
        (false, false) => {
            let a = doc.socket(&cable.a).is_some_and(|s| s.role == Role::Output);
            let b = doc.socket(&cable.b).is_some_and(|s| s.role == Role::Output);
            match (a, b) {
                (true, false) => cable.a.unit,
                (false, true) => cable.b.unit,
                _ => cable.a.unit.min(cable.b.unit),
            }
        }
        (true, true) => cable.a.unit.min(cable.b.unit),
    };
    let index = module_color_index(project, owner);
    pal.cables[index]
}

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
            draw(f, cam, pal, project, cable, false, side);
        }
    }
    for ((a, b), links) in groups {
        let expanded = project.layout.unfolded.contains(&a)
            || project.layout.unfolded.contains(&b)
            || links.iter().any(|(id, _)| Some(*id) == selected_id);
        if links.len() > 1 && !expanded {
            let (_, cable) = links[0];
            draw(f, cam, pal, project, cable, false, side);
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
                    draw(f, cam, pal, project, cable, false, side);
                }
            }
        }
    }
    if let Some(id) = selected_id {
        if let Some(cable) = project.document.cables.get(&id) {
            draw(f, cam, pal, project, cable, true, side);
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
    cable: &Cable,
    highlight: bool,
    side: Side,
) {
    let Some(start) = anchor(project, &cable.a, side) else {
        return;
    };
    let color = color(project, pal, cable);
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

    #[test]
    fn explicit_cable_color_uses_document_device_palette_not_ui_theme() {
        let mut project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let theme = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../config/theme.json"),
        )
        .unwrap();
        let cable_file = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../config/cables/wbcables_classic.json"),
        )
        .unwrap();
        let pal = Palette::load(&theme, &cable_file).unwrap();
        let id = *project.document.cables.keys().next().unwrap();
        project.document.cables.get_mut(&id).unwrap().color = Some(1);
        project.layout.device_palette = Some([0x123456; 10]);
        assert_eq!(
            color(&project, &pal, &project.document.cables[&id]),
            0x123456
        );
        assert_eq!(pal.cables.len(), 10);
    }
}
