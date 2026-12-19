use super::*;

pub fn draw_range(
    f: &mut Frame,
    pane: Projection,
    pal: &Palette,
    project: &Project,
    sources: &[End],
    targets: &[End],
    invalid: Option<&End>,
) {
    let rows = unit_rects(project).into_iter().collect();
    let cam = pane.camera;
    f.clip(cam.viewport);
    let point = |end: &End| cable::anchor(project, &rows, end, pane.side);
    for (i, source) in sources.iter().enumerate() {
        let Some(at) = point(source) else { continue };
        if let Some(to) = targets.get(i).and_then(point) {
            assembly::branch(
                f,
                cam,
                at,
                to,
                pal.cable_width,
                (pal.accent, pal.border),
                pal.cable_slack,
            );
            mark(f, cam, pal, to, i + 1, pal.accent);
        }
        mark(f, cam, pal, at, i + 1, pal.blue);
    }
    if let Some((x, y)) = invalid.and_then(point) {
        let (x, y) = cam.point(x.into(), y.into());
        outline(
            f,
            Rect {
                x: x - 9,
                y: y - 9,
                w: 19,
                h: 19,
            },
            0xe87564,
        );
    }
}

fn mark(f: &mut Frame, cam: Camera, pal: &Palette, at: (i32, i32), index: usize, color: u32) {
    let (x, y) = cam.point(at.0.into(), at.1.into());
    if cam.viewport.contains((x, y)) {
        outline(
            f,
            Rect {
                x: x - 8,
                y: y - 8,
                w: 17,
                h: 17,
            },
            color,
        );
        p::screen_text(
            f,
            x + 10,
            y - 6,
            &index.to_string(),
            Face::Body,
            24,
            pal.text,
        );
    }
}
