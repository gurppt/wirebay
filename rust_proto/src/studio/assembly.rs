use super::{cable, *};
use wirebay::assembly_geometry::multipair_trunk;

pub(super) type Point = (i32, i32);

fn midpoint(a: Point, b: Point) -> Point {
    (
        (a.0 as i64 + b.0 as i64).div_euclid(2) as i32,
        (a.1 as i64 + b.1 as i64).div_euclid(2) as i32,
    )
}

pub(super) fn badge(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    point: Point,
    label: &str,
    ink: u32,
) {
    let (x, y) = cam.point(point.0.into(), point.1.into());
    if !cam.viewport.contains((x, y)) {
        return;
    }
    let w = Face::Body.font().width(label) + 10;
    let rect = Rect {
        x: x - w / 2,
        y: y - 8,
        w,
        h: 16,
    };
    f.rect(rect, ink);
    f.rect(
        Rect {
            x: rect.x + 1,
            y: rect.y + 1,
            w: w - 2,
            h: 14,
        },
        pal.canvas,
    );
    p::screen_text(
        f,
        rect.x + 5,
        rect.y + 1,
        label,
        Face::Body,
        w - 10,
        pal.text,
    );
}

pub(super) fn branch(
    f: &mut Frame,
    cam: Camera,
    a: Point,
    b: Point,
    width: i32,
    colors: (u32, u32),
    slack: u8,
) {
    let sag =
        ((i64::from(a.0) - i64::from(b.0)).abs() / 4).clamp(16, 55) as i32 * i32::from(slack) / 50;
    p::curve(
        f,
        cam,
        [a, (a.0, a.1 + sag), (b.0, b.1 + sag), b],
        width,
        colors.0,
        colors.1,
    );
}

#[allow(clippy::too_many_arguments)] // A ribbon uses live socket positions and the existing lane identities.
pub(super) fn ribbons(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    project: &Project,
    point: impl Fn(&End) -> Option<Point>,
    selected: Option<u32>,
    moving: Option<u32>,
) {
    let palette = project
        .layout
        .device_palette
        .as_ref()
        .unwrap_or(&pal.devices);
    for (&id, pair) in project.document.multipairs() {
        let lanes: Vec<_> = pair
            .connected_lanes(&project.document)
            .filter_map(|(lane, cord)| {
                if moving == Some(lane.cable) {
                    return None;
                }
                let [a, b] = lane.ends(cord);
                Some((lane.cable, cord, point(a)?, point(b)?))
            })
            .collect();
        if lanes.is_empty() {
            continue;
        }
        let center = |left| {
            let (x, y) = lanes
                .iter()
                .map(|lane| if left { lane.2 } else { lane.3 })
                .fold((0., 0.), |(x, y), (a, b)| {
                    (x + f64::from(a), y + f64::from(b + 12))
                });
            (x / lanes.len() as f64, y / lanes.len() as f64)
        };
        let [a, b] = multipair_trunk(center(true), center(false), |_| true, |_| true)
            .map(|(x, y)| (x.round() as i32, y.round() as i32));
        let color = pair
            .color
            .map_or(pal.accent, |index| palette[[0, 3, 2, 1][index]]);
        let active = lanes.iter().any(|lane| Some(lane.0) == selected);
        for (lane, cord, left, right) in &lanes {
            let width = pal.cable_width + i32::from(Some(*lane) == selected);
            let ink = cable::color(project, pal, cord);
            branch(f, cam, *left, a, width, (ink, pal.border), pal.cable_slack);
            branch(f, cam, b, *right, width, (ink, pal.border), pal.cable_slack);
        }
        p::curve(
            f,
            cam,
            [a, a, b, b],
            pal.cable_width + if active { 6 } else { 4 },
            color,
            pal.border,
        );
        badge(
            f,
            cam,
            pal,
            midpoint(a, b),
            &format!(
                "MP{id:02} {}/{}",
                pair.connected(&project.document),
                pair.lanes.len()
            ),
            color,
        );
    }
}

pub(super) fn y(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    [start, first, second]: [Point; 3],
    ink: u32,
    width: i32,
    insert: bool,
) {
    let middle = midpoint(first, second);
    let joint = midpoint(start, middle);
    branch(
        f,
        cam,
        start,
        joint,
        width + 1,
        (ink, pal.border),
        pal.cable_slack,
    );
    for leg in [first, second] {
        branch(
            f,
            cam,
            joint,
            leg,
            width,
            (ink, pal.border),
            pal.cable_slack,
        );
    }
    badge(
        f,
        cam,
        pal,
        joint,
        if insert { "Y INSERT" } else { "Y SPLIT" },
        ink,
    );
}
