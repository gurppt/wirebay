//! Offline router comparison input. Compiled into the desktop test harness only.
use super::*;
use crate::app::rear_lanes::{separate, LanePath};
use crate::{app::View, document::Document, layout::Viewport};
use std::time::Instant;
use wirebay::document::project::Project;

#[test]
#[ignore = "writes comparative geometry to WIREBAY_ROUTE_BENCH"]
fn export_router_comparison() {
    let dir = std::path::PathBuf::from(std::env::var_os("WIREBAY_ROUTE_BENCH").unwrap());
    // Each synthetic size is a prefix of a shared arrangement.
    let load = |name| Project::load(&dir.join(format!("{name}.wirebay.json"))).unwrap();
    let definitions = [
        ("local", None),
        ("10", Some(10)),
        ("50", Some(50)),
        ("100", Some(100)),
        ("125", None),
        ("250", None),
        ("500", None),
    ];
    for (name, limit) in definitions {
        let doc = if let Some(limit) = limit {
            let mut doc = Document::dense_console();
            doc.cables.retain(|&id, _| id <= limit);
            doc
        } else {
            load(name).document
        };
        let mut a = App::with_document(1024, 600, doc);
        if limit.is_none() {
            let p = load(name);
            a = App::from_project(1024, 600, dir.join(format!("{name}.wirebay.json")), p);
        }
        let direct = a.rear_links.keys().next().unwrap();
        let mover = direct.1;
        a.view = View::Rear;
        a.shown_multipair = None;
        a.open_relations = a.rear_links.keys().copied().collect();
        a.camera.viewport = Viewport {
            x: 0,
            y: 0,
            width: 160_000,
            height: 160_000,
        };
        a.camera.origin = p(-30_000., -30_000.);
        a.camera.zoom = 1.;
        let coords = |p: P| [p.x, p.y];
        let original = a.layout.blocks[&mover].pos;
        let mut cases = Vec::new();
        for change in [0., 8.] {
            a.layout.blocks.get_mut(&mover).unwrap().pos.x = original.x + change;
            let mut time = Vec::new();
            for _ in 0..15 {
                a.rear_geometry_cache.get_mut().take();
                *a.rear_world.get_mut() = Default::default();
                let start = Instant::now();
                std::hint::black_box(a.rear_geometry());
                time.push(start.elapsed().as_micros());
            }
            time.sort_unstable();
            let geometry = a.rear_geometry();
            let links:Vec<_> = geometry.paths.iter().map(|path| {
                let cable = &a.doc.cables[&path.id];
                let end = if path.ret { &cable.insert_y.as_ref().unwrap().return_end } else { &cable.b };
                let (from,da)=a.layout.terminal(&cable.a);
                let (to,db)=a.layout.terminal(end);
                serde_json::json!({
                    "id":path.id, "return":path.ret,
                    "from":[coords(from),coords(da)],"to":[coords(to),coords(db)],
                    "manhattan":path.points.iter().map(|&at| coords(a.camera.world(at))).collect::<Vec<_>>(),
                    "bezier":crate::app::cord_curve(from,da,to,db).map(coords),
                })
            }).collect();
            let blocks: Vec<_> = a
                .layout
                .blocks
                .values()
                .map(|b| [coords(b.pos), coords(b.pos + b.size)])
                .collect();
            cases.push(serde_json::json!({"blocks":blocks,"links":links,"manhattan_us":time}));
        }
        let path = dir.join(format!("{name}.scene.json"));
        std::fs::write(&path, serde_json::to_vec(&cases).unwrap()).unwrap();
        println!(
            "{}  {} câbles  {}",
            name,
            a.doc.cables.len(),
            path.display()
        );
    }
}

// A bounded separation experiment. A candidate shifts only one maximal
// interior segment, preserving both adjacent orthogonal directions.
fn nudge_candidate(
    mut path: Vec<P>,
    terminals: Terminals,
    blocks: &[Rect],
    previous: &[Vec<P>],
) -> Vec<P> {
    for index in 1..path.len().saturating_sub(2) {
        let vertical = path[index].x == path[index + 1].x;
        let axis = |p: P| if vertical { p.x } else { p.y };
        let run = |p: P| if vertical { p.y } else { p.x };
        let t1 = run(path[index]);
        let t2 = run(path[index + 1]);
        let overlap = |rail: f64| {
            previous
                .iter()
                .flat_map(|other| other.windows(2))
                .filter(|other| axis(other[0]) == axis(other[1]))
                .map(|other| {
                    let a = run(other[0]);
                    let b = run(other[1]);
                    let distance = (axis(other[0]) - rail).abs();
                    let shared = (a.max(b).min(t1.max(t2)) - a.min(b).max(t1.min(t2))).max(0.);
                    (3. - distance).max(0.) * shared
                })
                .sum::<f64>()
        };
        let current = axis(path[index]);
        let best = overlap(current);
        if best == 0. {
            continue;
        }
        let candidates = [-1., 1., -2., 2., -3., 3.]
            .into_iter()
            .map(|d| (d, overlap(current + d)));
        let Some((delta, cost)) = candidates.min_by(|a, b| a.1.total_cmp(&b.1)) else {
            continue;
        };
        if cost >= best {
            continue;
        }
        let dir = if vertical { p(delta, 0.) } else { p(0., delta) };
        path[index] = path[index] + dir;
        path[index + 1] = path[index + 1] + dir;
        if !valid_path(&path, terminals, blocks.iter().copied()) {
            path[index] = path[index] - dir;
            path[index + 1] = path[index + 1] - dir;
        }
    }
    path
}

#[test]
#[ignore = "compares the Routing 06 trajectories supplied as ROUTING06_SCENES"]
fn compare_routing06_repairs() {
    let input = std::path::PathBuf::from(std::env::var_os("ROUTING06_SCENES").unwrap());
    for name in ["pb02", "mackie", "pb01", "drawmer"] {
        let mut frames: Vec<serde_json::Value> = serde_json::from_slice(
            &std::fs::read(input.join(format!("{name}-checked.json"))).unwrap(),
        )
        .unwrap();
        let mut histories = [
            Vec::<(Terminals, Vec<P>, bool)>::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for frame in &mut frames {
            let blocks = frame["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| {
                    let get = |i| b[i].as_i64().unwrap() as f64;
                    Rect {
                        a: p(get(0usize), get(1)),
                        b: p(get(2), get(3)),
                    }
                })
                .collect::<Vec<_>>();
            let normal = [p(1., 0.), p(0., 1.), p(-1., 0.), p(0., -1.)];
            let endpoints = frame["links"]
                .as_array()
                .unwrap()
                .iter()
                .map(|row| {
                    let point = |side: usize| {
                        let p = &row[side];
                        let x = p[0].as_i64().unwrap() as f64;
                        let y = p[1].as_i64().unwrap() as f64;
                        (P { x, y }, normal[p[2].as_u64().unwrap() as usize])
                    };
                    let (a, da) = point(1);
                    let (b, db) = point(2);
                    Terminals { a, b, da, db }
                })
                .collect::<Vec<_>>();
            let variants = [0, 1, 2, 3].map(|mode| {
                let keep = mode != 0;
                let previous = &histories[mode];
                let mut occupied = Vec::new();
                let start = Instant::now();
                let mut reused = 0;
                let mut rerouted = 0;
                let mut fixed_changes = 0;
                let mut invalid = 0;
                let mut output = Vec::new();
                let mut movable = Vec::new();
                for (i, t) in endpoints.iter().copied().enumerate() {
                    let lane = (i % 8) as f64 - 3.5;
                    let old = previous.get(i);
                    let carried = old.filter(|(_, _, valid)| keep && *valid).and_then(
                        |(prior, points, _)| {
                            let option = if *prior == t {
                                Some(points.clone())
                            } else {
                                repair(points, *prior, t)
                            };
                            option.filter(|candidate| {
                                valid_path(candidate, t, blocks.iter().copied())
                            })
                        },
                    );
                    let fresh = carried.is_none();
                    let points = match carried {
                        Some(points) => {
                            reused += 1;
                            points
                        }
                        None => {
                            rerouted += 1;
                            let route = route_points(t, 3., lane, &[], &blocks);
                            if mode == 2 {
                                nudge_candidate(route, t, &blocks, &occupied)
                            } else {
                                route
                            }
                        }
                    };
                    let valid = valid_path(&points, t, blocks.iter().copied());
                    if !valid {
                        invalid += 1;
                    }
                    if mode == 2 && valid {
                        occupied.push(points.clone());
                    }
                    movable.push(fresh && valid);
                    output.push((t, points, valid));
                }
                if mode == 3 {
                    let mut lanes = output
                        .iter_mut()
                        .zip(movable)
                        .map(|((terminals, points, _), movable)| LanePath {
                            points,
                            terminals: *terminals,
                            movable,
                        })
                        .collect::<Vec<_>>();
                    separate(&mut lanes, &blocks, 3.);
                }
                for ((t, points, _), (before, route, _)) in output.iter().zip(previous) {
                    fixed_changes += usize::from(before == t && route != points);
                }
                (
                    start.elapsed().as_micros(),
                    reused,
                    rerouted,
                    fixed_changes,
                    invalid,
                    output,
                )
            });
            let export=variants.iter().map(|(us,reused,rerouted,fixed,invalid,paths)|serde_json::json!({
                "us":us,"reused":reused,"rerouted":rerouted,"fixed_changes":fixed,"invalid":invalid,
                "points":paths.iter().map(|(_,points,_)|points.iter().map(|p|[p.x,p.y]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>();
            for (history, variant) in histories.iter_mut().zip(variants) {
                *history = variant.5;
            }
            frame["wirebay"] = export.into();
        }
        std::fs::write(
            input.join(format!("{name}-rust.json")),
            serde_json::to_vec(&frames).unwrap(),
        )
        .unwrap();
    }
}
