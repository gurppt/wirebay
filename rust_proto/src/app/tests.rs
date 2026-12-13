use super::*;

#[test]
fn document_without_patchbay_still_opens_in_studio() {
    let project = Project {
        document: wirebay::document::Document::empty(),
        layout: Default::default(),
        sources: Vec::new(),
        tests: Vec::new(),
    };
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    assert!(state.overview);
    assert!(state.bay.pairs.is_empty());
    state.toggle_overview(800, 600);
    assert!(state.overview);
}

#[test]
fn studio_navigation_opens_real_patchbay_and_returns_to_racks() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let first = project
        .layout
        .frames
        .values()
        .find_map(|frame| frame.rack.as_ref())
        .unwrap();
    let id = first.order[0];
    let origin = first.origin;
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    assert!(state.overview);
    let global_zoom = state.cam.zoom;
    assert!(state.click((20, 80), 800, 600));
    assert!(state.cam.zoom > global_zoom);
    let studio_origin = (state.cam.x, state.cam.y);
    let point = (
        state.cam.viewport.x + (((origin[0] + 30) as f64 - state.cam.x) * state.cam.zoom) as i32,
        state.cam.viewport.y + (((origin[1] + 38) as f64 - state.cam.y) * state.cam.zoom) as i32,
    );
    assert!(state.click(point, 800, 600));
    assert!(!state.overview);
    assert_eq!(state.unit, Some(id));
    state.cam.anchor_zoom((300, 200), 1.25);
    let bay_zoom = state.cam.zoom;
    assert!(state.click((state.sidebar + 3 + 230, 35), 800, 600));
    assert!(state.overview);
    assert_eq!((state.cam.x, state.cam.y), studio_origin);
    state.toggle_overview(800, 600);
    assert_eq!(state.cam.zoom, bay_zoom);
}

#[test]
fn mode_edit_undo_redo_and_copy_never_replace_fixture() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let original_file = std::fs::read(&fixture).unwrap();
    let copy = std::path::PathBuf::from(format!(
        "/tmp/opencode/wb-mode-copy-test-{}.wirebay.json",
        std::process::id()
    ));
    assert!(!copy.exists());
    let project = Project::load(&fixture).unwrap();
    let mut state = State::new(800, 600, Some(project), Some(copy.clone())).unwrap();
    let unit = state.unit.unwrap();
    let before = state
        .project
        .as_ref()
        .unwrap()
        .document
        .normal_mode(unit, 1);
    state.edit_mode(1);
    let after = state
        .project
        .as_ref()
        .unwrap()
        .document
        .normal_mode(unit, 1);
    assert_ne!(before, after);
    assert!(state.modified());
    assert!(!state.may_exit()); // First close warns about unsaved changes.
    state.step_edit(false);
    assert_eq!(
        state
            .project
            .as_ref()
            .unwrap()
            .document
            .normal_mode(unit, 1),
        before
    );
    assert!(!state.modified());
    state.step_edit(true);
    state.save_copy();
    assert!(!state.modified());
    assert_eq!(
        Project::load(&copy).unwrap().document.normal_mode(unit, 1),
        after
    );
    let saved = std::fs::read(&copy).unwrap();
    state.edit_mode(1);
    state.save_copy(); // Replaces only the copy it created, atomically.
    let updated = std::fs::read(&copy).unwrap();
    assert_ne!(updated, saved);
    assert!(!state.modified());
    assert_eq!(
        Project::load(&copy).unwrap().document.normal_mode(unit, 1),
        state
            .project
            .as_ref()
            .unwrap()
            .document
            .normal_mode(unit, 1)
    );
    state.edit_mode(1);
    std::fs::write(&copy, [updated.as_slice(), b"\n"].concat()).unwrap();
    let externally_changed = std::fs::read(&copy).unwrap();
    state.save_copy();
    assert!(state.status.starts_with("SAVE REFUSED: COPY CHANGED"));
    assert_eq!(std::fs::read(&copy).unwrap(), externally_changed);
    assert!(state.modified());
    assert_eq!(std::fs::read(fixture).unwrap(), original_file);
    std::fs::remove_file(copy).unwrap();
}

#[test]
fn rear_drag_repatch_keeps_cable_identity_and_undo_restores_it() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    let unit = state.unit.unwrap();
    let from = End::new(unit, "rear-top-22");
    let to = End::new(unit, "rear-top-24");
    let occupied = End::new(unit, "rear-top-21");
    let doc = &state.project.as_ref().unwrap().document;
    let id = doc.attached(&from).unwrap();
    assert!(doc.attached(&to).is_none());
    assert!(doc.attached(&occupied).is_some());
    let original = doc.cables[&id].clone();
    state.patch_ports(from.clone(), occupied.clone());
    assert_eq!(
        state.project.as_ref().unwrap().document.cables[&id],
        original
    );
    state.patch_ports(from.clone(), to.clone());
    let doc = &state.project.as_ref().unwrap().document;
    assert_eq!(doc.attached(&to), Some(id));
    assert!(doc.attached(&from).is_none());
    assert!(state.modified());
    state.step_edit(false);
    assert_eq!(
        state.project.as_ref().unwrap().document.cables[&id],
        original
    );
    assert!(!state.modified());
    state.step_edit(true);
    assert_eq!(
        state.project.as_ref().unwrap().document.attached(&to),
        Some(id)
    );
}

#[test]
fn new_rear_cable_undo_redo_preserves_identity_without_touching_occupied_ports() {
    let project = Project::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json"),
    )
    .unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    let unit = state.unit.unwrap();
    let a = End::new(unit, "rear-top-24");
    let b = End::new(unit, "rear-bottom-24");
    let occupied = End::new(unit, "rear-top-22");
    let doc = &state.project.as_ref().unwrap().document;
    assert!(doc.attached(&a).is_none() && doc.attached(&b).is_none());
    let count = doc.cables.len();
    state.patch_ports(a.clone(), occupied.clone());
    assert_eq!(state.project.as_ref().unwrap().document.cables.len(), count);
    state.patch_ports(a.clone(), b.clone());
    let doc = &state.project.as_ref().unwrap().document;
    let id = doc.attached(&a).unwrap();
    let cable = doc.cables[&id].clone();
    assert_eq!(doc.attached(&b), Some(id));
    assert_eq!(doc.cables.len(), count + 1);
    state.step_edit(false);
    assert!(state
        .project
        .as_ref()
        .unwrap()
        .document
        .attached(&a)
        .is_none());
    state.step_edit(true);
    assert_eq!(state.project.as_ref().unwrap().document.cables[&id], cable);
    let copy = PathBuf::from(format!(
        "/tmp/opencode/wb-create-cable-test-{}.wirebay.json",
        std::process::id()
    ));
    assert!(!copy.exists());
    state.project.as_ref().unwrap().save(&copy, false).unwrap();
    assert_eq!(Project::load(&copy).unwrap().document.cables[&id], cable);
    std::fs::remove_file(copy).unwrap();
}

#[test]
fn disconnect_on_studio_background_restores_cable_and_routes_on_undo() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let project = Project::load(&fixture).unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    let unit = state.unit.unwrap();
    let from = End::new(unit, "rear-top-22");
    let id = state
        .project
        .as_ref()
        .unwrap()
        .document
        .attached(&from)
        .unwrap();
    let original = state.project.as_ref().unwrap().document.cables[&id].clone();
    let route = RouteDrawing::default();
    // A saved route is document presentation data belonging to the cable.
    state
        .project
        .as_mut()
        .unwrap()
        .layout
        .routes
        .insert((id, false), route.clone());
    assert!(studio::empty_canvas(
        state.project.as_ref().unwrap(),
        state.cam,
        (state.cam.viewport.x + 3, state.cam.viewport.y + 3)
    ));
    state.disconnect(from.clone());
    assert!(state
        .project
        .as_ref()
        .unwrap()
        .document
        .attached(&from)
        .is_none());
    assert!(!state
        .project
        .as_ref()
        .unwrap()
        .layout
        .routes
        .contains_key(&(id, false)));
    state.step_edit(false);
    let project = state.project.as_ref().unwrap();
    assert_eq!(project.document.cables[&id], original);
    assert_eq!(project.layout.routes[&(id, false)], route);
    state.step_edit(true);
    let project = state.project.as_ref().unwrap();
    assert!(!project.document.cables.contains_key(&id));
    assert!(!project.layout.routes.contains_key(&(id, false)));
    let copy = PathBuf::from(format!(
        "/tmp/opencode/wb-disconnect-test-{}.wirebay.json",
        std::process::id()
    ));
    assert!(!copy.exists());
    project.save(&copy, false).unwrap();
    assert!(!Project::load(&copy)
        .unwrap()
        .document
        .cables
        .contains_key(&id));
    std::fs::remove_file(copy).unwrap();
}

#[test]
fn move_rack_and_transfer_module_keep_ids_cables_and_saved_layout_valid() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let project = Project::load(&fixture).unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    let (rack_id, unit) = state
        .project
        .as_ref()
        .unwrap()
        .layout
        .frames
        .iter()
        .find_map(|(&id, frame)| frame.rack.as_ref().map(|rack| (id, rack.order[0])))
        .unwrap();
    let before = state.project.as_ref().unwrap().layout.frames[&rack_id]
        .rack
        .as_ref()
        .unwrap()
        .origin;
    let start = state
        .cam
        .point(f64::from(before[0] + 30), f64::from(before[1] + 10));
    let end = state
        .cam
        .point(f64::from(before[0] + 74), f64::from(before[1] + 42));
    state.move_rack(rack_id, start, end);
    let moved = state.project.as_ref().unwrap().layout.frames[&rack_id]
        .rack
        .as_ref()
        .unwrap()
        .origin;
    assert_ne!(before, moved);
    state.step_edit(false);
    assert_eq!(
        state.project.as_ref().unwrap().layout.frames[&rack_id]
            .rack
            .as_ref()
            .unwrap()
            .origin,
        before
    );
    state.step_edit(true);
    assert_eq!(
        state.project.as_ref().unwrap().layout.frames[&rack_id]
            .rack
            .as_ref()
            .unwrap()
            .origin,
        moved
    );
    let original_cables = state.project.as_ref().unwrap().document.cables.clone();
    let row = studio::unit_rect(state.project.as_ref().unwrap(), unit).unwrap();
    let from = state.cam.point(f64::from(row.x + 30), f64::from(row.y + 5));
    let to = state.cam.point(2800., 1200.);
    state.move_unit(unit, from, to);
    let project = state.project.as_ref().unwrap();
    assert!(!project.layout.frames[&rack_id].members.contains(&unit));
    assert_eq!(project.document.cables, original_cables);
    assert!(studio::unit_rect(project, unit).is_some());
    state.step_edit(false);
    assert!(state.project.as_ref().unwrap().layout.frames[&rack_id]
        .members
        .contains(&unit));
    state.step_edit(true);
    let copy = PathBuf::from(format!(
        "/tmp/opencode/wb-move-test-{}.wirebay.json",
        std::process::id()
    ));
    assert!(!copy.exists());
    state.project.as_ref().unwrap().save(&copy, false).unwrap();
    let loaded = Project::load(&copy).unwrap();
    assert!(!loaded.layout.frames[&rack_id].members.contains(&unit));
    assert_eq!(loaded.document.cables, original_cables);
    std::fs::remove_file(copy).unwrap();
}

#[test]
fn fold_state_is_persisted_and_participates_in_undo_redo() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let project = Project::load(&fixture).unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    let unit = state.unit.unwrap();
    assert!(!state
        .project
        .as_ref()
        .unwrap()
        .layout
        .unfolded
        .contains(&unit));
    state.selected_port = Some(End::new(unit, "rear-top-24"));
    state.toggle_fold();
    assert!(state
        .project
        .as_ref()
        .unwrap()
        .layout
        .unfolded
        .contains(&unit));
    state.step_edit(false);
    assert!(!state
        .project
        .as_ref()
        .unwrap()
        .layout
        .unfolded
        .contains(&unit));
    state.step_edit(true);
    let copy = PathBuf::from(format!(
        "/tmp/opencode/wb-fold-test-{}.wirebay.json",
        std::process::id()
    ));
    assert!(!copy.exists());
    state.project.as_ref().unwrap().save(&copy, false).unwrap();
    assert!(Project::load(&copy)
        .unwrap()
        .layout
        .unfolded
        .contains(&unit));
    std::fs::remove_file(copy).unwrap();
}
