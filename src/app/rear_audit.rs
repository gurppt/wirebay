//! Release benchmark derived from wirebay-router-audit2.patch.
use super::*;
use crate::{app::View, document::Document, layout::Viewport};
use serde::Serialize;
use std::time::Instant;

type Snapshot = BTreeMap<RouteKey, (Vec<P>, bool)>;

#[derive(Default, Serialize)]
struct Metrics {
    missing: usize,
    wrong_terminals: usize,
    non_orthogonal: usize,
    intrusions: usize,
    degraded: usize,
    overlaps: usize,
    overlap_length: f64,
    tight_pairs: usize,
    tight_length: f64,
    gap_deficit: f64,
    crossings: usize,
    crossings_inside_relation: usize,
    fixed_changes: usize,
    unnecessary_fixed_changes: usize,
    topology_changes: usize,
    abrupt_segments: usize,
    max_track_jump: f64,
    max_end_run: f64,
}

struct Segment {
    key: RouteKey,
    relation: (UnitId, UnitId),
    vertical: bool,
    at: f64,
    lo: f64,
    hi: f64,
    stub: bool,
}

impl Segment {
    fn new(key: RouteKey, relation: (UnitId, UnitId), a: P, b: P, stub: bool) -> Self {
        let vertical = a.x == b.x;
        let (at, start, end) = if vertical {
            (a.x, a.y, b.y)
        } else {
            (a.y, a.x, b.x)
        };
        Self {
            key,
            relation,
            vertical,
            at,
            lo: start.min(end),
            hi: start.max(end),
            stub,
        }
    }
}

fn shift_signature(points: &[P]) -> impl Iterator<Item = (f64, f64)> + '_ {
    points
        .windows(2)
        .map(|p| ((p[1].x - p[0].x).signum(), (p[1].y - p[0].y).signum()))
}

fn measure(app: &App, current: &Snapshot, previous: Option<&Snapshot>) -> Metrics {
    let blocks: Vec<_> = app
        .layout
        .blocks
        .values()
        .map(|b| Rect {
            a: b.pos,
            b: b.pos + b.size,
        })
        .collect();
    let mut m = Metrics::default();
    let mut segments = Vec::new();
    for (&id, cable) in &app.doc.cables {
        for (ret, to) in
            std::iter::once((false, &cable.b)).chain(cable.third_end().map(|b| (true, b)))
        {
            let from = &cable.a;
            let relation = (from.unit.min(to.unit), from.unit.max(to.unit));
            if !app.open_relations.contains(&relation) {
                continue;
            }
            let key = (id, ret);
            let Some((points, degraded)) = current.get(&key) else {
                m.missing += 1;
                continue;
            };
            m.degraded += usize::from(*degraded);
            let (a, da) = app.layout.terminal(from);
            let (b, db) = app.layout.terminal(to);
            let tangent = |delta: P, axis: P| {
                delta.x * axis.y == delta.y * axis.x && delta.x * axis.x + delta.y * axis.y >= 3.
            };
            if points.len() < 2
                || points.first() != Some(&a)
                || points.last() != Some(&b)
                || !tangent(points[1] - a, da)
                || !tangent(points[points.len() - 2] - b, db)
            {
                m.wrong_terminals += 1;
            }
            if points.len() > 2 {
                for delta in [points[1] - a, points[points.len() - 2] - b] {
                    m.max_end_run = m.max_end_run.max(delta.x.abs() + delta.y.abs());
                }
            }
            let mut intrusion = false;
            for (i, w) in points.windows(2).enumerate() {
                if w[0] == w[1] || (w[0].x != w[1].x && w[0].y != w[1].y) {
                    m.non_orthogonal += 1;
                    continue;
                }
                intrusion |= blocks.iter().any(|r| r.intersects_interior(w[0], w[1]));
                segments.push(Segment::new(
                    key,
                    relation,
                    w[0],
                    w[1],
                    i == 0 || i + 2 == points.len(),
                ));
            }
            m.intrusions += usize::from(intrusion);
            if let Some((old, _)) = previous.and_then(|before| before.get(&key)) {
                if old.first() == points.first() && old.last() == points.last() && old != points {
                    m.fixed_changes += 1;
                    if !old
                        .windows(2)
                        .any(|w| blocks.iter().any(|r| r.intersects_interior(w[0], w[1])))
                    {
                        m.unnecessary_fixed_changes += 1;
                    }
                }
                if !shift_signature(points).eq(shift_signature(old)) {
                    m.topology_changes += 1;
                } else {
                    for (cur, old) in points.windows(2).zip(old.windows(2)) {
                        let jump = if cur[0].x == cur[1].x {
                            (cur[0].x - old[0].x).abs()
                        } else {
                            (cur[0].y - old[0].y).abs()
                        };
                        m.abrupt_segments += usize::from(jump > 2. * LANE);
                        m.max_track_jump = m.max_track_jump.max(jump);
                    }
                }
            }
        }
    }
    for (i, a) in segments.iter().enumerate() {
        for b in &segments[i + 1..] {
            if a.key.0 == b.key.0 {
                continue;
            }
            if a.vertical == b.vertical {
                let distance = (a.at - b.at).abs();
                let shared = a.hi.min(b.hi) - a.lo.max(b.lo);
                if shared > 1e-6 {
                    if distance < LANE {
                        m.gap_deficit += shared * (LANE - distance);
                    }
                    if distance < 1e-6 {
                        m.overlaps += 1;
                        m.overlap_length += shared;
                    } else if distance < LANE - 1e-9 && !(a.stub && b.stub) {
                        m.tight_pairs += 1;
                        m.tight_length += shared;
                    }
                }
            } else {
                let (v, h) = if a.vertical { (a, b) } else { (b, a) };
                if h.lo < v.at && v.at < h.hi && v.lo < h.at && h.at < v.hi {
                    m.crossings += 1;
                    m.crossings_inside_relation += usize::from(v.relation == h.relation);
                }
            }
        }
    }
    m
}

fn build() -> App {
    let mut app = App::with_document(1024, 600, Document::dense_console());
    app.view = View::Rear;
    app.open_relations = app.rear_links.keys().copied().collect();
    app.camera.viewport = Viewport {
        x: 0,
        y: 0,
        width: 160_000,
        height: 160_000,
    };
    app.camera.origin = p(0., 0.);
    app.camera.zoom = 1.;
    app
}

fn capture(app: &App) -> (u128, Snapshot) {
    let start = Instant::now();
    std::hint::black_box(app.rear_geometry());
    let micros = start.elapsed().as_micros();
    let paths = app
        .rear_world
        .borrow()
        .paths
        .iter()
        .map(|(&key, path)| (key, (path.points.clone(), !path.valid)))
        .collect();
    (micros, paths)
}

fn percentiles(mut times: Vec<u128>) -> [u128; 3] {
    times.sort_unstable();
    [
        times[times.len() / 2],
        times[(95 * times.len()).div_ceil(100) - 1],
        *times.last().unwrap(),
    ]
}

fn drawing(app: &App, paths: &Snapshot) -> serde_json::Value {
    serde_json::json!({
        "blocks": app.layout.blocks.iter().map(|(&id, b)| {
            (app.doc.name(id), [b.pos.x, b.pos.y, b.size.x, b.size.y])
        }).collect::<Vec<_>>(),
        "paths": paths.iter().map(|(&(id, ret), (points, degraded))| {
            (id, ret, points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(), degraded)
        }).collect::<Vec<_>>()
    })
}

#[test]
#[ignore = "release audit, optionally set WIREBAY_REAR_AUDIT to a new JSON path"]
fn dense_console_audit() {
    let mut app = build();
    assert_eq!(app.doc.cables.len(), 116);
    let mut cold = Vec::new();
    for _ in 0..31 {
        app.rear_geometry_cache.get_mut().take();
        *app.rear_world.get_mut() = Default::default();
        cold.push(capture(&app).0);
    }
    app.rear_geometry_cache.get_mut().take();
    *app.rear_world.get_mut() = Default::default();
    let ((_, initial), stats) = super::super::rear_lanes::measure(|| capture(&app));
    let static_metrics = measure(&app, &initial, None);
    let validate = |m: &Metrics| {
        assert_eq!(
            [m.missing, m.wrong_terminals, m.non_orthogonal, m.intrusions],
            [0; 4],
            "{}",
            serde_json::to_string(m).unwrap()
        );
    };
    validate(&static_metrics);
    let mut scenes = BTreeMap::new();
    for (alias, delta) in [
        ("PB-01", p(3., 0.)),
        ("PB-02", p(0., 3.)),
        ("CR1604", p(-2., 2.)),
        ("DL241", p(-3., 0.)),
    ] {
        let mut app = build();
        let mover = app
            .doc
            .units()
            .find(|&id| {
                let name = app.doc.name(id);
                let unit_alias = app.doc.alias(id);
                name.contains(alias) || unit_alias == alias
            })
            .unwrap_or_else(|| panic!("missing {alias} in dense_console"));
        let start = app.layout.blocks[&mover].pos;
        let (_, mut previous) = capture(&app);
        let mut frames = vec![drawing(&app, &previous)];
        let mut metrics = Vec::new();
        let mut times = Vec::new();
        for step in (1..=28).chain((0..28).rev()) {
            app.layout.blocks.get_mut(&mover).unwrap().pos = start + delta * f64::from(step);
            let (time, paths) = capture(&app);
            times.push(time);
            let frame = measure(&app, &paths, Some(&previous));
            validate(&frame);
            metrics.push(frame);
            if step % 4 == 0 {
                frames.push(drawing(&app, &paths));
            }
            previous = paths;
        }
        let timing = percentiles(times);
        eprintln!(
            "{alias}: p50/p95/max {timing:?} µs, intrusions={}, abrupt={}, fixed changes={}",
            metrics.iter().map(|m| m.intrusions).sum::<usize>(),
            metrics.iter().map(|m| m.abrupt_segments).sum::<usize>(),
            metrics.iter().map(|m| m.fixed_changes).sum::<usize>()
        );
        scenes.insert(
            alias,
            serde_json::json!({"us": timing, "metrics": metrics, "frames": frames}),
        );
    }
    let timing = percentiles(cold);
    eprintln!(
        "cold p50/p95/max {timing:?} µs, {}",
        serde_json::to_string(&static_metrics).unwrap()
    );
    eprintln!("nudging {stats:?}");
    if let Some(path) = std::env::var_os("WIREBAY_REAR_AUDIT") {
        let output = serde_json::json!({
            "cold_us": timing, "static": static_metrics, "stats": stats,
            "initial": drawing(&app, &initial), "scenes": scenes
        });
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .unwrap();
        serde_json::to_writer(file, &output).unwrap();
    }
}
