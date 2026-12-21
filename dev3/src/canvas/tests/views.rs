use super::*;

#[test]
fn relink_uses_latest_rear_even_from_front_and_history_restores_both_views() {
    let mut c = Canvas::new(1024, 600);
    let initial = c.studio.placement.clone();
    assert!(c.studio.linked());
    c.click(chrome::SPLIT.center());
    c.click(chrome::LINK.center());
    assert!(!c.studio.linked());

    let rear = c.studio.rear.rect(DELAY);
    let front = c.studio.front.rect(DELAY);
    let grab = screen(&c, 1, front.center());
    let target = c.studio.front.rect(DRAWMER);
    let drop = screen(&c, 1, (target.x + 45, target.y + 12));
    assert!(c.press(grab));
    assert!(c.point_at(Some(drop)));
    let slot = c.movement.as_ref().unwrap().slot.unwrap();
    assert_ne!(c.studio.front.rect(DELAY), front);
    assert_eq!(c.studio.rear.rect(DELAY), rear);
    c.render();
    assert!(c.key(0xff1b));
    assert_eq!(c.studio.front.rect(DELAY), front);
    assert!(c.press(grab));
    c.release(c.panes[0].view.center());
    assert_eq!(c.studio.placement_for(Front), &initial);
    assert!(c.press(grab));
    c.release(drop);
    let separate = c.studio.placement_for(Front).clone();
    assert_eq!(separate.racks[1].devices, [DELAY, DRAWMER, ALESIS]);
    assert_eq!(c.studio.front.rect(DELAY), c.studio.front.reflect(slot));
    assert_eq!(c.studio.placement, initial);

    let title = c.studio.rear.rack(&initial, 1).title;
    let (x, y) = screen(&c, 0, title.center());
    assert!(c.press((x, y)));
    c.release((x + 40, y + 10));
    let latest = c.studio.placement.clone();
    assert_ne!(latest.racks[1].origin, initial.racks[1].origin);
    assert_eq!(c.studio.placement_for(Front), &separate);
    let row = (90, sidebar::TOP + 5 * sidebar::ROW + sidebar::ROW / 2);
    c.click(row);
    assert_eq!(c.selected, Some(DRAWMER));
    c.click(screen(&c, 1, c.studio.front.rect(DELAY).center()));
    c.click(row);
    assert_eq!(c.selected, Some(DELAY));
    assert_eq!(c.active, 1);
    c.click(chrome::LINK.center());
    assert!(c.studio.linked());
    assert_eq!(c.studio.placement, latest);
    for d in latest.devices() {
        assert_eq!(
            c.studio.front.rect(d),
            c.studio.front.reflect(c.studio.rear.rect(d))
        );
    }

    assert!(c.history(false, None));
    assert_eq!(c.studio.placement_for(Front), &separate);
    assert_eq!(c.studio.placement, latest);
    assert!(c.history(false, None));
    assert_eq!(c.studio.placement, initial);
    assert_eq!(c.studio.placement_for(Front), &separate);
    assert!(c.history(false, None));
    assert_eq!(c.studio.placement_for(Front), &initial);
    assert!(!c.studio.linked());
    assert!(c.history(false, None));
    assert!(c.studio.linked());
    assert!(!c.history(false, None));
    for _ in 0..4 {
        assert!(c.history(true, None));
    }
    assert!(c.studio.linked());
    assert_eq!(c.studio.placement, latest);
}

#[test]
fn front_rack_can_move_twice_without_moving_rear_or_losing_its_sockets() {
    let mut c = Canvas::new(800, 600);
    c.click((140, 16));
    c.click(chrome::LINK.center());
    let before = c.studio.placement.clone();
    let original = c.studio.front.rect(SAMSON);
    let title = c.studio.front.rack(&before, 0).title;
    let (x, y) = screen(&c, 0, title.center());
    for n in 0..2 {
        assert!(c.press((x - n * 45, y)));
        c.release((x - (n + 1) * 45, y));
    }
    assert_eq!(c.studio.front.rect(SAMSON), original.translated((-120, 0)));
    assert_eq!(c.studio.placement, before);
    c.click(chrome::SPLIT.center());
    let a = Jack::Bay(SAMSON, Front, Row::Top, 12);
    let b = Jack::Unit(UMC, Port::Line(1));
    let jack = socket(&c, 0, a);
    c.point_at(Some(jack));
    assert_eq!(c.hover, Some((0, a)));
    assert!(c.press(jack));
    c.release(socket(&c, 1, b));
    let id = c.wiring.patch.occupied(a).unwrap();
    assert_eq!(c.wiring.patch.occupied(b), Some(id));
    c.action(Action::Tidy(1));
    c.render();
    c.click(chrome::LINK.center());
    assert_eq!(c.studio.front.rect(SAMSON), original);
    assert_eq!(c.wiring.patch.occupied(a), Some(id));
    assert!(c.panes[1].rear.tidy);
    c.render();
}
