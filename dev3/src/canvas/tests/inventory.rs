use super::*;
use crate::model::Mode;

fn choose(c: &mut Canvas, model: Model) {
    c.click(sidebar::LIBRARY.center());
    let (row, _) = c
        .library
        .as_ref()
        .unwrap()
        .rows()
        .find(|&(_, m)| m == model)
        .unwrap();
    c.click(row.center());
}

fn add(c: &mut Canvas, model: Model) -> Device {
    choose(c, model);
    let origin = c.library.as_ref().unwrap().origin;
    c.click(library::ADD.translated(origin).center());
    assert!(c.library.is_some());
    c.click(library::CLOSE.translated(origin).center());
    assert!(c.library.is_none());
    let d = c.selected.unwrap();
    assert!(matches!(d, Device::Native(_, m) if m == model));
    d
}

fn connect(c: &mut Canvas, from: (usize, Jack), to: (usize, Jack)) -> u64 {
    assert!(c.press(socket(c, from.0, from.1)));
    c.release(socket(c, to.0, to.1));
    let id = c.wiring.patch.occupied(from.1).unwrap();
    assert_eq!(c.wiring.patch.occupied(to.1), Some(id));
    id
}

#[test]
fn floating_library_filters_and_blocks_canvas_commands_until_closed() {
    let mut c = Canvas::new(1024, 600);
    let added = add(&mut c, Model::Delay);
    let camera = c.panes[0].camera.clone();
    c.click(sidebar::LIBRARY.center());
    let origin = c.library.as_ref().unwrap().origin;
    c.press((origin.0 + 100, origin.1 + 20));
    c.release((120, 60));
    let moved = c.library.as_ref().unwrap().origin;
    assert_eq!(moved, (20, 40));
    c.click((140, 16));
    c.click(sidebar::COLLAPSE.center());
    assert!(!c.zoom((980, 300), true));
    assert!(!c.local_view((320, 16), false));
    assert!(!c.history(false, None));
    c.key(0xffff);
    assert_eq!(c.selected, Some(added));
    assert_eq!(c.panes[0].side, Rear);
    assert!(c.panes[0].camera == camera);
    assert!(!c.sidebar.collapsed);

    c.click(library::category_row(4).translated(moved).center());
    assert_eq!(c.library.as_ref().unwrap().rows().count(), 4);
    for ch in "ReVx".chars() {
        c.key(ch as u32);
    }
    c.click(library::ADD.translated(moved).center());
    assert_eq!(c.library.as_ref().unwrap().rows().count(), 0);
    c.key(0xff08);
    assert_eq!(
        c.library.as_ref().unwrap().rows().next().unwrap().1,
        Model::Reverb
    );
    c.key(0xff0d);
    assert_eq!(c.library.as_ref().unwrap().origin, moved);
    assert!(matches!(c.selected, Some(Device::Native(_, Model::Reverb))));
    assert!(!c.history(false, None));
    c.click(library::CLOSE.translated(moved).center());
    assert!(c.history(false, None));
    assert!(c.studio.placement.devices().any(|d| d == added));
}

#[test]
fn repeated_adds_and_three_rename_gestures_keep_each_samson_independent() {
    let mut c = Canvas::new(1024, 600);
    choose(&mut c, Model::Samson);
    let origin = c.library.as_ref().unwrap().origin;
    let add = library::ADD.translated(origin).center();
    c.click(add);
    let second = c.selected.unwrap();
    c.click(add);
    let third = c.selected.unwrap();
    assert_ne!(second, third);
    assert_eq!(c.wiring.bay.states.len(), 3);
    c.click(library::CLOSE.translated(origin).center());
    let row = |i| (90, sidebar::TOP + sidebar::ROW * i + sidebar::ROW / 2);
    let name = |c: &mut Canvas, text: &str| {
        assert!(c.rename.is_some());
        for ch in text.chars() {
            c.key(ch as u32);
        }
        c.key(0xff0d);
    };
    c.click(row(2));
    assert!(!c.rename_row(row(10), true));
    assert!(c.rename_row(row(2), true));
    name(&mut c, "pb1");
    assert!(c.local_view(row(10), false));
    name(&mut c, "pb2");
    c.click(row(11));
    let old = c.wiring.bay.tag(third);
    let label = crate::panel::tag_rect(c.studio.rear.rect(third), &old);
    c.click(screen(&c, 0, label.center()));
    name(&mut c, "pb3");
    for (device, expected) in [(SAMSON, "pb1"), (second, "pb2"), (third, "pb3")] {
        assert_eq!(c.wiring.bay.name(device), expected);
    }
    assert!(c.history(false, None));
    assert_eq!(c.wiring.bay.tag(third), old);
    assert_eq!(c.wiring.bay.tag(second), "pb2");
    assert!(c.history(true, None));
    c.click(row(11));
    assert!(c.key(0xffff));
    assert!(!c.wiring.bay.aliases.contains_key(&third));
    assert!(c.history(false, None));
    assert_eq!(c.wiring.bay.tag(third), "pb3");
    assert_eq!(Canvas::new(800, 600).wiring.bay.name(SAMSON), "Samson");
}

#[test]
fn sidebar_refits_only_untouched_cameras_in_single_and_split_views() {
    let mut c = Canvas::new(800, 600);
    let original = c.panes[0].camera.clone();
    c.click(sidebar::COLLAPSE.center());
    assert_eq!(c.panes[0].camera.percent(), 100);
    assert!(c.pane_at(sidebar::TAB.center()).is_none());
    c.click(sidebar::TAB.center());
    assert!(c.panes[0].camera == original);
    c.action(Action::Split(Axis::Columns));
    let right = c.panes[1].view.center();
    c.zoom(right, true);
    c.pan(1, (30, -32));
    let manual = c.panes[1].camera.clone();
    c.click(sidebar::COLLAPSE.center());
    assert_eq!(c.panes[0].camera.percent(), 50);
    let pane = &c.panes[1];
    assert_eq!(pane.camera.percent(), manual.percent());
    assert_eq!(
        pane.camera.logical_pixel(pane.view.center()),
        manual.logical_pixel(right)
    );
    c.click(sidebar::TAB.center());
    assert!(c.panes[1].camera == manual);
}

#[test]
fn sidebar_follows_transfers_scrolls_and_picks_only_visible_instances() {
    let mut c = Canvas::new(800, 600);
    let row = |i| (90, sidebar::TOP + sidebar::ROW * i + sidebar::ROW / 2);
    c.click(row(7)); // Fold free devices, then transfer a rack module into the group.
    let d = c.studio.rear.rect(DRAWMER);
    c.press(screen(&c, 0, (d.x + 40, d.y + 12)));
    c.release(screen(&c, 0, (500, 410)));
    c.click(row(7));
    assert_eq!(c.selected, Some(DELAY));
    c.click(row(9));
    assert_eq!(c.selected, Some(DRAWMER));
    assert!(c.history(false, None));
    let mut latest = DELAY;
    for _ in 0..7 {
        latest = add(&mut c, Model::Delay);
    }
    let camera = c.panes[0].camera.clone();
    assert!(c.zoom(row(2), true));
    c.click((90, 599));
    assert_eq!(c.selected, Some(latest));
    assert!(c.panes[0].camera == camera);
    c.click(row(2));
    assert_eq!(c.selected, Some(SAMSON));
    assert!(c.zoom(row(2), false));
    c.click(row(14));
    assert_eq!(c.selected, Some(latest));
}

fn assert_clear(c: &Canvas, device: Device) {
    use crate::placement::Layer;
    for side in [Front, Rear] {
        let layout = c.studio.layout(side);
        let placement = c.studio.placement_for(side);
        let rect = layout.rect(device);
        assert_eq!(placement.devices().filter(|&d| d == device).count(), 1);
        for layer in &placement.layers {
            let obstacle = match *layer {
                Layer::Rack(n) => layout.rack(placement, n).bounds,
                Layer::Free(d, _) if d == device => continue,
                Layer::Free(d, _) => layout.rect(d),
            };
            let overlap = obstacle.intersect(rect);
            assert!(overlap.w == 0 || overlap.h == 0);
        }
    }
}

#[test]
fn insertion_respects_racks_and_free_modules_from_either_split_pane() {
    let mut c = Canvas::new(800, 600);
    c.action(Action::Split(Axis::Rows));
    for (i, model) in [(1, Model::Delay), (0, Model::Samson), (1, Model::Umc1820)] {
        let side = c.panes[i].side;
        c.action(Action::Face(i, side));
        let other = c.panes[1 - i].camera.clone();
        let device = add(&mut c, model);
        assert!(c.panes[1 - i].camera == other);
        let pane = &c.panes[i];
        let area = pane.camera.project(c.studio.layout(side).rect(device));
        assert_eq!(area.intersect(pane.view), area);
        assert_clear(&c, device);
    }
}

#[test]
fn unlinked_inventory_restores_both_layouts_after_add_and_delete() {
    let mut c = Canvas::new(1024, 600);
    c.click((140, 16));
    c.click(chrome::LINK.center());
    let delay = c.studio.front.rect(DELAY);
    let grab = screen(&c, 0, delay.center());
    assert!(c.press(grab));
    c.release((grab.0 + 190, grab.1));
    let placements = |c: &Canvas| [Front, Rear].map(|s| c.studio.placement_for(s).clone());
    let before = placements(&c);
    assert_ne!(before[0], before[1]);
    let added = add(&mut c, Model::Delay);
    assert_clear(&c, added);
    let after = placements(&c);
    assert!(c.history(false, None));
    assert_eq!(placements(&c), before);
    assert!(c.history(true, None));
    assert_eq!(placements(&c), after);
    c.click(screen(&c, 0, c.studio.front.rect(DELAY).center()));
    assert_eq!(c.selected, Some(DELAY));
    assert!(c.key(0xffff));
    let deleted = placements(&c);
    for p in &deleted {
        assert!(!p.devices().any(|d| d == DELAY));
        assert!(p.devices().any(|d| d == added));
    }
    assert!(c.history(false, None));
    assert_eq!(placements(&c), after);
    assert!(c.history(true, None));
    assert_eq!(placements(&c), deleted);
    assert!(!c.studio.linked());
}

#[test]
fn catalog_places_the_eight_physical_templates_without_shifting_the_scene() {
    use Model::*;
    let mut c = Canvas::new(800, 600);
    let before = c.studio.placement.clone();
    choose(&mut c, Delay);
    assert!(c.key(0xff1b));
    assert!(!c.history(false, None));
    for (model, title, size, counts) in [
        (Drawmer, "Drawmer DL241", (284, 86), [0, 4]),
        (Alesis, "Alesis 3630", (284, 86), [0, 4]),
        (Umc1820, "Behringer UMC1820", (784, 86), [4, 16]),
        (Samson, "Samson S-Patch Plus", (784, 216), [48, 48]),
        (Delay, "Delay", (184, 86), [2, 0]),
        (Reverb, "Reverb", (184, 86), [2, 0]),
        (Fuzz, "Fuzz", (184, 86), [2, 0]),
        (Distortion, "Distortion", (184, 86), [2, 0]),
    ] {
        let d = add(&mut c, model);
        let rear = c.studio.rear.rect(d);
        assert_eq!((rear.w, rear.h), size);
        for (side, count) in [Front, Rear].into_iter().zip(counts) {
            let layout = c.studio.layout(side);
            assert_eq!(layout.rect(d), layout.reflect(rear));
            let module = layout.modules.iter().find(|m| m.device == d).unwrap();
            assert_eq!(module.title, title);
            assert_eq!(module.body, model.definition().color);
            let jacks: Vec<_> = layout.jacks().filter(|(j, _)| j.device() == d).collect();
            assert_eq!(jacks.len(), count);
            for &(j, rect) in &jacks {
                assert_eq!(layout.hit(&c.studio.placement, rect.center()), Some(j));
            }
            if count == 2 {
                assert_eq!(jacks[0].0, Jack::Unit(d, Port::Out(1)));
                assert_eq!(jacks[1].0, Jack::Unit(d, Port::In(1)));
                assert!(jacks[0].1.x < jacks[1].1.x);
            }
        }
        assert!(c.history(false, None));
        assert_eq!(c.studio.placement, before);
        assert!(!c.wiring.bay.states.contains_key(&d));
    }
}

#[test]
fn two_delays_move_patch_and_undo_independently_across_views() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Face(0, Front));
    let original = c.studio.layout(Front).rect(DELAY);
    let second = add(&mut c, Model::Delay);
    assert_ne!(DELAY, second);
    assert_eq!(c.studio.layout(Front).rect(second).y, original.y);
    assert!(c.history(false, None));
    assert!(!c.studio.placement.devices().any(|d| d == second));
    assert!(c.history(true, None));
    assert_eq!(c.selected, Some(second));
    let center = c.studio.layout(Front).rect(second).center();
    assert!(c.press(screen(&c, 0, center)));
    c.release(screen(
        &c,
        0,
        (original.right() + 104, original.center().1 + 90),
    ));
    let front = c.studio.layout(Front);
    assert_eq!(front.rect(DELAY), original);
    assert_eq!(front.rect(second).center().1, original.center().1 + 90);
    assert_eq!(
        front.rect(second),
        front.reflect(c.studio.rear.rect(second))
    );

    c.action(Action::Split(Axis::Columns));
    let out = |d| Jack::Unit(d, Port::Out(1));
    let line = |n| Jack::Unit(UMC, Port::Line(n));
    let first_id = connect(&mut c, (0, out(DELAY)), (1, line(1)));
    let second_id = connect(&mut c, (0, out(second)), (1, line(2)));
    assert_ne!(first_id, second_id);
    c.action(Action::Tidy(1));
    c.render();
    for id in [first_id, second_id] {
        assert!(
            c.cords()
                .relations(1)
                .iter()
                .any(|g| g.targets() == [Target::Cord(id)])
        );
    }
    let before = c.wiring.patch.clone();
    let positions = c.studio.placement.clone();
    for d in [DELAY, second] {
        c.click(screen(&c, 0, c.studio.layout(Front).rect(d).center()));
        assert_eq!(c.selected, Some(d));
    }
    assert!(c.key(0xffff));
    c.render();
    assert!(c.wiring.patch.link(second_id).is_none());
    assert_eq!(c.wiring.patch.occupied(line(2)), None);
    assert_eq!(c.wiring.patch.occupied(out(DELAY)), Some(first_id));
    assert_eq!(c.studio.layout(Front).rect(DELAY), original);
    for side in [Front, Rear] {
        assert!(
            !c.studio
                .layout(side)
                .modules
                .iter()
                .any(|m| m.device == second)
        );
    }
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch, before);
    assert_eq!(c.studio.placement, positions);
    c.point_at(Some(socket(&c, 0, out(second))));
    assert_eq!(c.hover, Some((0, out(second))));
    c.render();
    assert!(c.history(true, None));
    assert_eq!(c.wiring.patch.occupied(line(1)), Some(first_id));
    assert_eq!(c.wiring.patch.occupied(line(2)), None);
    assert!(c.panes[1].rear.tidy);
    c.render();
}

#[test]
fn samson_strips_modes_and_contacts_belong_to_each_instance() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Face(0, Front));
    let other = add(&mut c, Model::Samson);
    let front = c.studio.layout(Front);
    let rect = front.rect(other);
    let local = |r: Rect| r.translated((rect.x, rect.y)).center();
    let section = &front.sections[0];
    let index = section.strip as usize;
    let switch = local(front.switch(15));
    let name = c.wiring.bay.states[&SAMSON].names[index].clone();
    c.click(screen(&c, 0, local(section.rect)));
    c.key('X' as u32);
    c.key(0xff0d);
    c.click(screen(&c, 0, switch));
    assert_eq!(c.wiring.bay.states[&SAMSON].names[index], name);
    assert_eq!(c.wiring.bay.states[&SAMSON].modes[14], Mode::Normal);
    assert_eq!(c.wiring.bay.states[&other].modes[14], Mode::Half);
    let driver = Jack::Unit(UMC, Port::Out(1));
    let top = Jack::Bay(other, Rear, Row::Top, 15);
    c.action(Action::Face(0, Rear));
    connect(&mut c, (0, driver), (0, top));
    // Same pair number on different bays is isolated until explicitly bridged.
    let bridge = [
        Jack::Bay(other, Front, Row::Top, 15),
        Jack::Bay(SAMSON, Front, Row::Bottom, 15),
    ];
    assert!(
        c.wiring
            .patch
            .check_splits(&c.wiring.bay, None, &bridge, false)
            .is_err()
    );
    c.action(Action::Face(0, Front));
    c.click(screen(&c, 0, local(Rect::new(20, 6, 40, 16))));
    assert_eq!(c.selected, Some(other));
    let before = c.wiring.patch.clone();
    c.key(0xff08);
    assert!(!c.wiring.bay.states.contains_key(&other));
    assert_eq!(c.wiring.patch.occupied(driver), None);
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch, before);
    assert_eq!(c.wiring.bay.states[&other].names[index], "X");
    assert_eq!(c.wiring.bay.states[&other].modes[14], Mode::Half);
}

#[test]
fn removing_racked_bay_keeps_reserved_lanes_and_restores_the_whole_y() {
    let mut c = Canvas::new(800, 600);
    let before = c.wiring.patch.clone();
    let positions = c.studio.placement.clone();
    c.delete_device(SAMSON);
    assert!(c.wiring.patch.links.is_empty());
    assert!(c.wiring.patch.ys.is_empty());
    assert_eq!(c.wiring.patch.pairs, before.pairs);
    c.action(Action::Tidy(0));
    c.render();
    check_edit(&mut c, &before);
    assert!(c.history(false, None));
    assert_eq!(c.studio.placement, positions);
    c.render();
}

#[test]
fn deletion_cannot_close_a_normal_between_two_drivers_on_a_y() {
    let mut c = Canvas::new(800, 600);
    c.action(Action::Face(0, Front));
    let open = Jack::Bay(SAMSON, Front, Row::Top, 15);
    connect(&mut c, (0, open), (0, Jack::Unit(DELAY, Port::In(1))));
    c.action(Action::Face(0, Rear));
    let top = Jack::Bay(SAMSON, Rear, Row::Top, 15);
    connect(&mut c, (0, Jack::Unit(UMC, Port::Out(1))), (0, top));
    let before = c.wiring.patch.clone();
    c.delete_device(DELAY);
    assert!(c.wiring.tools.error.is_some());
    assert_eq!(c.wiring.patch, before);
    assert!(c.studio.placement.devices().any(|d| d == DELAY));
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch.occupied(top), None);
}
