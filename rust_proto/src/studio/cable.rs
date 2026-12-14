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
    let mut groups: BTreeMap<Relation, Vec<(u32, &Cable)>> = BTreeMap::new();
    for (&id, cable) in &project.document.cables {
        if Some(id) == moving {
            continue;
        }
        if let Some(key) = relation(project, id, cable, side) {
            groups.entry(key).or_default().push((id, cable));
        } else if Some(id) != selected_id {
            draw(f, cam, pal, project, cable, false, |end| {
                anchor(project, rows, end, side)
            });
        }
    }
    for ((a, b), links) in groups {
        let expanded = project.layout.unfolded.contains(&a)
            || project.layout.unfolded.contains(&b)
            || links.iter().any(|(id, _)| Some(*id) == selected_id);
        if links.len() > 1 && !expanded {
            let (_, cable) = links[0];
            draw(f, cam, pal, project, cable, false, |end| {
                anchor(project, rows, end, side)
            });
            if let (Some(start), Some(end)) = (
                anchor(project, rows, &cable.a, side),
                anchor(project, rows, &cable.b, side),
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
                    draw(f, cam, pal, project, cable, false, |end| {
                        anchor(project, rows, end, side)
                    });
                }
            }
        }
    }
    if let Some(id) = selected_id.filter(|id| Some(*id) != moving) {
        if let Some(cable) = project.document.cables.get(&id) {
            draw(f, cam, pal, project, cable, true, |end| {
                anchor(project, rows, end, side)
            });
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
    for other in [Some(&cable.b), cable.third_end()].into_iter().flatten() {
        let Some(finish) = point(other) else {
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
        let drop = start.1.max(at.1) + 32;
        p::curve(
            f,
            cam,
            [start, (start.0, drop), (at.0, drop), at],
            2,
            pal.accent,
            pal.border,
        );
    }
    if to.is_some() {
        let (x, y) = cam.point(f64::from(at.0), f64::from(at.1));
        outline(
            f,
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
        p::curve(
            f,
            screen,
            [a, (a.0 + control, a.1 + 22), (b.0 - control, b.1 + 22), b],
            if highlight { 3 } else { 2 },
            ink,
            pal.border,
        );
    };
    if panes[0].side != panes[1].side {
        for (&id, cable) in &project.document.cables {
            if Some(id) == moving_id {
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
    }
    if let Some((from, pointer)) = drag {
        let target = panes.iter().find_map(|pane| {
            let end = port_hit(project, pane.camera, pointer, pane.side)?;
            let screen = end_at(&end, *pane)?;
            Some((end, screen))
        });
        let at = target.as_ref().map_or(pointer, |(_, screen)| *screen);
        let point = |end: &End| {
            if end == from {
                Some(at)
            } else {
                panes.iter().find_map(|&pane| end_at(end, pane))
            }
        };
        if let Some(cable) = moving_id.and_then(|id| project.document.cables.get(&id)) {
            if let Some(a) = point(&cable.a) {
                for other in [Some(&cable.b), cable.third_end()].into_iter().flatten() {
                    if let Some(b) = point(other) {
                        line(f, a, b, color(project, pal, cable), true);
                    }
                }
            }
        } else if let Some(a) = panes.iter().find_map(|&pane| end_at(from, pane)) {
            line(f, a, at, pal.accent, true);
        }
        if let Some((end, (x, y))) = target {
            let valid = project.document.validate_drop(from, &end).is_ok();
            outline(
                f,
                Rect {
                    x: x - 9,
                    y: y - 9,
                    w: 19,
                    h: 19,
                },
                if valid { pal.accent } else { 0xe87564 },
            );
        } else if moving_id.is_some()
            && panes
                .iter()
                .any(|pane| empty_canvas(project, pane.camera, pointer))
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
