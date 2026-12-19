//! Rasterize cable layers on the logical bitmap grid, then project their spans.
use super::{blend, rect_world, Camera, Color, Frame, Rect};

type Point = (i32, i32);

pub fn curve(
    f: &mut Frame,
    cam: Camera,
    points: [Point; 4],
    diameter: i32,
    color: Color,
    highlight: Color,
) {
    let clip = f.clip.intersection(cam.viewport);
    if !clip.visible() {
        return;
    }
    let (left, top) = cam.world((clip.x, clip.y));
    let (right, bottom) = cam.world((clip.x + clip.w - 1, clip.y + clip.h - 1));
    let radius = diameter / 2 + 1;
    let bounds = [
        (left.saturating_sub(radius), right.saturating_add(radius)),
        (top.saturating_sub(radius), bottom.saturating_add(radius)),
    ];
    if !overlaps(&points, bounds) {
        return;
    }
    let distance = |a: Point, b: Point| u64::from(a.0.abs_diff(b.0)) + u64::from(a.1.abs_diff(b.1));
    let steps =
        (points.windows(2).map(|p| distance(p[0], p[1])).sum::<u64>() / 6).clamp(12, 400) as usize;
    let mut samples = [(0, 0); 401];
    for (i, sample) in samples[..=steps].iter_mut().enumerate() {
        let t = i as f64 / steps as f64;
        let u = 1.0 - t;
        let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let (x, y) = points.iter().zip(weights).fold((0., 0.), |(x, y), (p, w)| {
            (x + f64::from(p.0) * w, y + f64::from(p.1) * w)
        });
        *sample = (x.round() as i32, y.round() as i32);
    }
    let edge = if [0, 8, 16]
        .into_iter()
        .all(|shift| (color >> shift) & 255_u32 < 64)
    {
        blend(0x080f1c, highlight, 128)
    } else {
        0x080f1c
    };
    for (r, offset, ink) in [
        (radius, 0, edge),
        (diameter / 2, 0, color),
        (0, -1, highlight),
    ] {
        if offset != 0 && diameter < 4 {
            break;
        }
        let spans: Vec<_> = (-r..=r)
            .map(|y| f64::from(r * r - y * y).sqrt() as i32)
            .collect();
        for pair in samples[..=steps].windows(2) {
            let segment = [pair[0], pair[1]].map(|(x, y)| (x + offset, y + offset));
            if overlaps(&segment, bounds) {
                walk(segment, bounds, cam, clip, r, |(x, y)| {
                    for (dy, &half) in (-r..=r).zip(&spans) {
                        rect_world(
                            f,
                            cam,
                            Rect {
                                x: x - half,
                                y: y + dy,
                                w: 2 * half + 1,
                                h: 1,
                            },
                            ink,
                        );
                    }
                });
            }
        }
    }
}

fn overlaps(points: &[Point], [(left, right), (top, bottom)]: [(i32, i32); 2]) -> bool {
    !points.iter().all(|p| p.0 < left)
        && !points.iter().all(|p| p.0 > right)
        && !points.iter().all(|p| p.1 < top)
        && !points.iter().all(|p| p.1 > bottom)
}

// Clip iteration on the long axis without changing the sampled path.
fn walk(
    [a, b]: [Point; 2],
    bounds: [(i32, i32); 2],
    cam: Camera,
    clip: Rect,
    radius: i32,
    mut visit: impl FnMut(Point),
) {
    let steep = a.0.abs_diff(b.0) < a.1.abs_diff(b.1);
    let transpose = |(x, y)| if steep { (y, x) } else { (x, y) };
    let (mut a, mut b) = (transpose(a), transpose(b));
    if a.0 > b.0 {
        std::mem::swap(&mut a, &mut b);
    }
    let (start, end) = bounds[usize::from(steep)];
    let (low, high) = bounds[usize::from(!steep)];
    let slope = (f64::from(b.1) - f64::from(a.1)) / f64::from(a.0.abs_diff(b.0).max(1));
    let first = a.0.max(start);
    let last = b.0.min(end);
    let mut stamp = |x: i32| {
        let y = (f64::from(a.1) + f64::from(x.abs_diff(a.0)) * slope).round() as i32;
        if (low..=high).contains(&y) {
            visit(transpose((x, y)));
        }
    };
    if cam.zoom * f64::from(2 * radius + 1) >= 1.0 {
        (first..=last).for_each(stamp);
        return;
    }

    // At very small overview scales a pixel can skip more logical columns
    // than a brush covers. Visit only centers that can reach a sampled column.
    let projected = |coord| {
        if steep {
            cam.point(0., f64::from(coord)).1
        } else {
            cam.point(f64::from(coord), 0.).0
        }
    };
    let axis = if steep {
        clip.y..clip.y + clip.h
    } else {
        clip.x..clip.x + clip.w
    };
    let start = axis
        .start
        .max(projected(first.saturating_sub(radius)).saturating_sub(1));
    let end = axis
        .end
        .min(projected(last.saturating_add(radius)).saturating_add(2));
    let mut next = first;
    for pixel in start..end {
        let world = if steep {
            cam.sample_y(pixel)
        } else {
            cam.sample_x(pixel)
        }
        .floor() as i32;
        if world.saturating_sub(radius) > last {
            break;
        }
        let end = last.min(world.saturating_add(radius));
        if next <= end {
            (next.max(world.saturating_sub(radius))..=end).for_each(&mut stamp);
            next = end.saturating_add(1);
        }
    }
}
