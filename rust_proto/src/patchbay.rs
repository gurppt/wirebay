//! Patchbay view: each logical column is exactly one physical pair.
//! Labels come from the shared document when present; the reference page
//! contains only the twelve columns supplied by the user.
use crate::paint::{Camera, Color};
use wirebay::{
    document::{project::Project, End, NormalMode},
    instance::UnitId,
};

mod geometry;
pub use geometry::{Geometry, HEIGHT};
mod render;
pub use render::draw;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Rear,
    Front,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub section: String,
    pub alias: String,
    pub family: String,
    pub channel: String,
    pub tint: Color,
    pub peer: Option<UnitId>,
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub number: usize,
    pub top: Option<Label>,
    pub bottom: Option<Label>,
    pub mode: Option<NormalMode>,
    /// Rear Top ↔ Rear Bottom contact from the shared document, not a signal.
    pub continuity: Option<bool>,
    pub top_occupied: bool,
    pub bottom_occupied: bool,
}

pub struct Bay {
    pub title: String,
    pub pairs: Vec<Pair>,
    pub side: Side,
    pub reference: bool,
}

fn label(section: &str, family: &str, channel: &str, tint: Color) -> Label {
    Label {
        section: section.into(),
        alias: section.into(),
        family: family.into(),
        channel: channel.into(),
        tint,
        peer: None,
    }
}

impl Bay {
    pub fn empty() -> Self {
        Self {
            title: "NO PATCHBAY".into(),
            pairs: Vec::new(),
            side: Side::Rear,
            reference: false,
        }
    }

    pub fn reference() -> Self {
        let mut pairs = Vec::with_capacity(24);
        for number in (1..=24).rev() {
            let i = 24 - number;
            let (top, bottom, mode) = if i < 12 {
                let top = if i < 2 {
                    label("UMC1820", "MAIN", if i == 0 { "L" } else { "R" }, 0x30616b)
                } else if i < 4 {
                    label("TAPE", "LINE", if i == 2 { "L" } else { "R" }, 0x906f4e)
                } else {
                    label(
                        "FOCUSRITE OCTOPRE",
                        "OUT",
                        &format!("OUT {}", i - 3),
                        0x61597b,
                    )
                };
                let bottom = if i < 4 {
                    label("UMC1820", "IN", &format!("IN {}", i + 1), 0x30616b)
                } else {
                    label("MACKIE CR1604", "IN", &format!("IN {}", i + 1), 0x526d4c)
                };
                (
                    Some(top),
                    Some(bottom),
                    Some(if i < 4 {
                        NormalMode::Thru
                    } else {
                        NormalMode::HalfNormal
                    }),
                )
            } else {
                (None, None, None) // Nothing is inferred for T12..T01.
            };
            pairs.push(Pair {
                number,
                top,
                bottom,
                mode,
                continuity: None,
                top_occupied: false,
                bottom_occupied: false,
            });
        }
        Self {
            title: "PB2 / SAMSON S-PATCH PLUS".into(),
            pairs,
            side: Side::Rear,
            reference: true,
        }
    }

    pub fn from_project(project: &Project, unit: UnitId, side: Side) -> Option<Self> {
        Self::from_index(project, unit, side, &project.document.cabled_ports())
    }

    pub fn from_index(
        project: &Project,
        unit: UnitId,
        side: Side,
        cabled: &wirebay::document::CabledPorts<'_>,
    ) -> Option<Self> {
        let doc = &project.document;
        let count = doc.patch_pairs(unit);
        if count == 0 {
            return None;
        }
        let mut pairs = Vec::with_capacity(count);
        for number in 1..=count {
            let make = |row: &str| {
                let face = if side == Side::Rear { "rear" } else { "front" };
                let end = End::new(unit, format!("{face}-{row}-{number}"));
                let occupied = cabled.occupied(&end);
                let badge = cabled.patch_badge(&end);
                let info = badge.map(|badge| {
                    let peer = badge.peer;
                    let explicit = !badge.automatic;
                    Label {
                        section: if explicit {
                            badge.group.into()
                        } else {
                            doc.name(peer).into()
                        },
                        alias: if explicit {
                            badge.group.into()
                        } else {
                            doc.alias(peer).into()
                        },
                        family: badge.group.into(),
                        channel: badge.role.into(),
                        tint: badge.color.rgb(),
                        peer: (!explicit).then_some(peer),
                    }
                });
                (info, occupied)
            };
            let (top, top_occupied) = make("top");
            let (bottom, bottom_occupied) = make("bottom");
            pairs.push(Pair {
                number,
                top,
                bottom,
                mode: doc.normal_mode(unit, number),
                continuity: cabled.normal_continuity(unit, number),
                top_occupied,
                bottom_occupied,
            });
        }
        // Samson rear is mirrored physically. The real document supplies the
        // exact socket IDs, regardless of what we put in the visible page.
        if side == Side::Rear {
            pairs.reverse();
        }
        Some(Self {
            title: format!(
                "{} / {}",
                doc.alias(unit).to_uppercase(),
                doc.name(unit).to_uppercase()
            ),
            pairs,
            side,
            reference: false,
        })
    }

    pub fn visible(&self) -> &[Pair] {
        &self.pairs
    }
    pub fn hit(&self, cam: Camera, screen: (i32, i32)) -> Option<(usize, &'static str)> {
        let (slot, row) = hit_cell(Geometry::detail(self.pairs.len()), cam, screen)?;
        Some((self.pairs[slot].number, row))
    }
}

pub fn hit_cell(
    geometry: Geometry,
    cam: Camera,
    point: (i32, i32),
) -> Option<(usize, &'static str)> {
    let (x, y) = cam.world(point);
    if !cam.viewport.contains(point) {
        return None;
    }
    let slot = geometry.slot(x)?;
    [
        ("TOP", geometry.row(slot, true)),
        ("MODE", geometry.mode(slot)),
        ("BOTTOM", geometry.row(slot, false)),
    ]
    .into_iter()
    .find(|&(_, rect)| rect.contains((x, y)))
    .map(|(row, _)| (slot, row))
}

pub fn slot(side: Side, number: usize, count: usize) -> usize {
    match side {
        Side::Rear => count - number,
        Side::Front => number - 1,
    }
}

pub fn number(side: Side, slot: usize, count: usize) -> usize {
    match side {
        Side::Rear => count - slot,
        Side::Front => slot + 1,
    }
}

pub fn socket(id: &str, side: Side, count: usize) -> Option<(usize, bool)> {
    let face = id.strip_prefix(match side {
        Side::Rear => "rear-",
        Side::Front => "front-",
    })?;
    let (row, number) = face.split_once('-')?;
    let top = match row {
        "top" => true,
        "bottom" => false,
        _ => return None,
    };
    let number = number.parse().ok()?;
    (1..=count).contains(&number).then_some((number, top))
}

fn row_label(pair: &Pair, top: bool) -> Option<&Label> {
    if top {
        pair.top.as_ref()
    } else {
        pair.bottom.as_ref()
    }
}
fn run_end(labels: &[Pair], top: bool, start: usize) -> usize {
    let Some(label) = row_label(&labels[start], top) else {
        return start + 1;
    };
    let mut end = start + 1;
    while end < labels.len() {
        let Some(other) = row_label(&labels[end], top) else {
            break;
        };
        if other.peer != label.peer
            || other.section != label.section
            || other.family != label.family
            || other.tint != label.tint
        {
            break;
        }
        end += 1;
    }
    end
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::Rect;
    #[test]
    fn reference_has_only_the_twelve_known_columns() {
        let bay = Bay::reference();
        let first = bay.visible();
        assert_eq!(first.len(), 24);
        assert_eq!((first[0].number, first[11].number), (24, 13));
        assert_eq!(first[0].top.as_ref().unwrap().channel, "L");
        assert_eq!(first[3].top.as_ref().unwrap().section, "TAPE");
        assert_eq!(first[4].top.as_ref().unwrap().channel, "OUT 1");
        assert_eq!(first[4].bottom.as_ref().unwrap().channel, "IN 5");
        assert_eq!(first[11].bottom.as_ref().unwrap().channel, "IN 12");
        assert_eq!(first[0].mode, Some(NormalMode::Thru));
        assert_eq!(first[4].mode, Some(NormalMode::HalfNormal));
        assert_eq!(
            (
                run_end(first, true, 0),
                run_end(first, true, 2),
                run_end(first, true, 4)
            ),
            (2, 4, 12)
        );
        assert_eq!(
            (run_end(first, false, 0), run_end(first, false, 4)),
            (4, 12)
        );
        assert!(bay
            .visible()
            .iter()
            .skip(12)
            .all(|p| p.top.is_none() && p.bottom.is_none() && p.mode.is_none()));
    }
    #[test]
    fn real_fixture_uses_domain_modes_labels_and_occupancy() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json");
        let project = Project::load(&path).unwrap();
        let id = project.document.find_alias("pb1").unwrap();
        let rear = Bay::from_project(&project, id, Side::Rear).unwrap();
        let front = Bay::from_project(&project, id, Side::Front).unwrap();
        assert_eq!(rear.pairs.len(), 24);
        assert_eq!(
            (rear.visible()[0].number, front.visible()[0].number),
            (24, 1)
        );
        assert_eq!(rear.visible()[0].mode, project.document.normal_mode(id, 24));
        for pair in &rear.pairs {
            assert_eq!(
                pair.continuity,
                project.document.normal_continuity(id, pair.number)
            );
        }
        let occupied = rear
            .pairs
            .iter()
            .filter(|p| p.top_occupied || p.bottom_occupied)
            .count();
        assert!(occupied > 0);
        assert!(rear.pairs.iter().any(|p| p
            .top
            .as_ref()
            .is_some_and(|label| !label.channel.is_empty())));
    }
    #[test]
    fn geometry_hitting_matches_physical_pair() {
        let bay = Bay::reference();
        let cam = Camera {
            x: 0.,
            y: 0.,
            zoom: 1.,
            viewport: Rect {
                x: 142,
                y: 49,
                w: 658,
                h: 531,
            },
        };
        let geometry = Geometry::detail(24);
        let mode = cam.rect(geometry.mode(0));
        let (x, y) = geometry.jack(11, true);
        assert_eq!(bay.hit(cam, (mode.x + 10, mode.y + 10)), Some((24, "MODE")));
        assert_eq!(
            bay.hit(cam, cam.point(x.into(), y.into())),
            Some((13, "TOP"))
        );
    }
}
