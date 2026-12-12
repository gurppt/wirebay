#[cfg(test)]
mod tests {
    use crate::{
        app::{App, PathPanel, Selection, View},
        commands::{Chord, Command, CTRL, ENTER},
        document::{Document, End, NormalMode},
        layout::p,
    };
    use wirebay::simulation::PathOutcome;

    #[test]
    fn simulation_submenu_installs_an_analog_destination_without_a_signal_source() {
        let mut app = App::with_document(1024, 600, Document::empty());
        app.toggle_menu(crate::app::Menu::Simulation);
        app.dispatch_key(Chord::new(ENTER, 0), ENTER);
        app.dispatch_key(Chord::new(0xff52, 0), 0xff52);
        app.dispatch_key(Chord::new(ENTER, 0), ENTER);
        assert!(app.menu.is_none() && app.source_picker.is_none());
        assert!(app.signal_sources.is_empty());
        let instance = app.doc.instance(app.doc.units().next().unwrap()).unwrap();
        assert_eq!(instance.library_key, "generic-sink-computer");
        assert_eq!(instance.definition.sockets.len(), 2);
        assert!(instance
            .definition
            .sockets
            .iter()
            .all(|s| s.role == crate::document::Role::Input));
        app.undo(false);
        assert_eq!(app.doc.count(), 0);
    }

    #[test]
    fn path_panel_captures_ordered_ports_renames_and_centers_the_diagnostic() {
        let mut a = App::with_document(1024, 600, Document::empty());
        let bay = a.doc.install_patchbay(1).unwrap();
        a.place_unit(bay);
        a.execute(Command::AddSignalSource);
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        let source = a.signal_sources[0].end.clone();
        let id = a
            .doc
            .connect(source.clone(), End::new(bay, "rear-top-1"))
            .unwrap();
        a.created(&[id]);
        a.cycle_normal_mode(bay, 1);
        a.execute(Command::ToggleSignal);
        a.execute(Command::PathTests);
        let panel = PathPanel::new(a.width, a.height);
        a.press(
            1,
            p(
                f64::from(panel.actions[0].x + 5),
                f64::from(panel.actions[0].y + 5),
            ),
            false,
            false,
        );
        let position = a.camera.screen(a.layout.anchor(&source));
        a.press(1, position, false, false);
        a.execute(Command::Front);
        a.focus(bay);
        let top = End::new(bay, "front-top-1");
        let bottom = End::new(bay, "front-bottom-1");
        a.press(
            1,
            a.front_camera.screen(a.front_layout.anchor(&top)),
            true,
            false,
        );
        a.press(
            1,
            a.front_camera.screen(a.front_layout.anchor(&bottom)),
            false,
            false,
        );
        assert!(a.paths.open);
        a.dispatch_key(Chord::new(b'a' as u32, CTRL), b'a' as u32);
        for key in "Écoute".chars() {
            a.dispatch_key(Chord::new(key as u32, 0), key as u32);
        }
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        assert_eq!(a.paths.cases[0].test.name, "Écoute");
        assert_eq!(a.paths.cases[0].result.outcome, PathOutcome::Broken);
        assert_eq!(a.paths.cases[0].result.location, top);
        a.press(
            1,
            p(f64::from(panel.outcome_x()), f64::from(panel.list.y + 8)),
            false,
            false,
        );
        assert!(!a.paths.open);
        let at = a.front_camera.screen(a.front_layout.anchor(&top));
        assert_eq!(
            at,
            p(
                f64::from(a.front_camera.viewport.x)
                    + f64::from(a.front_camera.viewport.width) / 2.,
                f64::from(a.front_camera.viewport.y)
                    + f64::from(a.front_camera.viewport.height) / 2.,
            )
        );
        a.cycle_normal_mode(bay, 1);
        assert_eq!(a.paths.cases[0].result.outcome, PathOutcome::Reached);
    }

    #[test]
    fn simulation_refreshes_after_a_mode_change_and_its_undo() {
        let mut a = App::with_document(1024, 600, Document::empty());
        a.execute(Command::AddSignalSource);
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        let source = a.signal_sources[0].end.clone();
        let bay = a.doc.install_patchbay(1).unwrap();
        a.place_unit(bay);
        let top = End::new(bay, "rear-top-1");
        let bottom = End::new(bay, "rear-bottom-1");
        let id = a.doc.connect(source, top).unwrap();
        a.created(&[id]);
        a.execute(Command::ToggleSignal);
        assert_eq!(a.signal_at(&bottom).unwrap().possible.len(), 1);
        a.cycle_normal_mode(bay, 1);
        assert!(a.signal_at(&bottom).is_none());
        a.cycle_normal_mode(bay, 1);
        assert_eq!(a.signal_at(&bottom).unwrap().confirmed.len(), 1);
        a.undo(false);
        assert!(a.signal_at(&bottom).is_none());
        a.execute(Command::ToggleSignal);
        assert!(a.signal.is_none());
    }

    #[test]
    fn new_bay_can_be_added_cabled_and_removed_in_both_views() {
        let mut a = App::with_document(1024, 600, Document::empty());
        assert!(a.camera.origin.x.is_finite() && a.front_camera.origin.y.is_finite());
        a.press(1, p(122., 42.), false, false);
        let field = crate::app::BayPanel::new(a.width, a.height).fields()[4];
        a.press(
            1,
            p(f64::from(field.x + 5), f64::from(field.y + 5)),
            false,
            false,
        );
        a.release();
        a.dispatch_key(Chord::new(b'a'.into(), crate::commands::CTRL), b'a'.into());
        for (base, keypad) in [(0xff9b, 0xffb3), (0xff99, 0xffb2)] {
            a.dispatch_key(Chord::from_event(base, keypad, 0), keypad);
        }
        a.dispatch_key(Chord::new(ENTER, 0), ENTER);
        let Selection::Unit(bay) = a.sel else {
            panic!("patchbay attendue")
        };
        assert_eq!(a.layout.blocks[&bay].patch_pairs, 32);
        assert_eq!(a.front_layout.blocks[&bay].patch_pairs, 32);
        a.undo(false);
        assert_eq!(a.doc.count(), 0);
        a.undo(true);
        assert_eq!(a.doc.count(), 1);
        a.execute(Command::Front);
        assert_eq!(a.view, View::Front);
        a.focus(bay);
        let block = &a.front_layout.blocks[&bay];
        let (left, right) = block.pair_span(32);
        let at = a.front_camera.screen(
            block.pos
                + p(
                    (left + right) / 2.,
                    (crate::layout::FRONT_MODES_TOP + crate::layout::FRONT_MODES_BOTTOM) / 2.,
                ),
        );
        a.press(1, at, false, false);
        assert_eq!(a.doc.normal_mode(bay, 32), Some(NormalMode::Thru));
        let top = End::new(bay, "front-top-32");
        let bottom = End::new(bay, "front-bottom-32");
        let id = a.doc.connect(top.clone(), bottom).unwrap();
        a.created(&[id]);
        a.focus(bay);
        a.execute(Command::Delete);
        assert!(a.layout.blocks.is_empty() && a.front_layout.blocks.is_empty());
        assert!(a.doc.cables.is_empty());
        a.undo(false);
        assert_eq!(a.doc.attached(&top), Some(id));
        assert_eq!(a.doc.normal_mode(bay, 32), Some(NormalMode::Thru));
        assert!(a.layout.blocks.contains_key(&bay) && a.front_layout.blocks.contains_key(&bay));
        a.undo(true);
        assert!(a.doc.cables.is_empty());
        assert!(a.doc.instance(bay).is_none());
    }
    #[test]
    fn install_snapshot_then_patch_without_touching_original_connections() {
        let mut a = App::new(1000, 532);
        a.focus(crate::document::reference_unit("DL241"));
        a.open_editor();
        let original = a.doc.cables.clone();
        a.editor_press(1, 100, 55, false, false);
        a.editor_press(1, 900, a.height - 65, false, false);
        a.editor.as_mut().unwrap().input = "Drawmer DL241".into();
        a.editor_key(crate::commands::Chord::new(0xff0d, 0), 0xff0d);
        assert!(a.editor.is_some());
        a.editor.as_mut().unwrap().input = "Drawmer B".into();
        a.editor_key(crate::commands::Chord::new(0xff0d, 0), 0xff0d);
        let Selection::Unit(u) = a.sel else {
            panic!("nouvel appareil attendu")
        };
        assert_eq!(a.doc.name(u), "Drawmer B");
        assert_eq!(a.doc.count(), 17);
        assert_eq!(original, a.doc.cables);
        let pin = End::new(u, "in1");
        let ids = a
            .doc
            .connect_range(
                std::slice::from_ref(&pin),
                &End::new(crate::document::reference_unit("PB-01"), "rear-bottom-9"),
                false,
            )
            .unwrap();
        a.created(&ids);
        assert!(a.doc.occupied(&pin));
        a.undo(false);
        assert!(!a.doc.occupied(&pin));
        a.undo(true);
        assert_eq!(a.doc.attached(&pin), Some(ids[0]));
        a.focus(u);
        a.open_editor();
        a.editor
            .as_mut()
            .unwrap()
            .draft
            .sockets
            .iter_mut()
            .find(|p| p.id == "in1")
            .unwrap()
            .label = "LEFT".into();
        a.editor_press(1, 100, 55, false, false);
        a.editor_press(1, 700, a.height - 65, false, false);
        assert_eq!(a.doc.socket(&pin).unwrap().label, "LEFT");
        assert_ne!(
            a.doc
                .socket(&End::new(crate::document::reference_unit("DL241"), "in1"))
                .unwrap()
                .label,
            "LEFT"
        );
    }
}

#[test]
fn group_move_preserves_relative_positions_and_is_undoable() {
    use crate::{
        app::{App, Drag},
        document::{reference_unit, Document},
        layout::p,
    };
    let mut a = App::with_document(1024, 600, Document::dense_console());
    let units = [reference_unit("PB-01"), reference_unit("PB-02")];
    let original = units.map(|unit| a.layout.blocks[&unit].pos);
    let links = a.doc.cables.clone();
    for row in 0..2 {
        a.press(
            1,
            p(55., f64::from(crate::app::LIST_START + row * a.step() + 2)),
            false,
            true,
        );
    }
    assert!(units.into_iter().all(|id| a.unit_selected(id)));
    let at = a
        .camera
        .screen(original[0] + p(a.layout.blocks[&units[0]].size.x / 2., 80.));
    a.press(1, at, false, false);
    assert!(matches!(a.drag, Some(Drag::Blocks { .. })));
    a.motion(at + p(40., 24.));
    a.release();
    let moved = units.map(|unit| a.layout.blocks[&unit].pos);
    assert_ne!(moved[0], original[0]);
    assert_eq!(moved[0] - original[0], moved[1] - original[1]);
    a.undo(false);
    assert_eq!(units.map(|unit| a.layout.blocks[&unit].pos), original);
    a.undo(true);
    assert_eq!(units.map(|unit| a.layout.blocks[&unit].pos), moved);
    assert_eq!(a.doc.cables, links);
}
