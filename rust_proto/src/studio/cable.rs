use super::*;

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
