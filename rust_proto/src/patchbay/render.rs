use super::{Bay, Geometry, Label, Pair};
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Color, Face, Frame, Rect},
    scene::Palette,
};
use wirebay::document::{project::Project, NormalMode};

fn contrast(background: Color, light: Color) -> Color {
    let brightness =
        ((background >> 16 & 255) * 3 + (background >> 8 & 255) * 6 + (background & 255)) / 10;
    if brightness > 123 {
        0x152934
    } else {
        light
    }
}

fn groups(
    f: &mut Frame,
    cam: Camera,
    geometry: Geometry,
    labels: &[Pair],
    top: bool,
    pal: &Palette,
    colors: impl Fn(&Label) -> (Color, Color),
) {
    let mut i = 0;
    while i < labels.len() {
        let Some(label) = super::row_label(&labels[i], top) else {
            i += 1;
            continue;
        };
        let end = super::run_end(labels, top, i);
        let area = geometry.group(i, end, top);
        if cam.visible(area) {
            let (ink, tint) = colors(label);
            p::rect_world(
                f,
                cam,
                Rect {
                    w: area.w - 1,
                    ..area
                },
                tint,
            );
            p::rect_world(f, cam, Rect { w: 2, ..area }, ink);
            let font = Face::Body.font();
            let name = if font.lines(&label.section, area.w - 8).take(4).count() <= 3 {
                &label.section
            } else {
                &label.alias
            };
            p::caption(f, cam, area, name, Face::Body, contrast(tint, pal.text));
        }
        i = end;
    }
}

#[allow(clippy::too_many_arguments)] // The project's palette also identifies peers in detail view.
pub fn draw(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    geometry: Geometry,
    bay: &Bay,
    selected: Option<(usize, &'static str)>,
    project: Option<&Project>,
) {
    if !cam.visible(geometry.panel) {
        return;
    }
    atlas.frame(f, cam, "frame.window", geometry.panel, Some(pal.panel));
    let title = geometry.title();
    p::rect_world(f, cam, title, pal.chrome);
    if cam.visible(title) {
        p::text(
            f,
            cam,
            (title.x + 5, title.y + 5),
            &bay.title,
            Face::Title,
            title.w - 10,
            pal.text,
        );
    }
    let pairs = bay.visible();
    let colors = |label: &Label| {
        project
            .zip(label.peer)
            .map_or((label.tint, label.tint), |(p, peer)| {
                (
                    crate::studio::module_ink(p, pal, peer),
                    crate::studio::module_tint(p, pal, peer),
                )
            })
    };
    groups(f, cam, geometry, pairs, true, pal, colors);
    groups(f, cam, geometry, pairs, false, pal, colors);
    for (index, pair) in pairs.iter().enumerate() {
        let mode = geometry.mode(index);
        if cam.visible(mode) {
            let (ink, label) = match pair.mode {
                Some(NormalMode::Thru) => (0x405e78, "TH"),
                Some(NormalMode::HalfNormal) => (0x316c67, "HN"),
                Some(other) => (0x806441, other.abbreviation()),
                None => (pal.panel, "?"),
            };
            p::rect_world(
                f,
                cam,
                Rect {
                    w: mode.w - 1,
                    ..mode
                },
                ink,
            );
            p::caption(f, cam, mode, label, Face::Body, contrast(ink, pal.text));
            if let Some(closed) = pair.continuity {
                p::rect_world(
                    f,
                    cam,
                    Rect {
                        x: mode.x + mode.w - 7,
                        y: mode.y + 10,
                        w: 3,
                        h: 4,
                    },
                    if closed { pal.text } else { pal.border },
                );
            }
        }
        for (top, label, occupied) in [
            (true, &pair.top, pair.top_occupied),
            (false, &pair.bottom, pair.bottom_occupied),
        ] {
            let row = geometry.row(index, top);
            if !cam.visible(row) {
                continue;
            }
            p::rect_world(
                f,
                cam,
                Rect {
                    w: row.w - 1,
                    ..row
                },
                pal.canvas,
            );
            p::rect_world(
                f,
                cam,
                Rect { w: 2, ..row },
                label.as_ref().map_or(pal.border, |label| colors(label).0),
            );
            let number = format!("{}{:02}", if top { 'T' } else { 'B' }, pair.number);
            p::caption(
                f,
                cam,
                Rect {
                    y: row.y + 2,
                    h: 17,
                    ..row
                },
                &number,
                Face::Body,
                pal.muted,
            );
            let (x, y) = geometry.jack(index, top);
            atlas.sprite_at_pivot(f, cam, if occupied { "plug.trs" } else { "port.trs" }, x, y);
            if occupied {
                p::plug_mark(f, cam, x, y, pal.accent);
            }
            if let Some(label) = label {
                p::caption(
                    f,
                    cam,
                    Rect {
                        y: row.y + 42,
                        h: 39,
                        ..row
                    },
                    &label.channel,
                    Face::Body,
                    pal.text,
                );
            }
        }
        if let Some((_, row)) = selected.filter(|(number, _)| *number == pair.number) {
            let area = match row {
                "TOP" => geometry.row(index, true),
                "BOTTOM" => geometry.row(index, false),
                _ => mode,
            };
            p::rect_world(f, cam, Rect { h: 2, ..area }, pal.accent);
            p::rect_world(
                f,
                cam,
                Rect {
                    y: area.y + area.h - 2,
                    h: 2,
                    ..area
                },
                pal.accent,
            );
        }
    }
}
