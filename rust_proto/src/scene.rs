use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Color, Face, Frame, Rect},
    patchbay::{self, Bay, Side},
};
use wirebay::{
    document::{project::Project, End},
    instance::UnitId,
};

pub struct Palette {
    pub canvas: Color,
    pub grid: Color,
    pub chrome: Color,
    pub panel: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub blue: Color,
    pub cables: [Color; 10],
    pub devices: [Color; 10],
    pub cable_width: i32,
    pub cable_slack: u8,
    pub active: Color,
    pub pending: Color,
    pub error: Color,
}

impl Palette {
    #[cfg(test)]
    pub fn load(theme: &str, cables: &str) -> Result<Self, String> {
        Ok(Self::from_theme(
            wirebay::theme::Theme::parse(theme.as_bytes())?,
            wirebay::theme::parse_cable_palette(cables.as_bytes())?,
        ))
    }

    pub fn from_theme(theme: wirebay::theme::Theme, cables: [Color; 10]) -> Self {
        use wirebay::theme::*;
        Self {
            canvas: theme.rgb(BG),
            grid: theme.rgb(GRID),
            chrome: theme.rgb(DARK),
            panel: theme.rgb(PANEL),
            border: theme.rgb(RIM),
            text: theme.rgb(WHITE),
            muted: theme.rgb(MUTED),
            accent: theme.rgb(TEAL),
            blue: theme.rgb(BLUE),
            active: theme.rgb(ACTIVE),
            pending: theme.rgb(PENDING),
            error: theme.rgb(ERROR),
            cables,
            devices: theme.devices,
            cable_width: 2,
            cable_slack: 50,
        }
    }
}

pub const HEADER: i32 = 50;
pub const STATUS: i32 = 20;
pub const DEFAULT_SIDEBAR: i32 = 142;
pub const COLLAPSED: i32 = 23;
pub const FILE_TAB: Rect = Rect {
    x: 110,
    y: 1,
    w: 51,
    h: 20,
};
pub const DEVICE_TAB: Rect = Rect {
    x: 164,
    y: 1,
    w: 62,
    h: 20,
};
pub const SETTINGS_TAB: Rect = Rect {
    x: 229,
    y: 1,
    w: 55,
    h: 20,
};
pub const SIGNAL_TAB: Rect = Rect {
    x: 288,
    y: 1,
    w: 62,
    h: 20,
};
pub const INVENTORY_TAB: Rect = Rect {
    x: 354,
    y: 1,
    w: 83,
    h: 20,
};

pub fn viewport(w: i32, h: i32, sidebar: i32) -> Rect {
    Rect {
        x: sidebar,
        y: HEADER,
        w: (w - sidebar).max(1),
        h: (h - HEADER - STATUS).max(1),
    }
}

pub fn initial_camera(view: Rect) -> Camera {
    Camera {
        x: 0.0,
        y: 0.0,
        zoom: 1.0,
        viewport: view,
    }
}

fn world_title(f: &mut Frame, cam: Camera, rect: Rect, label: &str, pal: &Palette) {
    p::box_world(f, cam, rect, pal.panel, pal.border, 0x7d9da8);
    p::text(
        f,
        cam,
        (rect.x + 7, rect.y + 5),
        label,
        Face::Title,
        rect.w - 14,
        pal.text,
    );
}

fn module(
    f: &mut Frame,
    cam: Camera,
    atlas: &Atlas,
    pal: &Palette,
    r: Rect,
    title: &str,
    tint: Color,
) {
    if !cam.visible(r) {
        return;
    }
    atlas.frame(f, cam, "frame.window", r, Some(tint));
    world_title(
        f,
        cam,
        Rect {
            x: r.x + 4,
            y: r.y + 4,
            w: r.w - 8,
            h: 27,
        },
        title,
        pal,
    );
    p::rect_world(
        f,
        cam,
        Rect {
            x: r.x + 8,
            y: r.y + 39,
            w: r.w - 16,
            h: 69,
        },
        0x142a35,
    );
    for (i, label) in ["IN 1", "IN 2", "OUT 1", "OUT 2"].iter().enumerate() {
        let x = r.x + 45 + i as i32 * 69;
        p::text(f, cam, (x - 16, r.y + 45), label, Face::Body, 59, pal.text);
        atlas.sprite_at_pivot(f, cam, "port.trs", x, r.y + 73);
    }
    p::text(
        f,
        cam,
        (r.x + 11, r.y + 113),
        "DYNAMICS / LINE",
        Face::Body,
        r.w - 22,
        pal.muted,
    );
}

pub fn draw_world(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    bay: &Bay,
    selected: Option<(usize, &'static str)>,
    project: Option<&Project>,
) {
    f.clip(cam.viewport);
    f.rect(cam.viewport, pal.canvas);
    let start_x = ((cam.x / 24.0).floor() as i32 * 24).max(-1000);
    let end_x = (cam.x + cam.viewport.w as f64 / cam.zoom) as i32 + 24;
    let start_y = ((cam.y / 24.0).floor() as i32 * 24).max(-1000);
    let end_y = (cam.y + cam.viewport.h as f64 / cam.zoom) as i32 + 24;
    for x in (start_x..end_x).step_by(24) {
        for y in (start_y..end_y).step_by(24) {
            p::rect_world(f, cam, Rect { x, y, w: 1, h: 1 }, pal.grid);
        }
    }
    let bay_geometry = patchbay::Geometry::detail(bay.pairs.len());
    let bay_bottom = bay_geometry.panel.y + bay_geometry.panel.h;
    let rack = Rect {
        x: 8,
        y: 8,
        w: (bay_geometry.panel.w + 16).max(646),
        h: bay_bottom + if bay.reference { 194 } else { 6 } - 8,
    };
    atlas.frame(f, cam, "frame.window", rack, Some(0x102632));
    world_title(
        f,
        cam,
        Rect {
            x: 12,
            y: 12,
            w: rack.w - 8,
            h: 27,
        },
        if bay.reference {
            "PATCHBAY / REFERENCE + GRAPHIC SAMPLES"
        } else {
            "PATCHBAY / DOCUMENT (MODE EDIT)"
        },
        pal,
    );
    patchbay::draw(f, cam, pal, atlas, bay_geometry, bay, selected, project);
    if bay.reference {
        // Keep the specimens below the full-height bay without changing their scale.
        let cam = Camera {
            y: cam.y - f64::from(bay_bottom + 16 - 328),
            ..cam
        };
        module(
            f,
            cam,
            atlas,
            pal,
            Rect {
                x: 18,
                y: 328,
                w: 300,
                h: 126,
            },
            "DRAWMER DL241",
            0x354858,
        );
        module(
            f,
            cam,
            atlas,
            pal,
            Rect {
                x: 342,
                y: 328,
                w: 300,
                h: 126,
            },
            "BSS DPR-404",
            0x315446,
        );
        // A separate graphical specimen: these cables do NOT depict connections
        // to the reference patchbay or an editable Wirebay document.
        p::curve(
            f,
            cam,
            [(270, 401), (286, 477), (371, 477), (387, 401)],
            5,
            pal.cables[0],
            0xffaaa5,
        );
        p::curve(
            f,
            cam,
            [(201, 401), (249, 490), (453, 490), (456, 401)],
            4,
            pal.cables[1],
            0xffdba0,
        );
        for (x, y) in [(270, 401), (387, 401), (201, 401), (456, 401)] {
            atlas.sprite_at_pivot(f, cam, "plug.trs", x, y);
        }
        p::curve(
            f,
            cam,
            [(276, 448), (338, 492), (375, 492), (450, 448)],
            2,
            pal.blue,
            0xc3e6fb,
        );
        p::box_world(
            f,
            cam,
            Rect {
                x: 341,
                y: 473,
                w: 37,
                h: 20,
            },
            pal.panel,
            pal.border,
            pal.blue,
        );
        p::text(f, cam, (347, 477), "×4", Face::Body, 29, pal.text);
        p::text(
            f,
            cam,
            (25, 474),
            "CABLES / RELATION : EXEMPLES VISUELS",
            Face::Body,
            300,
            pal.muted,
        );
    }
}

fn screen_camera(w: i32, h: i32) -> Camera {
    Camera {
        x: 0.0,
        y: 0.0,
        zoom: 1.0,
        viewport: Rect { x: 0, y: 0, w, h },
    }
}

fn button(
    f: &mut Frame,
    atlas: &Atlas,
    camera: Camera,
    rect: Rect,
    text: &str,
    selected: bool,
    pal: &Palette,
) {
    atlas.frame(
        f,
        camera,
        if selected {
            "button.selected"
        } else {
            "button.normal"
        },
        rect,
        Some(if selected { pal.accent } else { pal.chrome }),
    );
    p::screen_text(
        f,
        rect.x + 4,
        rect.y + 4,
        text,
        Face::Body,
        rect.w - 8,
        if selected { 0x091b22 } else { pal.text },
    );
}

#[allow(clippy::too_many_arguments)]
pub fn draw_ui(
    f: &mut Frame,
    pal: &Palette,
    atlas: &Atlas,
    bay: &Bay,
    project: Option<&Project>,
    unit: Option<UnitId>,
    sidebar: i32,
    selected: Option<(usize, &'static str)>,
    status: &str,
    zoom: f64,
    overview: bool,
    selected_port: Option<&End>,
    split: Option<wirebay::document::project::ProjectSplit>,
    matrix: bool,
    signal: Option<&str>,
    inventory: bool,
) {
    let (w, h) = (f.width, f.height);
    f.clip(Rect { x: 0, y: 0, w, h });
    let screen = screen_camera(w, h);
    f.rect(
        Rect {
            x: 0,
            y: 0,
            w,
            h: HEADER,
        },
        pal.chrome,
    );
    f.rect(
        Rect {
            x: 0,
            y: 22,
            w,
            h: 1,
        },
        pal.border,
    );
    f.rect(
        Rect {
            x: 0,
            y: HEADER - 1,
            w,
            h: 1,
        },
        pal.border,
    );
    p::screen_text(f, 5, 4, "WIREBAY", Face::Title, 105, pal.text);
    button(f, atlas, screen, FILE_TAB, "FILE", false, pal);
    button(f, atlas, screen, DEVICE_TAB, "DEVICE", false, pal);
    button(f, atlas, screen, SETTINGS_TAB, "PREFS", false, pal);
    if project.is_some() {
        button(
            f,
            atlas,
            screen,
            SIGNAL_TAB,
            "SIGNAL",
            signal.is_some(),
            pal,
        );
        button(f, atlas, screen, INVENTORY_TAB, "INVENTORY", inventory, pal);
    }
    p::screen_text(
        f,
        445,
        6,
        if bay.reference {
            "REFERENCE / NON-DOCUMENT"
        } else if matrix {
            "STUDIO / MATRIX"
        } else if split.is_some() {
            "STUDIO / SPLIT"
        } else if overview {
            if bay.side == Side::Rear {
                "STUDIO / REAR"
            } else {
                "STUDIO / FRONT"
            }
        } else {
            "DOCUMENT / MODES EDIT"
        },
        Face::Body,
        w - 455,
        pal.muted,
    );
    if let Some(label) = signal {
        let x = sidebar + 378;
        p::screen_text(f, x, 28, label, Face::Body, w - x - 5, pal.pending);
    }
    button(
        f,
        atlas,
        screen,
        Rect {
            x: 3,
            y: 25,
            w: 19,
            h: 21,
        },
        if sidebar == COLLAPSED { ">" } else { "<" },
        false,
        pal,
    );
    let start = sidebar + 3;
    if project.is_some() {
        button(
            f,
            atlas,
            screen,
            Rect {
                x: start + 298,
                y: 25,
                w: 71,
                h: 21,
            },
            "MATRIX",
            matrix,
            pal,
        );
    }
    if project.is_some() && unit.is_some() {
        button(
            f,
            atlas,
            screen,
            Rect {
                x: start + 218,
                y: 25,
                w: 76,
                h: 21,
            },
            "STUDIO",
            overview,
            pal,
        );
    }
    if overview {
        button(
            f,
            atlas,
            screen,
            Rect {
                x: start + 104,
                y: 25,
                w: 52,
                h: 21,
            },
            "SPLIT",
            split.is_some(),
            pal,
        );
        if let Some(axis) = split {
            let label = match axis {
                wirebay::document::project::ProjectSplit::SideBySide => "SIDE",
                wirebay::document::project::ProjectSplit::Stacked => "STACK",
            };
            button(
                f,
                atlas,
                screen,
                Rect {
                    x: start + 158,
                    y: 25,
                    w: 58,
                    h: 21,
                },
                label,
                false,
                pal,
            );
        }
    }
    {
        button(
            f,
            atlas,
            screen,
            Rect {
                x: start,
                y: 25,
                w: 48,
                h: 21,
            },
            "REAR",
            bay.side == Side::Rear,
            pal,
        );
        if !bay.reference {
            button(
                f,
                atlas,
                screen,
                Rect {
                    x: start + 50,
                    y: 25,
                    w: 52,
                    h: 21,
                },
                "FRONT",
                bay.side == Side::Front,
                pal,
            );
        }
    }
    f.rect(
        Rect {
            x: 0,
            y: HEADER,
            w: sidebar,
            h: h - HEADER - STATUS,
        },
        pal.chrome,
    );
    if sidebar > COLLAPSED {
        f.rect(
            Rect {
                x: sidebar - 2,
                y: HEADER,
                w: 2,
                h: h - HEADER - STATUS,
            },
            pal.border,
        );
        p::screen_text(
            f,
            5,
            54,
            if overview { "RACKS" } else { "PATCHBAYS" },
            Face::Body,
            sidebar - 8,
            pal.text,
        );
        if let Some(project) = project {
            if overview {
                for (index, frame) in project
                    .layout
                    .frames
                    .values()
                    .filter(|frame| frame.rack.is_some())
                    .enumerate()
                {
                    let y = 72 + index as i32 * 21;
                    if y + 18 >= h - STATUS {
                        break;
                    }
                    p::screen_text(f, 7, y, &frame.name, Face::Body, sidebar - 12, pal.text);
                }
            } else {
                for (index, id) in project
                    .document
                    .units()
                    .filter(|&id| project.document.is_bay(id))
                    .enumerate()
                {
                    let y = 72 + index as i32 * 21;
                    if y + 18 >= h - STATUS {
                        break;
                    }
                    let active = unit == Some(id);
                    if active {
                        f.rect(
                            Rect {
                                x: 3,
                                y: y - 2,
                                w: sidebar - 6,
                                h: 19,
                            },
                            pal.border,
                        );
                    }
                    let alias = project.document.alias(id);
                    p::screen_text(f, 7, y, alias, Face::Body, sidebar - 12, pal.text);
                }
            }
        } else {
            p::screen_text(
                f,
                7,
                75,
                "PB2 / 24 PAIRS",
                Face::Body,
                sidebar - 12,
                pal.text,
            );
            p::screen_text(
                f,
                7,
                95,
                "12 DOCUMENTEES",
                Face::Body,
                sidebar - 12,
                pal.muted,
            );
            p::screen_text(
                f,
                7,
                118,
                "NATIVE PREVIEW",
                Face::Body,
                sidebar - 12,
                pal.muted,
            );
        }
        if overview {
            if let (Some(project), Some(end)) = (project, selected_port) {
                let doc = &project.document;
                let y = 216;
                f.rect(
                    Rect {
                        x: 3,
                        y: y - 8,
                        w: sidebar - 6,
                        h: 1,
                    },
                    pal.border,
                );
                let show = |f: &mut Frame, line, text: &str, color| {
                    p::screen_text(f, 6, y + line * 16, text, Face::Body, sidebar - 10, color);
                };
                show(f, 0, "SELECTED PORT", pal.text);
                show(f, 1, doc.name(end.unit), pal.text);
                if let Some(socket) = doc.socket(end) {
                    show(f, 2, &socket.label, pal.text);
                    show(
                        f,
                        3,
                        &format!(
                            "{} / {}",
                            socket.connector,
                            if end.is_front() { "FRONT" } else { "REAR" }
                        ),
                        pal.muted,
                    );
                }
                if let Some(id) = doc.attached(end) {
                    show(f, 5, &format!("CABLE #{id}"), pal.accent);
                    if let Some(cable) = doc.cables.get(&id) {
                        for (index, peer) in
                            cable.ends().filter(|&peer| peer != end).take(2).enumerate()
                        {
                            show(f, 6 + index as i32 * 2, doc.name(peer.unit), pal.text);
                            if let Some(socket) = doc.socket(peer) {
                                show(
                                    f,
                                    7 + index as i32 * 2,
                                    &format!(
                                        "{} / {}",
                                        socket.label,
                                        if peer.is_front() { "FRONT" } else { "REAR" }
                                    ),
                                    pal.muted,
                                );
                            }
                        }
                    }
                } else {
                    show(f, 5, "NO CABLE", pal.muted);
                }
            }
        }
        if let Some((number, row)) = selected.filter(|_| !overview) {
            if let Some(pair) = bay.pairs.iter().find(|pair| pair.number == number) {
                let info_y = 190;
                f.rect(
                    Rect {
                        x: 3,
                        y: info_y - 3,
                        w: sidebar - 6,
                        h: 1,
                    },
                    pal.border,
                );
                p::screen_text(
                    f,
                    6,
                    info_y,
                    &format!("PAIR {number:02} / {row}"),
                    Face::Body,
                    sidebar - 8,
                    pal.text,
                );
                for (offset, tag, entry, occupied) in [
                    (19, "TOP", pair.top.as_ref(), pair.top_occupied),
                    (62, "BOTTOM", pair.bottom.as_ref(), pair.bottom_occupied),
                ] {
                    p::screen_text(
                        f,
                        6,
                        info_y + offset,
                        tag,
                        Face::Body,
                        sidebar - 8,
                        pal.muted,
                    );
                    if let Some(entry) = entry {
                        p::screen_text(
                            f,
                            6,
                            info_y + offset + 14,
                            &entry.alias,
                            Face::Body,
                            sidebar - 8,
                            pal.text,
                        );
                        p::screen_text(
                            f,
                            6,
                            info_y + offset + 28,
                            &format!(
                                "{}  {}",
                                entry.channel,
                                if occupied { "PATCHED" } else { "FREE" }
                            ),
                            Face::Body,
                            sidebar - 8,
                            pal.muted,
                        );
                    } else {
                        p::screen_text(
                            f,
                            6,
                            info_y + offset + 14,
                            "NO LABEL",
                            Face::Body,
                            sidebar - 8,
                            pal.muted,
                        );
                    }
                }
                p::screen_text(
                    f,
                    6,
                    info_y + 111,
                    &format!("MODE  {}", pair.mode.map_or("?", |mode| mode.name())),
                    Face::Body,
                    sidebar - 8,
                    pal.text,
                );
                p::screen_text(
                    f,
                    6,
                    info_y + 128,
                    &format!(
                        "CONTACT  {}",
                        match pair.continuity {
                            Some(true) => "CLOSED",
                            Some(false) => "OPEN",
                            None if bay.reference => "N/A",
                            None => "UNKNOWN",
                        }
                    ),
                    Face::Body,
                    sidebar - 8,
                    pal.muted,
                );
            }
            p::screen_text(
                f,
                6,
                h - 57,
                &format!("{row} {number:02}"),
                Face::Body,
                sidebar - 8,
                pal.text,
            );
        }
        let specimens = h - 155;
        if project.is_none() && specimens > 190 {
            p::screen_text(
                f,
                6,
                specimens,
                "FONTS / NATIVE",
                Face::Body,
                sidebar - 8,
                pal.text,
            );
            p::screen_text(
                f,
                6,
                specimens + 16,
                "COZETTE  Aa é",
                Face::Body,
                sidebar - 8,
                pal.muted,
            );
            p::screen_text(
                f,
                6,
                specimens + 32,
                "UNSCII-8  0123",
                Face::Micro,
                sidebar - 8,
                pal.muted,
            );
            p::screen_text(
                f,
                6,
                specimens + 43,
                "UNSCII-ALT  0123",
                Face::Alt,
                sidebar - 8,
                pal.muted,
            );
            p::screen_text(
                f,
                6,
                specimens + 56,
                "UNSCII-16",
                Face::Title,
                sidebar - 8,
                pal.muted,
            );
        }
    }
    f.rect(
        Rect {
            x: 0,
            y: h - STATUS,
            w,
            h: STATUS,
        },
        pal.chrome,
    );
    f.rect(
        Rect {
            x: 0,
            y: h - STATUS,
            w,
            h: 1,
        },
        pal.border,
    );
    p::screen_text(
        f,
        5,
        h - STATUS + 4,
        status,
        Face::Body,
        (w - 100).max(0),
        pal.muted,
    );
    p::screen_text(
        f,
        w - 53,
        h - STATUS + 4,
        &format!("{}%", (zoom * 100.0).round() as i32),
        Face::Body,
        50,
        pal.text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_uses_separate_cable_file() {
        let p = Palette::load(
            include_str!("../../config/theme.json"),
            include_str!("../../config/cables/wbcables_classic.json"),
        )
        .unwrap();
        assert_ne!(p.cables[0], p.border);
    }
    #[test]
    fn chrome_and_canvas_are_independent() {
        let a = viewport(800, 600, DEFAULT_SIDEBAR);
        let b = viewport(800, 600, COLLAPSED);
        assert_eq!(a.y, b.y);
        assert!(b.w > a.w);
        assert_eq!(initial_camera(a).zoom, 1.0);
        assert_eq!(initial_camera(b).zoom, 1.0);
    }

    #[test]
    fn reference_shows_known_columns_at_native_scale_below_the_rack_header() {
        let bay = patchbay::Geometry::detail(24);
        let view = viewport(800, 600, DEFAULT_SIDEBAR);
        let cam = initial_camera(view);
        assert!(bay.panel.y >= 12 + 27 + 4);
        assert!(view.contains(cam.point(
            f64::from(bay.jack(11, true).0),
            f64::from(bay.jack(11, true).1)
        )));
        assert!(!view.contains(cam.point(
            f64::from(bay.jack(23, true).0),
            f64::from(bay.jack(23, true).1)
        )));
    }
}
