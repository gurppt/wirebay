use super::*;
use crate::{
    assembly::Patch,
    draw::Pixel,
    model::{Device::*, Port, Row, Side::*},
    split::Axis,
    tools::Target,
};

impl Canvas {
    fn press(&mut self, point: Point) -> bool {
        self.press_with(point, false)
    }
}

fn screen(c: &Canvas, i: usize, p: Point) -> Point {
    c.panes[i]
        .camera
        .project(Rect::new(p.0, p.1, 1, 1))
        .center()
}

fn socket(c: &Canvas, i: usize, jack: Jack) -> Point {
    assert_eq!(c.panes[i].side, jack.side());
    screen(c, i, c.studio.layout(jack.side()).anchor(jack))
}

#[test]
fn rack_follows_grab_at_zoom_and_escape_restores_all_anchors() {
    let mut c = Canvas::new(1024, 600);
    c.zoom((510, 270), true);
    c.pan(0, (28, 90));
    let before = c.studio.placement.clone();
    let title = c.studio.rear.rack(&before, 0).title;
    let grab = screen(&c, 0, title.center());
    let jack = Jack::Bay(Rear, Row::Bottom, 7);
    let line = Jack::Unit(Behringer, Port::Line(1));
    let anchors = [jack, line].map(|j| c.studio.rear.anchor(j));
    assert!(c.press(grab));
    assert!(c.point_at(Some((grab.0 - 100, grab.1 + 50))));
    for (j, (x, y)) in [jack, line].into_iter().zip(anchors) {
        assert_eq!(c.studio.rear.anchor(j), (x - 80, y + 40));
    }
    assert!(c.key(0xff1b));
    assert_eq!(c.studio.placement, before);
    assert!(!c.history(false, None));
    for (j, p) in [jack, line].into_iter().zip(anchors) {
        c.point_at(Some(screen(&c, 0, p)));
        assert_eq!(c.hover, Some((0, j)));
    }
}

#[test]
fn transfer_is_one_edit_across_faces_and_preserves_wiring() {
    let mut c = Canvas::new(800, 600);
    let before = c.studio.placement.clone();
    let links = c.wiring.patch.links.clone();
    let drawmer = c.studio.rear.rect(Drawmer);
    c.press(screen(&c, 0, (drawmer.x + 45, drawmer.y + 12)));
    let target = c.studio.rear.rect(Behringer);
    let drop = screen(&c, 0, (target.x + 500, target.y + 10));
    c.point_at(Some(drop));
    let slot = c.movement.as_ref().unwrap().slot.unwrap();
    assert_ne!(slot, c.studio.rear.rect(Drawmer));
    let rack = |i| c.studio.rear.rack(&c.studio.placement, i);
    assert!(rack(0).bounds.bottom() < rack(1).title.y);
    c.release(drop);
    assert_eq!(c.studio.rear.rect(Drawmer), slot);
    let after = c.studio.placement.clone();
    assert_eq!(after.racks[0].devices, [Samson, Drawmer, Behringer]);
    c.press((140, 16));
    let front = c.studio.layout(Front);
    assert_eq!(front.rect(Drawmer).x, 796 - slot.right());
    assert_eq!(front.rect(Drawmer).y, slot.y);
    assert!(c.history(false, None));
    assert_eq!(c.studio.placement, before);
    assert_eq!(c.studio.rear.rect(Drawmer), drawmer);
    assert!(!c.history(false, None));
    assert!(c.history(true, None));
    c.press((220, 16));
    assert_eq!(c.studio.placement, after);
    assert_eq!(c.wiring.patch.links, links);
    for link in links {
        for jack in [link.cable.a, link.cable.b] {
            c.point_at(Some(socket(&c, 0, jack)));
            assert_eq!(c.hover, Some((0, jack)));
        }
    }
}

#[test]
fn free_device_can_rejoin_a_rack_without_duplicating_it() {
    let mut c = Canvas::new(800, 600);
    let d = c.studio.rear.rect(Drawmer);
    c.press(screen(&c, 0, (d.x + 40, d.y + 12)));
    c.release((520, 450));
    assert_eq!(c.studio.placement.racks[1].devices, [Alesis]);
    assert_eq!(
        screen(&c, 0, c.studio.rear.rect(Drawmer).center()),
        (480 + d.w / 2, 438 + d.h / 2)
    );
    c.press((520, 450));
    let rack = c.studio.rear.rack(&c.studio.placement, 1).bounds;
    c.release(screen(&c, 0, (rack.x + 32, rack.bottom() - 3)));
    assert_eq!(c.studio.placement.layers.len(), 2);
    assert_eq!(c.studio.placement.racks[1].devices, [Alesis, Drawmer]);
    assert!(c.history(false, None));
    c.press((520, 450));
    c.release((550, 418));
    assert!(!c.history(true, None));
}

#[test]
fn front_moves_rack_and_free_device_in_physical_coordinates() {
    let mut c = Canvas::new(800, 600);
    c.press((140, 16));
    let title = c.studio.layout(Front).rack(&c.studio.placement, 1).title;
    let (x, y) = screen(&c, 0, title.center());
    c.press((x, y));
    c.release((x + 50, y + 8));
    assert_eq!(c.studio.placement.racks[1].origin, (62, 350));
    let d = c.studio.layout(Front).rect(Drawmer);
    c.press(screen(&c, 0, (d.x + 45, d.y + 12)));
    c.release((90, 470));
    let front = c.studio.layout(Front).rect(Drawmer);
    assert_eq!(screen(&c, 0, (front.x + 45, front.y + 12)), (90, 470));
    let after = c.studio.placement.clone();
    c.press((220, 16));
    assert_eq!(c.studio.placement, after);
    assert_eq!(after.racks[1].devices, [Alesis]);
    let rear = c.studio.rear.rect(Drawmer);
    assert_eq!(front.x + rear.right(), 796);
    assert_eq!(front.y, rear.y);
    assert!(c.history(false, None));
    assert_eq!(c.studio.layout(Front).rect(Drawmer), d);
}

#[test]
fn cross_face_repatch_preserves_identity_and_cancels_without_an_edit() {
    let mut c = Canvas::new(800, 600);
    c.action(Action::Split(Axis::Columns));
    let initial = c.wiring.patch.clone();
    let a = Jack::Unit(Behringer, Port::Out(3));
    let b = Jack::Unit(Behringer, Port::In(1));
    let other = Jack::Unit(Behringer, Port::In(2));
    c.press(socket(&c, 0, a));
    let target = socket(&c, 1, b);
    c.point_at(Some(target));
    assert_eq!(c.hover, Some((1, b)));
    assert!(c.wiring.accepts(b));
    c.render();
    c.release(target);
    let patched = c.wiring.patch.clone();
    let cable = patched.links.last().unwrap().cable;
    assert!(cable.touches(a) && cable.touches(b));
    c.press(target);
    c.point_at(Some(socket(&c, 1, other)));
    assert!(c.key(0xff1b));
    c.press(target);
    c.release((400, 300));
    assert_eq!(c.wiring.patch, patched);
    c.press(target);
    c.release(socket(&c, 1, other));
    let moved = c.wiring.patch.links.last().unwrap().cable;
    assert_eq!((moved.id, moved.color), (cable.id, cable.color));
    assert!(moved.touches(other) && moved.touches(a));
    c.action(Action::Face(0, Front));
    c.render();
    c.action(Action::Close);
    c.render();
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch, patched);
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch, initial);
    assert!(c.history(true, None));
    assert_eq!(c.wiring.patch, patched);
}

fn check_edit(c: &mut Canvas, before: &Patch) {
    let after = c.wiring.patch.clone();
    assert_ne!(&after, before);
    assert!(c.history(false, None));
    assert_eq!(&c.wiring.patch, before);
    assert!(c.history(true, None));
    assert_eq!(c.wiring.patch, after);
}

#[test]
fn joints_preview_cancel_commit_follow_local_rack_and_reset() {
    for (start, end, target, follows) in [
        ((562, 373), (599, 407), Target::Joint(4, 0), false),
        ((435, 503), (476, 462), Target::Joint(4, 1), true),
        ((200, 310), (243, 378), Target::Joint(5, 0), false),
    ] {
        let mut c = Canvas::new(800, 600);
        let initial = c.wiring.patch.clone();
        c.point_at(Some(start));
        assert_eq!(c.wiring.tools.hot, Some((0, target)));
        c.press(start);
        c.point_at(Some(end));
        assert_eq!(c.wiring.patch, initial);
        c.key(0xff1b);
        assert!(!c.dragging() && !c.history(false, None));
        c.press(start);
        c.release(end);
        assert_eq!(c.wiring.patch.links, initial.links);
        assert_eq!(c.wiring.patch.ys[0].ends, initial.ys[0].ends);
        check_edit(&mut c, &initial);
        // The moved Y can cover the left side of the rack title.
        c.press((350, 392));
        assert!(c.movement.is_some());
        c.release((390, 392));
        let at = (end.0 + if follows { 40 } else { 0 }, end.1);
        c.press(at);
        assert_eq!(c.wiring.tools.single(), Some(target));
        c.release(at);
        let moved = c.wiring.patch.clone();
        c.key(0x61);
        assert_eq!(c.wiring.patch, initial);
        check_edit(&mut c, &moved);
    }
}

#[test]
fn whole_color_preserves_local_overrides_until_cycled_back_to_inherit() {
    let mut c = Canvas::new(800, 600);
    c.press((535, 271));
    c.release((535, 271));
    assert_eq!(c.wiring.tools.single(), Some(Target::Lane(1)));
    c.key(0x63);
    c.press((563, 409));
    c.release((563, 409));
    assert_eq!(c.wiring.tools.single(), Some(Target::Assembly(4)));
    c.key(0x74);
    assert_eq!(c.wiring.tools.single(), Some(Target::Trunk(4)));
    for _ in 0..2 {
        c.key(0x63);
    }
    let local = c.wiring.patch.clone();
    c.key(0x74);
    for _ in 0..3 {
        c.key(0x63);
    }
    let m = &c.wiring.patch.pairs[0];
    assert_eq!((m.pigment(0), m.pigment(1), m.trunk), (3, 1, Some(2)));
    for _ in 0..3 {
        assert!(c.history(false, None));
    }
    assert_eq!(c.wiring.patch, local);
    for _ in 0..3 {
        assert!(c.history(true, None));
    }
    c.press((535, 271));
    c.release((535, 271));
    for _ in 0..2 {
        c.key(0x63);
    }
    assert_eq!(c.wiring.patch.pairs[0].lanes[1].color, None);
}

#[test]
fn multipair_preview_is_temporary_and_dissociation_preserves_every_cord() {
    let mut c = Canvas::new(800, 600);
    let initial = c.wiring.patch.clone();
    c.press((563, 405));
    c.release((563, 405));
    assert!(c.command(0x4d));
    let loose = c.wiring.patch.clone();
    assert!(loose.pairs.is_empty());
    assert_eq!(loose.links, initial.links);
    check_edit(&mut c, &initial);

    for cancel in [true, false] {
        for i in [3, 0, 2] {
            c.press_with(socket(&c, 0, loose.links[i].cable.a), true);
        }
        assert!(c.command(0x6d));
        assert!(!c.key(0x2b));
        assert!(!c.command(0x6d));
        c.key(0x63);
        let preview = c.wiring.tools.preview.clone().unwrap();
        assert_eq!(preview.lanes.len(), 3);
        assert_eq!(preview.lane(3), Some(0));
        assert_eq!(preview.lane(0), Some(1));
        assert_eq!(preview.lane(2), Some(2));
        assert_eq!(c.wiring.patch, loose);
        if cancel {
            c.key(0xff1b);
            assert!(c.history(false, None));
            assert_eq!(c.wiring.patch, initial);
            assert!(c.history(true, None));
        } else {
            c.key(0xff0d);
            assert_eq!(c.wiring.patch.pairs, [preview]);
            assert_eq!(c.wiring.patch.links, initial.links);
            check_edit(&mut c, &loose);
        }
    }
}

#[test]
fn unplug_and_refill_keep_lane_number_and_identity() {
    let mut c = Canvas::new(800, 600);
    let initial = c.wiring.patch.clone();
    let lane = initial.links[2].cable;
    c.press((372, 551));
    c.release((372, 551));
    assert_eq!(c.wiring.tools.single(), Some(Target::Lane(lane.id)));
    c.key(0xffff);
    let reserved = c.wiring.patch.clone();
    assert!(reserved.link(lane.id).is_none());
    assert_eq!(reserved.pairs, initial.pairs);
    check_edit(&mut c, &initial);

    c.key(0xff09);
    c.key(0x72);
    assert_eq!(c.wiring.tools.refill, Some((initial.pairs[0].id, 2)));
    let new = Jack::Bay(Rear, Row::Bottom, 4);
    c.press(socket(&c, 0, new));
    c.release(socket(&c, 0, initial.links[0].cable.b));
    assert_eq!(c.wiring.patch, reserved);
    c.press(socket(&c, 0, new));
    c.release(socket(&c, 0, lane.b));
    let filled = c.wiring.patch.link(lane.id).unwrap().cable;
    assert_eq!((filled.a, filled.b), (new, lane.b));
    assert_eq!(c.wiring.patch.pairs, initial.pairs);
    check_edit(&mut c, &reserved);
}

#[test]
fn modes_and_patch_share_safe_undo_order() {
    use crate::model::Mode::*;
    let mut c = Canvas::new(800, 600);
    let pair = 15;
    let index = pair - 1;
    c.cycle_mode(index);
    c.cycle_mode(index);
    assert_eq!(c.wiring.bay.modes[index], Thru);
    let top = Jack::Bay(Rear, Row::Top, pair);
    c.press(socket(&c, 0, Jack::Unit(Behringer, Port::Out(1))));
    c.release(socket(&c, 0, top));
    c.cycle_mode(index);
    assert_eq!(c.wiring.bay.modes[index], Thru);
    assert!(c.wiring.tools.error.is_some());
    assert!(c.history(false, None));
    assert!(c.wiring.patch.occupied(top).is_none());
    assert!(c.history(false, None));
    assert_eq!(c.wiring.bay.modes[index], Half);
    assert!(c.history(true, None));
    assert!(c.history(true, None));
    assert_eq!(c.wiring.bay.modes[index], Thru);
    assert!(c.wiring.patch.occupied(top).is_some());
}

#[test]
fn distribution_requires_three_distinct_free_rear_jacks_and_deletes_as_one() {
    let mut c = Canvas::new(800, 600);
    c.action(Action::Split(Axis::Columns));
    let initial = c.wiring.patch.clone();
    let common = Jack::Unit(Behringer, Port::Out(3));
    let [a, b] = [11, 12].map(|n| Jack::Bay(Rear, Row::Bottom, n));
    c.key(0x79);
    assert!(!c.wiring.accepts(Jack::Unit(Behringer, Port::Line(2))));
    c.press(socket(&c, 0, common));
    assert!(!c.wiring.accepts(Jack::Unit(Behringer, Port::Out(4))));
    c.press(socket(&c, 0, common));
    c.press(socket(&c, 1, Jack::Bay(Front, Row::Top, 11)));
    c.press(socket(&c, 0, initial.ys[0].ends[1]));
    c.press(socket(&c, 0, initial.links[0].cable.a));
    c.press(socket(&c, 0, a));
    assert_eq!(c.wiring.patch, initial);
    c.key(0xff1b);
    assert!(!c.history(false, None));

    c.action(Action::Face(1, Rear));
    c.key(0x79);
    for (i, j) in [(0, common), (1, a), (1, b)] {
        c.press(socket(&c, i, j));
    }
    let made = c.wiring.patch.clone();
    let y = made.ys[1];
    assert_eq!(y.ends, [common, a, b]);
    assert_eq!(y.panels, [0, 1, 1]);
    check_edit(&mut c, &initial);
    c.press_with(socket(&c, 1, b), true);
    c.key(0xffff);
    assert_eq!(c.wiring.patch, initial);
    check_edit(&mut c, &made);
}

fn bridge_assemblies(c: &mut Canvas) {
    let lane = c.wiring.patch.links[0].cable;
    let y = c.wiring.patch.ys[0];
    let new = Jack::Bay(Rear, Row::Bottom, 9);
    c.press(socket(c, 1, lane.a));
    c.release(socket(c, 0, new));
    assert_eq!(c.wiring.patch.occupied(new), Some(lane.id));
    assert_eq!(c.wiring.patch.pairs[0].split_from, Some(0));
    let out = Jack::Unit(Behringer, Port::Out(7));
    c.press(socket(c, 0, y.ends[0]));
    c.release(socket(c, 1, out));
    assert_eq!(c.wiring.patch.occupied(out), Some(y.id));
    assert_eq!(c.wiring.patch.ys[0].panels, [1, 0, 0]);
    c.point_at(None);
}

#[test]
fn repatch_from_one_rear_view_preserves_split_routing() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Split(Axis::Columns));
    c.action(Action::Face(1, Rear));
    bridge_assemblies(&mut c);
    c.action(Action::Face(1, Front));
    for (n, single) in [(10, false), (11, true)] {
        if single {
            c.action(Action::Close);
        }
        for (origin, port) in [
            (c.wiring.patch.links[0].cable.a, n),
            (c.wiring.patch.ys[0].ends[1], n + 2),
        ] {
            let before = c.wiring.patch.clone();
            let target = Jack::Bay(Rear, Row::Top, port);
            let id = before.occupied(origin).unwrap();
            c.press(socket(&c, 0, origin));
            c.release(socket(&c, 0, target));
            assert_eq!(c.wiring.patch.occupied(target), Some(id));
            assert_eq!(c.wiring.patch.pairs, before.pairs);
            assert_eq!(c.wiring.patch.ys[0].panels, [1, 0, 0]);
            assert_eq!(c.wiring.patch.links[0].split_from, Some(0));
            check_edit(&mut c, &before);
        }
    }
}

fn pixels(c: &mut Canvas, i: usize) -> Vec<Pixel> {
    let view = c.panes[i].view;
    let frame = c.render();
    frame
        .pixels
        .chunks_exact(frame.width)
        .skip(view.y as usize)
        .take(view.h as usize)
        .flat_map(|row| row[view.x as usize..view.right() as usize].iter().copied())
        .collect()
}

#[test]
fn pulls_keep_pins_cancel_and_commit_once_even_over_a_socket() {
    use crate::bend::Part;
    for (p, part) in [
        ((535, 271), Part::Fan(0)),
        ((563, 409), Part::Trunk),
        ((203, 277), Part::Y(1)),
    ] {
        let mut c = Canvas::new(800, 600);
        let initial = c.wiring.patch.clone();
        let q = socket(&c, 0, initial.links[2].cable.a);
        c.press(p);
        assert_eq!(c.wiring.tools.pull.unwrap().segment.1, part);
        c.point_at(Some(q));
        assert!(c.hover.is_none());
        c.key(0xff1b);
        assert!(!c.dragging());
        assert!(!c.history(false, None));
        c.press(p);
        c.release(q);
        assert!(c.hover.is_none());
        let bent = c.wiring.patch.clone();
        assert_eq!(bent.bends.len(), 1);
        assert_eq!(bent.links, initial.links);
        assert_eq!(bent.pairs, initial.pairs);
        assert_eq!(bent.ys, initial.ys);
        c.key(0x61);
        assert_eq!(c.wiring.patch, initial);
        check_edit(&mut c, &bent);
    }
}

#[test]
fn crossing_pull_changes_only_the_grabbed_half() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Split(Axis::Columns));
    let a = Jack::Bay(Rear, Row::Top, 12);
    let b = Jack::Bay(Front, Row::Bottom, 14);
    let start = socket(&c, 0, a);
    c.press(start);
    c.release(socket(&c, 1, b));
    c.point_at(None);
    let initial = c.wiring.patch.clone();
    let before = [0, 1].map(|i| pixels(&mut c, i));
    let seam = c.split.as_ref().unwrap().seam(c.viewport(), 6);
    // The local trunk crosses the middle of the span.
    let (x, y) = crate::cable::span((start.0 as f64, start.1 as f64), seam, false)[48];
    let p = (x as i32, y as i32);
    c.press(p);
    assert_eq!(
        c.wiring.tools.pull.unwrap().segment.1,
        crate::bend::Part::Span(0)
    );
    c.release((p.0 - 38, p.1 + 41));
    c.key(0xff1b);
    assert!(pixels(&mut c, 0) != before[0]);
    assert!(pixels(&mut c, 1) == before[1]);
    check_edit(&mut c, &initial);
    let changed = pixels(&mut c, 0);
    c.pan(1, (40, 75));
    c.zoom((700, 300), true);
    assert!(pixels(&mut c, 0) == changed);
}

#[test]
fn fractional_rack_move_matches_a_fresh_projection_in_both_panes() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Split(Axis::Columns));
    let before = [0, 1].map(|i| pixels(&mut c, i));
    let title = c.studio.rear.rack(&c.studio.placement, 1).title;
    let (x, y) = screen(&c, 0, title.center());
    c.press((x, y));
    c.release((x + 47, y + 13));
    for (i, side) in [Rear, Front].into_iter().enumerate() {
        let moved = pixels(&mut c, i);
        assert!(moved != before[i]);
        c.action(Action::Face(i, side.opposite()));
        c.action(Action::Face(i, side));
        assert!(moved == pixels(&mut c, i));
    }
    assert!(c.history(false, None));
    assert!(before == [0, 1].map(|i| pixels(&mut c, i)));
}

#[test]
fn tidy_merges_non_adjacent_rows_and_uses_effective_lane_colors() {
    let mut c = Canvas::new(800, 600);
    c.action(Action::Tidy(0));
    let p = &mut c.wiring.patch;
    p.links[0].cable.a = Jack::Bay(Rear, Row::Top, 22);
    p.pairs[0].color = 1;
    p.pairs[0].lanes[1].color = Some(2);
    p.pairs[0].trunk = Some(3);
    let groups = c.cords().relations(0);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].hint(&c.wiring.bay), "x2  Samson - DL241 B1 Y1");
    assert_eq!(groups[2].targets(), [Target::Assembly(5)]);
    c.wiring.patch.links.remove(1);
    assert_eq!(
        c.cords().relations(0)[0].hint(&c.wiring.bay),
        "x1  Samson - DL241"
    );
}

#[test]
fn tidy_keeps_one_pair_for_local_and_crossing_members_and_a_bay_loop() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Split(Axis::Columns));
    c.action(Action::Face(1, Rear));
    c.wiring.patch.pairs.clear();
    c.wiring.patch.links[1].split_from = Some(0);
    c.wiring.patch.links[2].cable.b = Jack::Bay(Rear, Row::Top, 13);
    for i in [0, 1] {
        c.action(Action::Tidy(i));
        let groups = c.cords().relations(i);
        assert_eq!(groups.len(), 4);
        assert_eq!(groups[0].targets(), [Target::Cord(0), Target::Cord(1)]);
        assert_eq!(groups[1].hint(&c.wiring.bay), "x1  Samson - Samson");
        c.render();
    }
}

#[test]
fn tidy_selects_real_lanes_and_preserves_history_including_redo() {
    let mut c = Canvas::new(800, 600);
    let patch = c.wiring.patch.clone();
    let placement = c.studio.placement.clone();
    let next = c.wiring.next_id;
    let original = pixels(&mut c, 0);
    c.action(Action::Tidy(0));
    let tidy = pixels(&mut c, 0);
    assert!(tidy != original);
    let badge = (32, 378);
    c.point_at(Some(badge));
    assert_eq!(c.wiring.hint().as_deref(), Some("x2  Samson - DL241"));
    c.press(badge);
    assert_eq!(c.wiring.tools.selected, [Target::Lane(0), Target::Lane(1)]);
    c.action(Action::Tidy(0));
    assert_eq!(c.wiring.tools.selected, [Target::Lane(0), Target::Lane(1)]);
    c.key(0xff1b);
    assert!(pixels(&mut c, 0) == original);
    assert!(c.studio.placement == placement);
    assert_eq!(c.wiring.patch, patch);
    assert_eq!(c.wiring.next_id, next);
    assert!(!c.history(false, None));

    c.press_with(socket(&c, 0, patch.links[1].cable.a), true);
    c.key(0xffff);
    let reserved = c.wiring.patch.clone();
    c.action(Action::Tidy(0));
    c.press(badge);
    assert_eq!(c.wiring.tools.single(), Some(Target::Lane(0)));
    c.key(0x63);
    assert_eq!(c.wiring.patch.pairs[0].lanes[0].color, Some(1));
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch, reserved);
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch, patch);
    c.action(Action::Tidy(0));
    assert!(c.history(true, None));
    assert_eq!(c.wiring.patch, reserved);
}

#[test]
fn rear_exceptions_keep_bends_reservations_and_shared_joints() {
    let mut c = Canvas::new(800, 600);
    c.press((563, 409));
    c.release((620, 422));
    c.key(0xff1b);
    let input = c.wiring.patch.links[1].cable.b;
    c.press_with(socket(&c, 0, input), true);
    c.key(0xffff);
    c.press(socket(&c, 0, c.wiring.patch.ys[0].ends[2]));
    c.release(socket(&c, 0, input));
    c.point_at(None);
    let patch = c.wiring.patch.clone();
    assert_eq!(patch.ys[0].ends[2], input);
    assert_eq!(patch.bends.len(), 1);
    assert_eq!(patch.pairs[0].lanes.len(), 4);
    let physical = pixels(&mut c, 0);
    // Unplugging a lane moves the mean, so sample the reshaped trunk
    // after that edit, before filtering the remaining lanes.
    let trunk = (580..690)
        .map(|x| (x, 422))
        .find(|&p| {
            c.cords()
                .hit(p)
                .is_some_and(|h| h.target == Target::Assembly(4))
        })
        .unwrap();
    c.action(Action::Tidy(0));
    let drawmer = (150, 423);
    let alesis = (200, 515);
    assert!(c.local_view(drawmer, false));
    let groups = c.cords().relations(0);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].targets(), [Target::Lane(2), Target::Lane(3)]);
    assert_eq!(
        groups[1].hint(&c.wiring.bay),
        "x1  UMC1820 - Samson  Y whole"
    );
    assert_eq!(c.cords().hit(trunk).unwrap().target, Target::Assembly(4));
    assert!(c.local_view(alesis, false));
    assert_eq!(c.cords().relations(0).len(), 1);
    let mixed = pixels(&mut c, 0);
    c.action(Action::Face(0, Front));
    assert!(!c.panes[0].has_groups());
    assert!(chrome::hit(800, &c.panes, (323, 18)).is_none());
    assert!(!c.local_view(drawmer, false));
    assert!(c.cords().relations(0).is_empty());
    c.action(Action::Face(0, Rear));
    assert!(mixed == pixels(&mut c, 0));
    assert!(c.local_view((323, 18), false));
    assert_eq!(c.cords().relations(0).len(), 4);
    c.action(Action::Tidy(0));
    assert!(physical == pixels(&mut c, 0));
    assert_eq!(c.wiring.patch, patch);
    assert!(c.history(false, None));
    assert_eq!(c.wiring.patch.occupied(input), None);
}

#[test]
fn detail_beats_opposite_fold_only_in_its_own_pane() {
    let mut c = Canvas::new(1024, 600);
    c.action(Action::Split(Axis::Columns));
    c.action(Action::Face(1, Rear));
    bridge_assemblies(&mut c);
    c.action(Action::Tidy(1));
    let other = pixels(&mut c, 1);
    let bay = screen(&c, 0, c.studio.rear.bay.center());
    let drawmer = screen(&c, 0, c.studio.rear.rect(Drawmer).center());
    assert!(c.local_view(bay, false));
    assert_eq!(c.cords().relations(0).len(), 3);
    assert!(c.local_view(drawmer, true));
    let groups = c.cords().relations(0);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].targets(), [Target::Lane(2), Target::Lane(3)]);
    assert!(other == pixels(&mut c, 1));
    assert!(c.local_view(drawmer, false));
    assert_eq!(c.cords().relations(0).len(), 3);
    assert!(c.local_view((223, 18), false));
    assert!(c.cords().relations(0).is_empty());
    assert!(other == pixels(&mut c, 1));
}

#[test]
fn cables_and_clipping_keep_other_pane_pixel_identical() {
    for axis in [Axis::Columns, Axis::Rows] {
        for side in [Front, Rear] {
            let mut c = Canvas::new(1024, 600);
            c.action(Action::Split(axis));
            c.action(Action::Face(1, side));
            let a = Jack::Bay(Rear, Row::Top, 12);
            let b = Jack::Bay(side, Row::Bottom, 14);
            c.press(socket(&c, 0, a));
            c.release(socket(&c, 1, b));
            c.point_at(None);
            assert_eq!(c.wiring.patch.links.len(), 5);
            if side == Rear {
                assert_eq!(c.wiring.patch.links[4].split_from, Some(0));
                bridge_assemblies(&mut c);
            }
            for toggle in [None, Some(0), Some(1), Some(0)] {
                if let Some(i) = toggle {
                    c.action(Action::Tidy(i));
                }
                for i in [0, 1] {
                    let before = pixels(&mut c, 1 - i);
                    let pointer = socket(&c, i, [a, b][i]);
                    assert!(c.zoom(pointer, true));
                    assert_eq!(c.hover, Some((i, [a, b][i])));
                    assert!(before == pixels(&mut c, 1 - i));
                    c.point_at(None);
                    c.pan(i, (330, -220));
                    assert!(before == pixels(&mut c, 1 - i));
                    c.pan(i, (-330, 220));
                    assert!(c.zoom(pointer, false));
                    c.point_at(None);
                }
            }
        }
    }
}
