use super::*;
use wirebay::selection_mode::SelectionMode;

#[test]
fn box_selection_uses_effective_rack_geometry_and_set_modes() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let rack = &layout::racks(&project)[0];
    let (unit, rect) = rack.members[0];
    let cam = Camera {
        x: rect.x as f64 - 20.0,
        y: rect.y as f64 - 20.0,
        zoom: 1.0,
        viewport: Rect {
            x: 100,
            y: 50,
            w: 800,
            h: 500,
        },
    };
    let point = cam.point((rect.x + 5) as f64, (rect.y + 5) as f64);
    let selected = select_units(
        &project,
        cam,
        point,
        (point.0 + 2, point.1 + 2),
        &BTreeSet::new(),
        SelectionMode::Replace,
    );
    assert_eq!(selected, BTreeSet::from([unit]));
    assert_eq!(
        select_units(
            &project,
            cam,
            point,
            point,
            &selected,
            SelectionMode::Toggle
        ),
        BTreeSet::new()
    );
    assert_eq!(
        select_units(
            &project,
            cam,
            (cam.viewport.x - 20, cam.viewport.y - 20),
            (cam.viewport.x - 10, cam.viewport.y - 10),
            &selected,
            SelectionMode::Replace
        ),
        BTreeSet::new()
    );
}

#[test]
fn fixture_canvas_composes_every_real_unit_and_all_physical_bay_pairs() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let racks = layout::racks(&project);
    assert_eq!(racks.len(), 6);
    for (i, rack) in racks.iter().enumerate() {
        assert!(racks[..i]
            .iter()
            .all(|other| !other.rect.intersection(rack.rect).visible()));
    }
    let mut units: Vec<_> = racks
        .iter()
        .flat_map(|rack| rack.members.iter().map(|(id, _)| *id))
        .chain(layout::free(&project).iter().map(|(id, _)| *id))
        .collect();
    units.sort();
    units.dedup();
    assert_eq!(units.len(), 33);
    assert_eq!(project.document.cables.len(), 125);
    for id in units {
        if project.document.is_bay(id) {
            let bay = patchbay::Bay::from_project(&project, id, Side::Rear).unwrap();
            assert_eq!(bay.visible().len(), project.document.patch_pairs(id));
            if project.document.name(id).contains("Samson") {
                assert_eq!(bay.visible().len(), 24);
            }
            let row = layout::racks(&project)
                .into_iter()
                .flat_map(|rack| rack.members)
                .find(|(member, _)| *member == id)
                .unwrap()
                .1;
            assert_eq!(row.h, patchbay::HEIGHT);
            assert!(row.w >= patchbay::Geometry::width(bay.pairs.len()));
            let geometry = patchbay::Geometry::in_panel(row, bay.pairs.len());
            assert!(row.contains(geometry.jack(0, true)));
            assert!(row.contains(geometry.jack(bay.pairs.len() - 1, false)));
        }
    }
}

#[test]
fn dense_modules_use_distinct_rows_with_the_same_card_on_both_faces() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let unit = project.document.find_alias("mackie").unwrap();
    let row = unit_rect(&project, unit).unwrap();
    let mut positions = BTreeSet::new();
    let mut levels = BTreeSet::new();
    ports(&project.document, unit, row, Side::Rear, |_, point| {
        assert!(row.contains(point));
        assert!(positions.insert(point));
        levels.insert(point.1);
    });
    assert!(levels.len() > 2);
    assert!(row.h > 150);
    ports(&project.document, unit, row, Side::Front, |_, point| {
        assert!(row.contains(point))
    });
}

#[test]
fn front_and_rear_share_rack_geometry_but_keep_physical_socket_ids() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let row = layout::racks(&project)[0].members[0].1;
    let unit = layout::racks(&project)[0].members[0].0;
    let cam = Camera {
        x: row.x as f64 - 10.0,
        y: row.y as f64 - 10.0,
        zoom: 2.0,
        viewport: Rect {
            x: 0,
            y: 0,
            w: 2000,
            h: 800,
        },
    };
    let mut rear = None;
    let mut front = None;
    ports(&project.document, unit, row, Side::Rear, |socket, point| {
        if socket.id == "rear-top-24" {
            rear = Some(point);
        }
    });
    ports(
        &project.document,
        unit,
        row,
        Side::Front,
        |socket, point| {
            if socket.id == "front-top-1" {
                front = Some(point);
            }
        },
    );
    let rear = rear.unwrap();
    let front = front.unwrap();
    assert_eq!(rear.0, front.0); // First visible column, mirrored number.
    assert_eq!(
        port_hit(
            &project,
            cam,
            cam.point(rear.0 as f64, rear.1 as f64),
            Side::Rear
        ),
        Some(End::new(unit, "rear-top-24"))
    );
    assert_eq!(
        port_hit(
            &project,
            cam,
            cam.point(front.0 as f64, front.1 as f64),
            Side::Front
        ),
        Some(End::new(unit, "front-top-1"))
    );
}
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
    let rows = &layout::racks(&project)[0].members;
    let point = |i: usize| {
        let row = rows[i].1;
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
                    + ((rows[1].1.x + 20) as f64 - close.x).mul_add(close.zoom, 0.) as i32,
                close.viewport.y
                    + ((rows[1].1.y + 20) as f64 - close.y).mul_add(close.zoom, 0.) as i32,
            )
        ),
        Some(rack.order[1])
    );
}

#[test]
fn socket_hit_uses_rear_physical_id_and_document_cables() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let rack = project
        .layout
        .frames
        .values()
        .find_map(|frame| frame.rack.as_ref())
        .unwrap();
    let unit = rack.order[0];
    let row = layout::racks(&project)[0].members[0].1;
    let cam = focus(
        &project,
        Rect {
            x: 142,
            y: 50,
            w: 658,
            h: 530,
        },
        0,
    )
    .unwrap();
    assert_eq!(cam.zoom, 1.);
    let mut endpoints = Vec::new();
    ports(&project.document, unit, row, Side::Rear, |socket, point| {
        endpoints.push((socket.id.clone(), point));
    });
    assert_eq!(endpoints.len(), 48); // One face only, not the 96 front+rear sockets.
    let top = endpoints
        .iter()
        .find(|(id, _)| id == "rear-top-24")
        .unwrap();
    let point = cam.point(top.1 .0 as f64, top.1 .1 as f64);
    let found = port_hit(&project, cam, point, Side::Rear).unwrap();
    assert_eq!(found, End::new(unit, "rear-top-24"));
    assert!(project.document.socket(&found).is_some());
    assert!(endpoints.iter().all(|(id, _)| !id.starts_with("front-")));
    let rows = unit_rects(&project).into_iter().collect();
    let anchor = |end: &End| cable::anchor(&project, &rows, end, Side::Rear);
    let a = project
        .document
        .cables
        .values()
        .find(|c| anchor(&c.a).is_some() && anchor(&c.b).is_some())
        .unwrap();
    assert_ne!(anchor(&a.a), anchor(&a.b));
}
