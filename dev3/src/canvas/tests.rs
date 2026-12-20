use super::*;
use crate::{
    draw::Pixel,
    model::{Device::*, Port, Row, Side::*},
    split::Axis,
};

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
    let links = c.wiring.links.clone();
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
    assert_eq!(c.wiring.links, links);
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
    let initial = c.wiring.links.clone();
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
    let patched = c.wiring.links.clone();
    let cable = patched.last().unwrap().cable;
    assert!(cable.touches(a) && cable.touches(b));
    c.press(target);
    c.point_at(Some(socket(&c, 1, other)));
    assert!(c.key(0xff1b));
    c.press(target);
    c.release((400, 300));
    assert_eq!(c.wiring.links, patched);
    c.press(target);
    c.release(socket(&c, 1, other));
    let moved = c.wiring.links.last().unwrap().cable;
    assert_eq!((moved.id, moved.color), (cable.id, cable.color));
    assert!(moved.touches(other) && moved.touches(a));
    c.action(Action::Face(0, Front));
    c.render();
    c.action(Action::Close);
    c.render();
    assert!(c.history(false, None));
    assert_eq!(c.wiring.links, patched);
    assert!(c.history(false, None));
    assert_eq!(c.wiring.links, initial);
    assert!(c.history(true, None));
    assert_eq!(c.wiring.links, patched);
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
            assert_eq!(c.wiring.links.len(), 4);
            if side == Rear {
                assert_eq!(c.wiring.links[3].split_from, Some(0));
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
            }
        }
    }
}
