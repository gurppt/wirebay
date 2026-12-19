use super::*;

fn palette() -> scene::Palette {
    scene::Palette::from_theme(wirebay::theme::Theme::default(), [0; 10])
}

#[test]
fn signal_cache_follows_cable_and_source_history() {
    use wirebay::simulation::{Contact, Terminal};

    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let project = Project::load(&fixture).unwrap();
    let cable = &project.document.cables[&1];
    let source = Terminal::source_for(&project.document, &cable.a).unwrap();
    let destination = cable.b.clone();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    let reached = |state: &State| {
        state
            .signal
            .result
            .as_ref()
            .unwrap()
            .contact(&destination, Contact::Jack)
            .is_some_and(|signal| !signal.confirmed.is_empty())
    };

    state.toggle_sources(vec![source.clone()]);
    state.refresh_signal();
    assert!(reached(&state));
    state.disconnect(source.end.clone());
    assert!(state.signal.result.is_none());
    state.refresh_signal();
    assert!(!reached(&state));
    state.step_edit(false);
    state.refresh_signal();
    assert!(reached(&state));
    state.step_edit(false);
    state.refresh_signal();
    assert!(!reached(&state));
    state.step_edit(true);
    state.refresh_signal();
    assert!(reached(&state));
    assert_eq!(state.project.unwrap().sources, [source]);
}

#[test]
fn matrix_group_shift_keeps_cable_ids_and_undoes_in_one_step() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let mut project = Project::load(&fixture).unwrap();
    project.document.cables.clear();
    let size = (800, 600);
    let mut state = State::new(size.0, size.1, Some(project), None).unwrap();
    state.toggle_matrix(size);
    let click = |state: &mut State, x, y, modifiers| {
        assert!(state.matrix_press(
            ButtonPressEvent {
                detail: 1,
                event_x: x,
                event_y: y,
                state: modifiers,
                ..Default::default()
            },
            size
        ));
    };
    click(&mut state, 190, 125, KeyButMask::CONTROL);
    click(&mut state, 190, 144, KeyButMask::CONTROL);
    click(&mut state, 305, 83, KeyButMask::default());
    state.matrix_key(0xff0d, false, size);
    let bay = state.unit.unwrap();
    let at = |state: &State, column: usize| {
        state
            .project
            .as_ref()
            .unwrap()
            .document
            .attached(&End::new(bay, format!("rear-top-{column}")))
    };
    let ids = (at(&state, 1).unwrap(), at(&state, 2).unwrap());
    state.matrix_key(0xff53, true, size);
    assert_eq!(
        (at(&state, 1), at(&state, 2), at(&state, 3)),
        (None, Some(ids.0), Some(ids.1))
    );
    assert_eq!(state.history.len(false), 2);
    state.step_edit(false);
    assert_eq!(
        (at(&state, 1), at(&state, 2), at(&state, 3)),
        (Some(ids.0), Some(ids.1), None)
    );
}

#[test]
fn library_places_a_valid_model_into_an_empty_studio_with_stable_identity() {
    let size = (800, 600);
    let mut state = State::new(size.0, size.1, None, None).unwrap();
    state.open_library();
    for symbol in b"dl241" {
        assert!(state.library_key((*symbol).into(), false, size));
    }
    state.library_key(0xff0d, false, size);
    let unit = *state.selected_units.first().unwrap();
    let project = state.project.as_ref().unwrap();
    assert_eq!(
        project.document.instance(unit).unwrap().library_key,
        "DL241"
    );
    let position = project.layout.rear[&unit].position;
    state.step_edit(false);
    assert!(state
        .project
        .as_ref()
        .unwrap()
        .document
        .instance(unit)
        .is_none());
    state.step_edit(true);
    assert_eq!(
        state.project.as_ref().unwrap().layout.rear[&unit].position,
        position
    );
    assert!(state
        .project
        .as_ref()
        .unwrap()
        .document
        .instance(unit)
        .is_some());
}

#[test]
fn range_preview_is_read_only_and_commits_all_links_with_one_undo() {
    let mut document = wirebay::document::Document::empty();
    let from = document.install_patchbay(4).unwrap();
    let to = document.install_patchbay(4).unwrap();
    let sources = [End::new(from, "rear-top-2"), End::new(from, "rear-top-1")];
    let start = End::new(to, "rear-bottom-1");
    let occupied = document
        .connect(start.clone(), End::new(to, "rear-top-1"))
        .unwrap();
    let mut state = State::new(
        800,
        600,
        Some(Project {
            document,
            layout: Default::default(),
            sources: Vec::new(),
            tests: Vec::new(),
        }),
        None,
    )
    .unwrap();
    for source in &sources {
        state.toggle_wiring_port(source.clone());
    }
    state.preview_range(start);
    assert!(state.wiring.targets.is_empty());
    state.toggle_range_policy();
    assert_eq!(
        state.wiring.targets,
        [End::new(to, "rear-bottom-2"), End::new(to, "rear-bottom-3")]
    );
    assert_eq!(state.project.as_ref().unwrap().document.cables.len(), 1);
    let targets = state.wiring.targets.clone();
    state.commit_range();
    let doc = &state.project.as_ref().unwrap().document;
    let ids = sources.each_ref().map(|end| doc.attached(end).unwrap());
    assert!(ids
        .iter()
        .zip(&targets)
        .all(|(&id, target)| doc.attached(target) == Some(id)));
    assert_eq!(state.history.len(false), 1);
    state.step_edit(false);
    assert_eq!(
        state
            .project
            .as_ref()
            .unwrap()
            .document
            .cables
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [occupied]
    );
    state.step_edit(true);
    let doc = &state.project.as_ref().unwrap().document;
    assert!(ids
        .iter()
        .zip(&targets)
        .all(|(&id, target)| doc.attached(target) == Some(id)));
}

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
    assert_eq!(state.cam.zoom, 1.);
    assert!(studio::fit(state.project.as_ref().unwrap(), state.cam.viewport).zoom < 1.);
    assert!(state.click((20, 80), 800, 600));
    assert_eq!(state.cam.zoom, 1.);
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
fn document_transitions_keep_the_current_studio_until_explicit_confirmation() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let path = PathBuf::from(format!(
        "/tmp/opencode/wb-session-{}.wirebay.json",
        std::process::id()
    ));
    Project::load(&fixture).unwrap().save(&path, false).unwrap();
    let size = (800, 600);
    let mut state = State::new(size.0, size.1, None, None).unwrap();
    state.open_at_start(&path, size, None).unwrap();
    let unit = state.unit.unwrap();
    state.edit_mode(1);
    let updated = state
        .project
        .as_ref()
        .unwrap()
        .document
        .normal_mode(unit, 1);
    state.new_document(size);
    assert!(state.files.is_modal());
    let pal = palette();
    state.file_key(0xff1b, false, size, &pal);
    assert!(state.modified());
    assert_eq!(state.unit, Some(unit));
    state.new_document(size);
    state.file_key(0xff0d, false, size, &pal);
    assert!(!state.files.is_modal());
    assert_eq!(state.project.as_ref().unwrap().document.units().count(), 0);
    assert!(!state.history.can_step(false));
    assert_eq!(
        Project::load(&path).unwrap().document.normal_mode(unit, 1),
        updated
    );
    std::fs::remove_file(path).unwrap();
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
    state.quit_document((800, 600));
    assert!(state.files.is_modal());
    assert!(!state.files.quit);
    state.file_key(0xff1b, false, (800, 600), &palette());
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
    state.save_document((800, 600));
    assert!(!state.modified());
    assert_eq!(
        Project::load(&copy).unwrap().document.normal_mode(unit, 1),
        after
    );
    let saved = std::fs::read(&copy).unwrap();
    state.edit_mode(1);
    state.save_document((800, 600)); // Replaces only the copy it created, atomically.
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
    state.save_document((800, 600));
    assert!(state.status.starts_with("SAVE REFUSED: File changed"));
    assert_eq!(std::fs::read(&copy).unwrap(), externally_changed);
    assert!(state.modified());
    assert_eq!(std::fs::read(fixture).unwrap(), original_file);
    std::fs::remove_file(copy).unwrap();
}

#[test]
fn export_checks_studio_paths_and_replacement_confirmation() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let directory = std::env::temp_dir().join(format!("wb-export-test-{}", std::process::id()));
    std::fs::create_dir(&directory).unwrap();
    let active = directory.join("studio.wirebay.json");
    let alias = directory.join("alias.csv");
    let copy = directory.join("copy.wirebay.json");
    let csv = directory.join("cabling.csv");
    std::fs::copy(fixture, &active).unwrap();
    let original = std::fs::read(&active).unwrap();
    std::os::unix::fs::symlink(&active, &alias).unwrap();
    std::fs::write(&csv, b"old export").unwrap();

    let size = (800, 600);
    let pal = palette();
    let mut state = State::new(size.0, size.1, None, None).unwrap();
    state
        .open_at_start(&active, size, Some(copy.clone()))
        .unwrap();
    state.export_dialog(files::Export::Cables);
    for protected in [&active, &alias, &copy] {
        state.file_key('a' as u32, true, size, &pal);
        for ch in protected.file_name().unwrap().to_str().unwrap().chars() {
            state.file_key(ch as u32, false, size, &pal);
        }
        state.file_key(0xff0d, false, size, &pal);
        assert!(state.status.contains("other than the studio document"));
    }

    state.export_dialog(files::Export::Cables);
    state.file_key(0xff0d, false, size, &pal);
    assert!(state.files.is_modal());
    assert_eq!(std::fs::read(&csv).unwrap(), b"old export");
    std::fs::write(&csv, b"externally replaced export").unwrap();
    state.file_key(0xff0d, false, size, &pal);
    assert_eq!(std::fs::read(&csv).unwrap(), b"externally replaced export");
    assert!(state.status.starts_with("EXPORT REFUSED: File changed"));

    state.file_key(0xff0d, false, size, &pal);
    state.file_key(0xff0d, false, size, &pal);
    assert!(!state.files.is_modal());
    assert_eq!(
        std::fs::read_to_string(&csv).unwrap(),
        state.project.as_ref().unwrap().document.cable_csv()
    );
    assert!(!state.modified());
    assert_eq!(std::fs::read(&active).unwrap(), original);
    assert!(!copy.exists());
    for path in [active, alias, csv] {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(directory).unwrap();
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
        (state.cam.viewport.x + 1, state.cam.viewport.y + 1)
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
fn disconnecting_an_insert_branch_restores_the_complete_y_on_undo() {
    use wirebay::document::{reference_unit, Document};
    let mut project = Project {
        document: Document::studio(),
        sources: Vec::new(),
        tests: Vec::new(),
        layout: Default::default(),
    };
    let insert = End::new(reference_unit("CR1604"), "busL");
    let send = End::new(reference_unit("MICROVERB"), "in1");
    let return_end = End::new(reference_unit("MICROVERB"), "out1");
    let id = project
        .document
        .connect_insert_y(insert, send, return_end.clone())
        .unwrap();
    project
        .layout
        .routes
        .insert((id, true), RouteDrawing::default());
    let original = project.revision().unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    state.disconnect(return_end);
    let project = state.project.as_ref().unwrap();
    assert!(!project.document.cables.contains_key(&id));
    assert!(!project.layout.routes.contains_key(&(id, true)));
    state.step_edit(false);
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        original
    );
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
    state.cam.x = -150.;
    state.cam.y = -700.;
    state.cam.zoom = 0.18;
    let start = state
        .cam
        .point(f64::from(before[0] + 30), f64::from(before[1] + 10));
    let end = state
        .cam
        .point(f64::from(before[0] - 60), f64::from(before[1] - 60));
    let revision = state.project.as_ref().unwrap().revision().unwrap();
    state.begin_preview(placement::Moving::Rack(rack_id), start);
    state.preview_move(end);
    let preview = state.preview.take().unwrap();
    assert_ne!(
        preview.layout.frames[&rack_id]
            .rack
            .as_ref()
            .unwrap()
            .origin,
        before
    );
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        revision
    );
    assert!(!state.history.can_step(false));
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
    let to = state.cam.point(2200., -570.);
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
fn group_drop_previews_an_ordered_insertion_and_undoes_in_one_step() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let mut project = Project::load(&fixture).unwrap();
    let rack = |project: &Project, id: u32| {
        project.layout.frames[&id]
            .rack
            .as_ref()
            .unwrap()
            .order
            .clone()
    };
    project
        .layout
        .frames
        .get_mut(&2)
        .unwrap()
        .rack
        .as_mut()
        .unwrap()
        .origin = [1000, -900];
    let original_source = rack(&project, 1);
    let original_target = rack(&project, 2);
    let moved = &original_source[..2];
    let original_revision = project.revision().unwrap();
    let row = studio::unit_rect(&project, moved[0]).unwrap();
    let mut state = State::new(1024, 600, Some(project), None).unwrap();
    state.cam.x = -100.;
    state.cam.y = -1900.;
    state.cam.zoom = 0.24;
    let start = state
        .cam
        .point(f64::from(row.x + 10), f64::from(row.y + 10));
    let target = state.cam.point(2120., -1780.);
    state.selected_units.extend(moved.iter().copied());
    state.begin_preview(placement::Moving::Module(moved[0]), start);
    state.preview_move((target.0 + 2, target.1 + 3));
    state.preview_move(target);
    let preview = state.preview.as_ref().unwrap();
    assert!(!preview.conflict);
    assert_eq!(preview.destination, Some(2));
    assert_eq!(preview.lifted.len(), 2);
    assert_eq!(
        &preview.layout.frames[&2].rack.as_ref().unwrap().order[..2],
        moved
    );
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        original_revision
    );
    assert!(!state.history.can_step(false));

    state.finish_preview(target);
    let project = state.project.as_ref().unwrap();
    assert_eq!(rack(project, 1), original_source[2..]);
    assert_eq!(rack(project, 2), [moved, &original_target].concat());
    assert_eq!(state.history.len(false), 1);
    state.step_edit(false);
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        original_revision
    );
    state.step_edit(true);
    assert_eq!(
        rack(state.project.as_ref().unwrap(), 2),
        [moved, &original_target].concat()
    );
}

#[test]
fn split_uses_each_panes_camera_for_cross_face_drop_and_undo() {
    use patchbay::Side;
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let project = Project::load(&fixture).unwrap();
    let mut state = State::new(800, 600, Some(project), None).unwrap();
    state.toggle_split();
    assert_eq!(state.bay.side, Side::Rear);
    state.cam.zoom = 1.;
    let rear = state.active_projection();
    let second = state.other_projection().unwrap().camera.viewport;
    assert!(state.activate_at((second.x + 10, second.y + 10)));
    assert_eq!(state.bay.side, Side::Front);
    state.cam.x = 2.;
    state.cam.zoom = 1.25;
    let front = state.active_projection();
    assert_eq!(
        state.other_projection().unwrap().camera.zoom,
        rear.camera.zoom
    );
    let bay = state.unit.unwrap();
    let from = End::new(bay, "rear-top-24");
    let to = End::new(bay, "front-top-1");
    let project = state.project.as_ref().unwrap();
    assert!(project.document.validate_drop(&from, &to).is_ok());
    let start = studio::socket_position(project, rear, &from);
    let end = studio::socket_position(project, front, &to);
    let frame = Frame::new(800, 600);
    let mut pointer = pointer::Pointer::default();
    assert!(pointer.press(
        &mut state,
        ButtonPressEvent {
            detail: 1,
            event_x: start.0 as i16,
            event_y: start.1 as i16,
            ..Default::default()
        },
        &frame
    ));
    assert!(pointer.motion(
        &mut state,
        MotionNotifyEvent {
            event_x: end.0 as i16,
            event_y: end.1 as i16,
            ..Default::default()
        },
        &frame
    ));
    assert!(!state.history.can_step(false));
    assert!(pointer.release(
        &mut state,
        ButtonReleaseEvent {
            detail: 1,
            event_x: end.0 as i16,
            event_y: end.1 as i16,
            ..Default::default()
        }
    ));
    let doc = &state.project.as_ref().unwrap().document;
    let id = doc.attached(&from).unwrap();
    assert_eq!(doc.attached(&to), Some(id));
    assert!(doc.cables[&id].is_cross_face());
    state.step_edit(false);
    assert!(state
        .project
        .as_ref()
        .unwrap()
        .document
        .attached(&from)
        .is_none());
    state.step_edit(true);
    assert_eq!(
        state.project.as_ref().unwrap().document.attached(&from),
        Some(id)
    );

    state.rotate_split();
    let divider = state.divider().unwrap();
    assert_eq!(divider.h, 6);
    state.resize_split((divider.x + 8, divider.y + 60));
    assert!(state.divider().unwrap().y > divider.y);
    state.toggle_split();
    assert!(state.other_projection().is_none());
    assert_eq!(state.cam.zoom, rear.camera.zoom);
}

#[test]
fn group_delete_restores_rack_order_cables_and_multipair_reservations() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/wirebay-lab-base.wirebay.json");
    let mut project = Project::load(&fixture).unwrap();
    let units = [UnitId(1), UnitId(2)];
    let lanes = project
        .document
        .cables
        .iter()
        .filter(|(_, cable)| {
            !cable.is_front()
                && cable.third_end().is_none()
                && [cable.plug_a.plug, cable.plug_b.plug]
                    .into_iter()
                    .all(|plug| plug != wirebay::document::Plug::Unknown)
                && cable.ends().any(|end| units.contains(&end.unit))
        })
        .map(|(&id, _)| id)
        .take(2)
        .collect();
    let mut pair = project.document.propose_multipair(&lanes).unwrap();
    pair.name = "Removal test".into();
    let pair_id = project.document.next_multipair().unwrap();
    project
        .document
        .swap_multipair(pair_id, Some(pair.clone()))
        .unwrap();
    let cable = *lanes.first().unwrap();
    project
        .layout
        .routes
        .insert((cable, false), RouteDrawing::default());
    project.layout.unfolded.insert(units[0]);
    let original = project.revision().unwrap();
    let a_lane_end = project.document.cables[&cable].a.clone();
    let mut state = State::new(1024, 600, Some(project), None).unwrap();
    state.disconnect(a_lane_end);
    let project = state.project.as_ref().unwrap();
    assert_eq!(project.document.multipairs()[&pair_id], pair);
    assert_eq!(pair.connected(&project.document), 1);
    state.step_edit(false);
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        original
    );
    state.selected_units.extend(units);
    state.delete_modules();
    let project = state.project.as_ref().unwrap();
    assert!(units
        .iter()
        .all(|&id| project.document.instance(id).is_none()));
    assert_eq!(project.document.multipairs()[&pair_id], pair);
    assert_eq!(pair.connected(&project.document), 0);
    assert!(!project.layout.routes.contains_key(&(cable, false)));
    assert!(!project.layout.unfolded.contains(&units[0]));
    assert_eq!(state.history.len(false), 1);
    let copy = PathBuf::from(format!(
        "/tmp/opencode/wb-remove-test-{}.wirebay.json",
        std::process::id()
    ));
    project.save(&copy, false).unwrap();
    let loaded = Project::load(&copy).unwrap();
    assert_eq!(loaded.revision().unwrap(), project.revision().unwrap());
    std::fs::remove_file(copy).unwrap();

    state.step_edit(false);
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        original
    );
    state.step_edit(true);
    assert_eq!(
        state.project.as_ref().unwrap().revision().unwrap(),
        loaded.revision().unwrap()
    );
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
