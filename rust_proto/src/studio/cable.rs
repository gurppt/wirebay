use super::*;
use std::collections::BTreeMap;

type Relation = (UnitId, UnitId);

pub(super) fn color(project: &Project, pal: &Palette, cable: &Cable) -> u32 {
    if let Some(slot) = cable.color {
        let palette = project
            .layout
            .device_palette
            .as_ref()
            .unwrap_or(&pal.devices);
        return palette[[5, 8, 7, 2][slot % 4]];
    }
    let owner = project.document.cable_color_owner(cable);
    let index = module_color_index(project, owner);
    pal.cables[index]
}

fn relation(cable: &Cable, side: Side) -> Option<Relation> {
    if cable.a.is_front() != (side == Side::Front)
        || cable.b.is_front() != (side == Side::Front)
        || cable.third_end().is_some()
        || cable.a.unit == cable.b.unit
    {
        return None;
    }
    let (a, b) = (cable.a.unit, cable.b.unit);
    Some((a.min(b), a.max(b)))
}

#[allow(clippy::too_many_arguments)] // Document metadata, scene geometry and active gesture.
pub(super) fn draw_all(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    selected: Option<&End>,
    side: Side,
    rows: &BTreeMap<UnitId, Rect>,
    moving: Option<u32>,
) {
    let selected_id = selected.and_then(|end| project.document.attached(end));
    let lanes: BTreeSet<_> = project
        .document
        .multipairs()
        .values()
        .flat_map(|pair| pair.member_ids())
        .collect();
    let point = |end: &End| anchor(project, rows, end, side);
    let mut groups: BTreeMap<Relation, Vec<(u32, &Cable)>> = BTreeMap::new();
    for (&id, cable) in &project.document.cables {
        if Some(id) == moving || lanes.contains(&id) {
            continue;
        }
        if let Some(key) = relation(cable, side) {
            groups.entry(key).or_default().push((id, cable));
        } else if Some(id) != selected_id {
            draw(f, cam, pal, project, cable, false, point);
        }
    }
    for ((a, b), links) in groups {
        let expanded = project.layout.unfolded.contains(&a)
            || project.layout.unfolded.contains(&b)
            || links.iter().any(|(id, _)| Some(*id) == selected_id);
        if links.len() > 1 && !expanded {
            let (_, cable) = links[0];
            if let (Some(start), Some(end)) = (point(&cable.a), point(&cable.b)) {
                let center = (
                    (f64::from(start.0) + f64::from(end.0)) / 2.,
                    (f64::from(start.1) + f64::from(end.1)) / 2.,
                );
                let ink = color(project, pal, cable);
                let sag = 34;
                let controls = [start, (start.0, start.1 + sag), (end.0, end.1 + sag), end];
                p::curve(f, cam, controls, 1, ink, pal.border);
                assembly::badge(
                    f,
                    cam,
                    pal,
                    (center.0 as i32, center.1 as i32 + sag * 3 / 4),
                    &format!("×{}", links.len()),
                    ink,
                );
            }
        } else {
            for (id, cable) in links {
                if Some(id) != selected_id {
                    draw(f, cam, pal, project, cable, false, point);
                }
            }
        }
    }
    if side == Side::Rear && !lanes.is_empty() {
        assembly::ribbons(f, cam, pal, project, point, selected_id, moving);
    }
    if let Some(id) = selected_id.filter(|id| Some(*id) != moving && !lanes.contains(id)) {
        if let Some(cable) = project.document.cables.get(&id) {
            draw(f, cam, pal, project, cable, true, point);
        }
    }
}

pub(super) fn anchor(
    project: &Project,
    rows: &BTreeMap<UnitId, Rect>,
    end: &End,
    side: Side,
) -> Option<(i32, i32)> {
    if end.is_front() != (side == Side::Front) {
        return None;
    }
    let mut position = None;
    ports(
        &project.document,
        end.unit,
        *rows.get(&end.unit)?,
        side,
        |socket, point| {
            if socket.id == end.socket {
                position = Some(point);
            }
        },
    );
    position
}

fn draw(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    cable: &Cable,
    highlight: bool,
    point: impl Fn(&End) -> Option<(i32, i32)>,
) {
    let Some(start) = point(&cable.a) else {
        return;
    };
    let color = color(project, pal, cable);
    let width = pal.cable_width + i32::from(highlight);
    if let (Some(first), Some(second)) = (point(&cable.b), cable.third_end().and_then(&point)) {
        assembly::y(
            f,
            cam,
            pal,
            [start, first, second],
            color,
            width,
            cable.insert_y.is_some(),
        );
        return;
    }
    for other in [Some(&cable.b), cable.third_end()].into_iter().flatten() {
        let Some(finish) = point(other) else {
            continue;
        };
        assembly::branch(
            f,
            cam,
            start,
            finish,
            width,
            (color, if highlight { pal.text } else { pal.border }),
            pal.cable_slack,
        );
    }
}

#[allow(clippy::too_many_arguments)] // Same inputs as the static cable pass, plus the moving end.
pub(super) fn draw_drag(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    side: Side,
    rows: &BTreeMap<UnitId, Rect>,
    from: &End,
    pointer: (i32, i32),
) {
    let to = port_hit(project, cam, pointer, side);
    let valid = to
        .as_ref()
        .is_some_and(|end| project.document.validate_drop(from, end).is_ok());
    let at = to
        .as_ref()
        .and_then(|end| anchor(project, rows, end, side))
        .unwrap_or_else(|| world_point(cam, pointer));
    let existing = project
        .document
        .attached(from)
        .and_then(|id| project.document.cables.get(&id));
    if let Some(cable) = existing {
        draw(f, cam, pal, project, cable, true, |end| {
            if end == from {
                Some(at)
            } else {
                anchor(project, rows, end, side)
            }
        });
    } else if let Some(start) = anchor(project, rows, from, side) {
        let drop = start.1.max(at.1) + 32 * i32::from(pal.cable_slack) / 50;
        p::curve(
            f,
            cam,
            [start, (start.0, drop), (at.0, drop), at],
            pal.cable_width,
            pal.accent,
            pal.border,
        );
    }
    if to.is_some() {
        let (x, y) = at;
        world_outline(
            f,
            cam,
            Rect {
                x: x - 9,
                y: y - 9,
                w: 19,
                h: 19,
            },
            if valid { pal.accent } else { 0xe87564 },
        );
    } else if existing.is_some() && empty_canvas(project, cam, pointer) {
        disconnect_hint(f, cam.viewport, pointer, pal);
    }
}

fn disconnect_hint(f: &mut Frame, area: Rect, pointer: (i32, i32), pal: &Palette) {
    let x = (pointer.0 + 8).min(area.x + area.w - 72);
    let y = (pointer.1 + 6).min(area.y + area.h - 16);
    f.rect(Rect { x, y, w: 70, h: 15 }, pal.chrome);
    p::screen_text(f, x + 3, y + 1, "DISCONNECT", Face::Body, 66, pal.text);
}

#[allow(clippy::too_many_arguments)] // The overlay spans both viewports and shares their placement.
pub fn draw_split_links(
    f: &mut Frame,
    area: Rect,
    pal: &Palette,
    project: &Project,
    panes: [Projection; 2],
    preview: PlacementView<'_>,
    selected: Option<&End>,
    drag: Option<(&End, (i32, i32))>,
) {
    let rows = layout::racks_in(project, preview.layout)
        .into_iter()
        .flat_map(|rack| rack.members)
        .chain(layout::free_in(&project.document, preview.layout))
        .chain(preview.lifted.iter().copied())
        .collect();
    let end_at = |end: &End, pane: Projection| {
        let (x, y) = anchor(project, &rows, end, pane.side)?;
        let screen = pane.camera.point(f64::from(x), f64::from(y));
        in_view(pane.camera, screen).then_some(screen)
    };
    let selected_id = selected.and_then(|end| project.document.attached(end));
    let moving_id = drag.and_then(|(end, _)| project.document.attached(end));
    f.clip(area);
    // The projected endpoints are screen coordinates; clip once across the divider.
    let screen = Camera {
        x: f64::from(area.x),
        y: f64::from(area.y),
        zoom: 1.,
        viewport: area,
    };
    let line = |f: &mut Frame, a: (i32, i32), b: (i32, i32), ink, highlight| {
        let control = (b.0 - a.0) / 3;
        let slack = 22 * i32::from(pal.cable_slack) / 50;
        p::curve(
            f,
            screen,
            [
                a,
                (a.0 + control, a.1 + slack),
                (b.0 - control, b.1 + slack),
                b,
            ],
            pal.cable_width + i32::from(highlight),
            ink,
            pal.border,
        );
    };
    if panes[0].side != panes[1].side {
        let mut groups = BTreeMap::<Relation, Vec<(u32, &Cable)>>::new();
        for (&id, cable) in &project.document.cables {
            if Some(id) == moving_id {
                continue;
            }
            if cable.is_cross_face() && cable.third_end().is_none() {
                let key = if cable.a.is_front() {
                    (cable.b.unit, cable.a.unit)
                } else {
                    (cable.a.unit, cable.b.unit)
                };
                groups.entry(key).or_default().push((id, cable));
                continue;
            }
            for other in [Some(&cable.b), cable.third_end()].into_iter().flatten() {
                if cable.a.is_front() == other.is_front() {
                    continue;
                }
                let a = panes.iter().find_map(|&pane| end_at(&cable.a, pane));
                let b = panes.iter().find_map(|&pane| end_at(other, pane));
                if let (Some(a), Some(b)) = (a, b) {
                    line(f, a, b, color(project, pal, cable), Some(id) == selected_id);
                }
            }
        }
        for ((rear, front), links) in groups {
            let folded = links.len() > 1
                && !project.layout.unfolded.contains(&rear)
                && !project.layout.unfolded.contains(&front)
                && !links.iter().any(|(id, _)| Some(*id) == selected_id);
            for &(id, cable) in &links {
                let Some(a) = panes.iter().find_map(|&pane| end_at(&cable.a, pane)) else {
                    continue;
                };
                let Some(b) = panes.iter().find_map(|&pane| end_at(&cable.b, pane)) else {
                    continue;
                };
                let ink = color(project, pal, cable);
                line(f, a, b, ink, Some(id) == selected_id);
                if folded {
                    let center = ((a.0 + b.0) / 2, (a.1 + b.1) / 2 + 16);
                    assembly::badge(f, screen, pal, center, &format!("×{}", links.len()), ink);
                    break;
                }
            }
        }
    }
    if let Some((from, pointer)) = drag {
        let target = panes.iter().find_map(|pane| {
            let end = port_hit(project, pane.camera, pointer, pane.side)?;
            let (x, y) = anchor(project, &rows, &end, pane.side)?;
            let at = pane.camera.point(f64::from(x), f64::from(y));
            in_view(pane.camera, at).then_some((end, pane.camera, (x, y), at))
        });
        let at = target.as_ref().map_or(pointer, |(_, _, _, at)| *at);
        let point = |end: &End| {
            if end == from {
                Some(at)
            } else {
                panes.iter().find_map(|&pane| end_at(end, pane))
            }
        };
        if let Some(cable) = moving_id.and_then(|id| project.document.cables.get(&id)) {
            draw(f, screen, pal, project, cable, true, point);
        } else if let Some(a) = panes.iter().find_map(|&pane| end_at(from, pane)) {
            line(f, a, at, pal.accent, true);
        }
        if let Some((end, camera, (x, y), _)) = target {
            let valid = project.document.validate_drop(from, &end).is_ok();
            world_outline(
                f,
                camera,
                Rect {
                    x: x - 9,
                    y: y - 9,
                    w: 19,
                    h: 19,
                },
                if valid { pal.accent } else { 0xe87564 },
            );
        } else if moving_id.is_some()
            && panes.iter().any(|pane| {
                from.is_front() == (pane.side == Side::Front)
                    && empty_canvas(project, pane.camera, pointer)
            })
        {
            disconnect_hint(f, area, pointer, pal);
        }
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
        for cable in project.document.cables.values() {
            if let Some(key) = relation(cable, Side::Rear) {
                *counts.entry(key).or_insert(0_usize) += 1;
            }
            assert!(relation(cable, Side::Front).is_none());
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
