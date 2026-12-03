//! World-space continuation of already routed orthogonal paths.
use crate::{layout::P, selection::Rect};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Terminals {
    pub a: P,
    pub b: P,
    pub da: P,
    pub db: P,
}

fn along(delta: P, normal: P) -> bool {
    delta.x * normal.y == delta.y * normal.x && delta.x * normal.x + delta.y * normal.y >= 3.
}

pub(super) fn valid_path(
    path: &[P],
    terminals: Terminals,
    blocks: impl Iterator<Item = Rect> + Clone,
) -> bool {
    if path.len() < 2
        || path[0] != terminals.a
        || path[path.len() - 1] != terminals.b
        || !along(path[1] - terminals.a, terminals.da)
        || !along(path[path.len() - 2] - terminals.b, terminals.db)
    {
        return false;
    }
    path.windows(2).all(|segment| {
        let (a, b) = (segment[0], segment[1]);
        a != b
            && (a.x == b.x || a.y == b.y)
            && !blocks.clone().any(|rect| rect.intersects_interior(a, b))
    })
}

/// Keep the interior unchanged. The new port slides its first elbow along
/// the adjacent segment. If a normal flips or an elbow is consumed, the caller reroutes.
pub(super) fn repair(old: &[P], before: Terminals, after: Terminals) -> Option<Vec<P>> {
    if before.da != after.da || before.db != after.db || old.len() < 4 {
        return None;
    }
    let mut result = old.to_vec();
    let last = result.len() - 1;
    for (port, elbow, anchor, normal) in [
        (0, 1, after.a, after.da),
        (last, last - 1, after.b, after.db),
    ] {
        result[port] = anchor;
        if normal.x != 0. {
            result[elbow].y = anchor.y;
        } else {
            result[elbow].x = anchor.x;
        }
    }
    Some(result)
}

#[test]
fn repair_slides_the_ends_and_preserves_a_fixed_corridor() {
    use crate::layout::p;
    let before = Terminals {
        a: p(0., 0.),
        b: p(100., 50.),
        da: p(1., 0.),
        db: p(-1., 0.),
    };
    let route = [before.a, p(50., 0.), p(50., 50.), before.b];
    let after = Terminals {
        a: p(8., 16.),
        ..before
    };
    let repaired = repair(&route, before, after).unwrap();
    assert_eq!(repaired, [after.a, p(50., 16.), route[2], before.b]);
    assert!(valid_path(&repaired, after, std::iter::empty()));
    let blocker = Rect {
        a: p(47., 26.),
        b: p(53., 43.),
    };
    assert!(!valid_path(&repaired, after, [blocker].into_iter()));
    let past_elbow = Terminals {
        a: p(60., 16.),
        ..after
    };
    assert!(!valid_path(
        &repair(&route, before, past_elbow).unwrap(),
        past_elbow,
        std::iter::empty()
    ));
}
