//! Patchbay view: each logical column is exactly one physical pair.
//! Labels come from the shared document when present; the reference page
//! contains only the twelve columns supplied by the user.
use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Color, Face, Frame, Rect},
    scene::Palette,
};
use wirebay::{
    document::{project::Project, End, NormalMode},
    instance::UnitId,
};

pub const X: i32 = 18;
// Keep the bay frame below the rack's title bar (which ends at world y=39).
pub const Y: i32 = 80;
pub const CELL: i32 = 52;
pub const COUNT: usize = 12;
pub const WIDTH: i32 = CELL * COUNT as i32;
pub const HEIGHT: i32 = 218;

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
    pub page: usize,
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
    pub fn reference() -> Self {
        let mut pairs = Vec::with_capacity(24);
        for number in (1..=24).rev() {
            let i = 24 - number;
            let (top, bottom, mode) = if i < COUNT {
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
            page: 0,
            side: Side::Rear,
            reference: true,
        }
    }

    pub fn from_project(project: &Project, unit: UnitId, side: Side) -> Option<Self> {
        let doc = &project.document;
        let count = doc.patch_pairs(unit);
        if count == 0 {
            return None;
        }
        let cabled = doc.cabled_ports(); // One index per conversion, not per visible cell.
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
            page: 0,
            side,
            reference: false,
        })
    }

    pub fn pages(&self) -> usize {
        self.pairs.len().div_ceil(COUNT)
    }
    pub fn visible(&self) -> &[Pair] {
        let start = self.page * COUNT;
        &self.pairs[start.min(self.pairs.len())..(start + COUNT).min(self.pairs.len())]
    }
    pub fn select_page(&mut self, next: bool) {
        if next {
            self.page = (self.page + 1) % self.pages().max(1);
        } else {
            self.page = (self.page + self.pages().max(1) - 1) % self.pages().max(1);
        }
    }
    pub fn hit(&self, cam: Camera, screen: (i32, i32)) -> Option<(usize, &'static str)> {
        let x = ((screen.0 - cam.viewport.x) as f64 / cam.zoom + cam.x).floor() as i32;
        let y = ((screen.1 - cam.viewport.y) as f64 / cam.zoom + cam.y).floor() as i32;
        if !(X..X + WIDTH).contains(&x) || !(Y + 26..Y + HEIGHT - 26).contains(&y) {
            return None;
        }
        let pair = self.visible().get(((x - X) / CELL) as usize)?.number;
        let row = if y < Y + 26 + 70 {
            "TOP"
        } else if y < Y + 26 + 96 {
            "MODE"
        } else {
            "BOTTOM"
        };
        Some((pair, row))
    }
}

fn lighter(color: Color) -> Color {
    let c = |shift: u32| ((color >> shift & 255) + 32).min(255) << shift;
    c(16) | c(8) | c(0)
}
fn legible_ink(background: Color, light: Color) -> Color {
    let brightness =
        ((background >> 16 & 255) * 3 + (background >> 8 & 255) * 6 + (background & 255)) / 10;
    if brightness > 123 {
        0x152934
    } else {
        light
    }
}

fn captions(
    f: &mut Frame,
    cam: Camera,
    r: Rect,
    pal: &Palette,
    text: &str,
    face: Face,
    color: Color,
) {
    let width = match face {
        Face::Title | Face::Micro | Face::Alt => 8,
        Face::Body => 6,
    };
    let size = text.chars().count() as i32 * width;
    p::text(
        f,
        cam,
        (
            r.x + (r.w - size).max(0) / 2,
            r.y + (r.h - if matches!(face, Face::Title) { 16 } else { 13 }) / 2,
        ),
        text,
        face,
        r.w - 4,
        color,
    );
    let _ = pal;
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
fn groups(f: &mut Frame, cam: Camera, labels: &[Pair], top: bool, y: i32, pal: &Palette) {
    let mut i = 0;
    while i < labels.len() {
        let Some(label) = row_label(&labels[i], top) else {
            i += 1;
            continue;
        };
        let end = run_end(labels, top, i);
        let area = Rect {
            x: X + i as i32 * CELL,
            y,
            w: (end - i) as i32 * CELL,
            h: 26,
        };
        p::rect_world(f, cam, area, label.tint);
        p::rect_world(
            f,
            cam,
            Rect {
                x: area.x,
                y,
                w: area.w,
                h: 1,
            },
            lighter(label.tint),
        );
        let name = if (label.section.chars().count() as i32 * 6) <= area.w - 5 {
            &label.section
        } else {
            &label.alias
        };
        captions(
            f,
            cam,
            area,
            pal,
            name,
            Face::Body,
            legible_ink(label.tint, pal.text),
        );
        i = end;
    }
}

pub fn draw(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    bay: &Bay,
    selected: Option<(usize, &'static str)>,
) {
    let outer = Rect {
        x: X - 5,
        y: Y - 36,
        w: WIDTH + 10,
        h: HEIGHT + 44,
    };
    if !cam.visible(outer) {
        return;
    }
    atlas.frame(f, cam, "frame.window", outer, Some(0x1b3540));
    p::rect_world(
        f,
        cam,
        Rect {
            x: X - 2,
            y: Y - 33,
            w: WIDTH + 4,
            h: 30,
        },
        0x172f3b,
    );
    p::text(
        f,
        cam,
        (X + 5, Y - 27),
        &bay.title,
        Face::Title,
        WIDTH - 170,
        pal.text,
    );
    let segment = bay.visible();
    if let (Some(first), Some(last)) = (segment.first(), segment.last()) {
        let page = format!(
            "{}..{}  {}/{}",
            first.number,
            last.number,
            bay.page + 1,
            bay.pages()
        );
        p::text(
            f,
            cam,
            (X + WIDTH - 137, Y - 24),
            &page,
            Face::Body,
            133,
            pal.muted,
        );
    }
    groups(f, cam, segment, true, Y, pal);
    groups(f, cam, segment, false, Y + HEIGHT - 26, pal);
    for (index, pair) in segment.iter().enumerate() {
        let x = X + index as i32 * CELL;
        let top = pair.top.as_ref();
        let bottom = pair.bottom.as_ref();
        let top_color = top.map_or(0x25424b, |info| info.tint);
        let bottom_color = bottom.map_or(0x25424b, |info| info.tint);
        for (row_y, tint) in [(Y + 26, top_color), (Y + 122, bottom_color)] {
            p::rect_world(
                f,
                cam,
                Rect {
                    x,
                    y: row_y,
                    w: CELL,
                    h: 70,
                },
                0x1d343f,
            );
            p::rect_world(
                f,
                cam,
                Rect {
                    x,
                    y: row_y,
                    w: 2,
                    h: 70,
                },
                tint,
            );
            p::rect_world(
                f,
                cam,
                Rect {
                    x: x + CELL - 1,
                    y: row_y,
                    w: 1,
                    h: 70,
                },
                0x42606a,
            );
        }
        let mode_tint = match pair.mode {
            Some(NormalMode::Thru) => 0x83a6ca,
            Some(NormalMode::HalfNormal) => 0x4ab7ad,
            Some(_) => 0xba9e78,
            None => 0x344c53,
        };
        p::rect_world(
            f,
            cam,
            Rect {
                x,
                y: Y + 96,
                w: CELL - 1,
                h: 26,
            },
            mode_tint,
        );
        if let Some(mode) = pair.mode {
            let abbreviation = if mode == NormalMode::Thru {
                "TH"
            } else {
                mode.abbreviation()
            };
            captions(
                f,
                cam,
                Rect {
                    x,
                    y: Y + 96,
                    w: CELL,
                    h: 26,
                },
                pal,
                abbreviation,
                Face::Body,
                0x102632,
            );
        } else {
            captions(
                f,
                cam,
                Rect {
                    x,
                    y: Y + 96,
                    w: CELL,
                    h: 26,
                },
                pal,
                "?",
                Face::Body,
                pal.muted,
            );
        }
        if let Some(closed) = pair.continuity {
            p::rect_world(
                f,
                cam,
                Rect {
                    x: x + CELL - 6,
                    y: Y + 107,
                    w: 3,
                    h: 4,
                },
                if closed { pal.accent } else { pal.muted },
            );
        }
        for (is_top, info, occupied) in [
            (true, top, pair.top_occupied),
            (false, bottom, pair.bottom_occupied),
        ] {
            let base = Y + if is_top { 26 } else { 122 };
            let number = format!("{}{}", if is_top { "T" } else { "B" }, pair.number);
            captions(
                f,
                cam,
                Rect {
                    x,
                    y: base + 4,
                    w: CELL,
                    h: 15,
                },
                pal,
                &number,
                Face::Body,
                pal.muted,
            );
            let socket_x = x + CELL / 2;
            atlas.sprite_at_pivot(f, cam, "port.trs", socket_x, base + 35);
            if occupied {
                p::rect_world(
                    f,
                    cam,
                    Rect {
                        x: socket_x + 6,
                        y: base + 28,
                        w: 3,
                        h: 3,
                    },
                    pal.accent,
                );
            }
            let name = info.map_or("—", |label| label.channel.as_str());
            captions(
                f,
                cam,
                Rect {
                    x,
                    y: base + 49,
                    w: CELL,
                    h: 15,
                },
                pal,
                name,
                Face::Body,
                pal.text,
            );
        }
        if let Some((number, row)) = selected {
            if pair.number == number {
                let y = Y + match row {
                    "TOP" => 26,
                    "MODE" => 96,
                    _ => 122,
                };
                let area = Rect {
                    x,
                    y,
                    w: CELL,
                    h: if row == "MODE" { 26 } else { 70 },
                };
                for edge in [
                    Rect {
                        x: area.x,
                        y: area.y,
                        w: area.w,
                        h: 2,
                    },
                    Rect {
                        x: area.x,
                        y: area.y + area.h - 2,
                        w: area.w,
                        h: 2,
                    },
                    Rect {
                        x: area.x,
                        y: area.y,
                        w: 2,
                        h: area.h,
                    },
                    Rect {
                        x: area.x + area.w - 2,
                        y: area.y,
                        w: 2,
                        h: area.h,
                    },
                ] {
                    p::rect_world(f, cam, edge, pal.accent);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_has_only_the_twelve_known_columns() {
        let mut bay = Bay::reference();
        let first = bay.visible();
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
        bay.select_page(true);
        assert!(bay
            .visible()
            .iter()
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
        assert_eq!(
            bay.hit(cam, (142 + X + 26, 49 + Y + 96 + 13)),
            Some((24, "MODE"))
        );
        assert_eq!(
            bay.hit(cam, (142 + X + 11 * CELL + 26, 49 + Y + 35)),
            Some((13, "TOP"))
        );
    }
}
