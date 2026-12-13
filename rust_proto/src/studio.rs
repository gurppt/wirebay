//! Read-only studio navigation using the project's actual rack origin/order.
//! Rack members deliberately do not use their standalone `rear` positions.
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Face, Frame, Rect},
    scene::Palette,
};
use wirebay::{document::project::Project, instance::UnitId};

const RACK_W: i32 = 620;
const HEADER: i32 = 46;
const ROW: i32 = 52;
const GAP: i32 = 5;

fn rack_rect(origin: [i32; 2], count: usize) -> Rect {
    Rect {
        x: origin[0],
        y: origin[1],
        w: RACK_W,
        h: HEADER + count as i32 * ROW + GAP,
    }
}

fn row_rect(rack: Rect, index: usize) -> Rect {
    Rect {
        x: rack.x + GAP,
        y: rack.y + HEADER + index as i32 * ROW,
        w: rack.w - 2 * GAP,
        h: ROW - GAP,
    }
}

pub fn fit(project: &Project, viewport: Rect) -> Camera {
    let mut bounds: Option<Rect> = None;
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let r = rack_rect(rack.origin, rack.order.len());
        bounds = Some(if let Some(old) = bounds {
            let x = old.x.min(r.x);
            let y = old.y.min(r.y);
            let right = (old.x + old.w).max(r.x + r.w);
            let bottom = (old.y + old.h).max(r.y + r.h);
            Rect {
                x,
                y,
                w: right - x,
                h: bottom - y,
            }
        } else {
            r
        });
    }
    let b = bounds.unwrap_or(Rect {
        x: 0,
        y: 0,
        w: RACK_W,
        h: 500,
    });
    let zoom = (viewport.w as f64 / (b.w + 30) as f64)
        .min(viewport.h as f64 / (b.h + 30) as f64)
        .min(1.0);
    Camera {
        x: (b.x - 15) as f64,
        y: (b.y - 15) as f64,
        zoom,
        viewport,
    }
}

pub fn focus(project: &Project, viewport: Rect, index: usize) -> Option<Camera> {
    let rack = project
        .layout
        .frames
        .values()
        .filter_map(|frame| frame.rack.as_ref())
        .nth(index)?;
    let rect = rack_rect(rack.origin, rack.order.len());
    let zoom = (viewport.w as f64 / (rect.w + 30) as f64)
        .min(viewport.h as f64 / (rect.h + 30) as f64)
        .min(1.0);
    Some(Camera {
        x: (rect.x - 15) as f64,
        y: (rect.y - 15) as f64,
        zoom,
        viewport,
    })
}

pub fn hit(project: &Project, cam: Camera, point: (i32, i32)) -> Option<UnitId> {
    if point.0 < cam.viewport.x
        || point.0 >= cam.viewport.x + cam.viewport.w
        || point.1 < cam.viewport.y
        || point.1 >= cam.viewport.y + cam.viewport.h
    {
        return None;
    }
    let x = ((point.0 - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32;
    let y = ((point.1 - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32;
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let outer = rack_rect(rack.origin, rack.order.len());
        if x < outer.x || x >= outer.x + outer.w || y < outer.y || y >= outer.y + outer.h {
            continue;
        }
        let index = ((y - outer.y - HEADER) / ROW) as usize;
        if y >= outer.y + HEADER
            && rack.order.get(index).is_some_and(|_| {
                let row = row_rect(outer, index);
                x >= row.x && x < row.x + row.w && y >= row.y && y < row.y + row.h
            })
        {
            return rack.order.get(index).copied();
        }
    }
    None
}

pub fn draw(f: &mut Frame, cam: Camera, pal: &Palette, atlas: &Atlas, project: &Project) {
    f.clip(cam.viewport);
    f.rect(cam.viewport, pal.canvas);
    for frame in project.layout.frames.values() {
        let Some(rack) = &frame.rack else { continue };
        let outer = rack_rect(rack.origin, rack.order.len());
        if !cam.visible(outer) {
            continue;
        }
        atlas.frame(f, cam, "frame.window", outer, Some(pal.panel));
        p::rect_world(
            f,
            cam,
            Rect {
                x: outer.x + 3,
                y: outer.y + 3,
                w: outer.w - 6,
                h: HEADER - 7,
            },
            pal.chrome,
        );
        if cam.zoom >= 0.8 {
            p::text(
                f,
                cam,
                (outer.x + 10, outer.y + 7),
                &frame.name,
                Face::Title,
                outer.w - 20,
                pal.text,
            );
        } else {
            let header = cam.rect(Rect {
                x: outer.x,
                y: outer.y,
                w: outer.w,
                h: HEADER,
            });
            p::screen_text(
                f,
                header.x + 5,
                header.y + 2,
                &frame.name,
                Face::Body,
                header.w - 10,
                pal.text,
            );
        }
        for (index, id) in rack.order.iter().copied().enumerate() {
            let row = row_rect(outer, index);
            if !cam.visible(row) {
                continue;
            }
            let bay = project.document.is_bay(id);
            atlas.frame(
                f,
                cam,
                "button.normal",
                row,
                Some(if bay { 0x274b57 } else { 0x2d3f48 }),
            );
            if bay {
                p::rect_world(
                    f,
                    cam,
                    Rect {
                        x: row.x + 6,
                        y: row.y + 6,
                        w: 12,
                        h: row.h - 12,
                    },
                    pal.accent,
                );
            }
            let name = format!(
                "{}  {}",
                project.document.alias(id),
                project.document.name(id)
            );
            if cam.zoom >= 0.8 {
                p::text(
                    f,
                    cam,
                    (row.x + 20, row.y + 10),
                    &name,
                    Face::Body,
                    row.w - 32,
                    pal.text,
                );
            } else {
                let screen = cam.rect(row);
                if screen.h >= 13 {
                    p::screen_text(
                        f,
                        screen.x + 8,
                        screen.y + 1,
                        &name,
                        Face::Body,
                        screen.w - 11,
                        pal.text,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rack_order_avoids_the_identical_raw_member_positions() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let rack = project
            .layout
            .frames
            .values()
            .find_map(|f| f.rack.as_ref())
            .unwrap();
        assert_eq!(
            project.layout.rear[&rack.order[0]].position,
            project.layout.rear[&rack.order[1]].position
        );
        let cam = fit(
            &project,
            Rect {
                x: 142,
                y: 50,
                w: 658,
                h: 530,
            },
        );
        let r = rack_rect(rack.origin, rack.order.len());
        let point = |i| {
            let row = row_rect(r, i);
            (
                cam.viewport.x
                    + ((row.x + row.w / 2) as f64 - cam.x)
                        .mul_add(cam.zoom, 0.)
                        .floor() as i32,
                cam.viewport.y
                    + ((row.y + row.h / 2) as f64 - cam.y)
                        .mul_add(cam.zoom, 0.)
                        .floor() as i32,
            )
        };
        assert_eq!(hit(&project, cam, point(0)), Some(rack.order[0]));
        assert_eq!(hit(&project, cam, point(1)), Some(rack.order[1]));
        let close = focus(&project, cam.viewport, 0).unwrap();
        assert!(close.zoom > cam.zoom);
        assert_eq!(
            hit(
                &project,
                close,
                (
                    close.viewport.x
                        + ((row_rect(r, 1).x + 20) as f64 - close.x).mul_add(close.zoom, 0.) as i32,
                    close.viewport.y
                        + ((row_rect(r, 1).y + 20) as f64 - close.y).mul_add(close.zoom, 0.) as i32,
                )
            ),
            Some(rack.order[1])
        );
    }
}
