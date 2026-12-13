use crate::{
    atlas::Atlas,
    paint::{self as p, Camera, Color, Face, Frame, Rect},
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
    pub green: Color,
    pub orange: Color,
    pub cables: [Color; 4],
}

fn hex(s: &str) -> Option<Color> {
    u32::from_str_radix(s.strip_prefix('#')?, 16).ok()
}
impl Palette {
    pub fn load(theme: &str, cables: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let theme: serde_json::Value = serde_json::from_str(theme)?;
        let cable: serde_json::Value = serde_json::from_str(cables)?;
        let role = |name| -> Result<Color, Box<dyn std::error::Error>> {
            Ok(
                hex(theme["roles"][name].as_str().ok_or("missing theme role")?)
                    .ok_or("invalid theme color")?,
            )
        };
        let mut colors = [0; 4];
        for (index, color) in colors.iter_mut().enumerate() {
            *color = hex(cable["cables"][index]
                .as_str()
                .ok_or("missing cable color")?)
            .ok_or("invalid cable color")?;
        }
        Ok(Self {
            canvas: role("canvas")?,
            grid: role("grid")?,
            chrome: role("chrome")?,
            panel: role("panel")?,
            border: role("border")?,
            text: role("text")?,
            muted: role("muted_text")?,
            accent: role("accent")?,
            blue: role("blue")?,
            green: role("green")?,
            orange: role("orange")?,
            cables: colors,
        })
    }
}

fn title(f: &mut Frame, cam: Camera, x: i32, y: i32, w: i32, label: &str, pal: &Palette) {
    p::box_world(
        f,
        cam,
        Rect { x, y, w, h: 25 },
        pal.panel,
        pal.border,
        0x7d9da8,
    );
    p::text(
        f,
        cam,
        (x + 12, y + 6),
        label,
        Face::Title,
        w - 24,
        pal.text,
    );
}

#[allow(clippy::too_many_arguments)] // The group is one scene primitive: position, span, name, style.
fn group(
    f: &mut Frame,
    cam: Camera,
    x: i32,
    y: i32,
    slots: i32,
    label: &str,
    pal: &Palette,
    tint: Color,
) {
    let w = 30 * slots - 3;
    p::box_world(f, cam, Rect { x, y, w, h: 18 }, tint, pal.border, 0x7a9fa8);
    p::text(
        f,
        cam,
        (x + (w - label.len() as i32 * 6) / 2, y + 3),
        label,
        Face::Body,
        w - 8,
        pal.text,
    );
}

const CHANNELS: [&str; 24] = [
    "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11", "12", "13", "14", "15", "16",
    "17", "18", "19", "20", "21", "22", "23", "24",
];

fn patchbay(f: &mut Frame, cam: Camera, pal: &Palette, atlas: &Atlas) {
    let r = Rect {
        x: 42,
        y: 70,
        w: 768,
        h: 268,
    };
    if !cam.visible(r) {
        return;
    }
    atlas.frame(f, cam, "window", r, Some(0x233d50));
    title(
        f,
        cam,
        46,
        74,
        760,
        "SAMSON S-PATCH PLUS  |  24 PAIRS  |  REAR",
        pal,
    );
    p::text(
        f,
        cam,
        (55, 107),
        "TOP   /   SOURCES",
        Face::Body,
        200,
        pal.text,
    );
    p::text(
        f,
        cam,
        (545, 107),
        "N NORMAL  H HALF  T THRU",
        Face::Body,
        245,
        pal.muted,
    );
    let x0 = 69;
    group(f, cam, x0, 126, 8, "OCTOPRE  /  LINE OUT", pal, 0x315773);
    group(f, cam, x0 + 240, 126, 8, "DAW  /  PLAYBACK", pal, 0x41516a);
    group(f, cam, x0 + 480, 126, 8, "DESK  /  AUX OUT", pal, 0x405e56);
    p::text(f, cam, (49, 174), "TOP", Face::Micro, 25, pal.muted);
    for i in 0..24 {
        let x = x0 + i * 30 + 14;
        p::text(
            f,
            cam,
            (x - 8, 151),
            CHANNELS[i as usize],
            Face::Micro,
            16,
            pal.text,
        );
        // Each remote channel number is individual, even where section labels are shared.
        p::text(
            f,
            cam,
            (x - 8, 163),
            CHANNELS[(i % 8) as usize],
            Face::Micro,
            16,
            pal.muted,
        );
        p::socket(f, cam, x, 189, i == 2 || i == 12, pal.green);
    }
    p::rect_world(
        f,
        cam,
        Rect {
            x: 54,
            y: 207,
            w: 743,
            h: 2,
        },
        pal.border,
    );
    for i in 0..24 {
        let mode = if i < 8 {
            "N"
        } else if i < 16 {
            "H"
        } else {
            "T"
        };
        p::text(
            f,
            cam,
            (x0 + i * 30 + 11, 212),
            mode,
            Face::Micro,
            8,
            pal.orange,
        );
    }
    p::text(
        f,
        cam,
        (55, 229),
        "BOTTOM   /   DESTINATIONS",
        Face::Body,
        260,
        pal.text,
    );
    group(f, cam, x0, 247, 8, "DYNAMICS  /  IN", pal, 0x47604d);
    group(f, cam, x0 + 240, 247, 4, "MIX  /  MAIN IN", pal, 0x58526a);
    group(f, cam, x0 + 360, 247, 4, "MONITOR  /  IN", pal, 0x515d5b);
    group(
        f,
        cam,
        x0 + 480,
        247,
        8,
        "RECORDER  /  LINE IN",
        pal,
        0x57524a,
    );
    p::text(f, cam, (49, 301), "BOT", Face::Micro, 25, pal.muted);
    for i in 0..24 {
        let x = x0 + i * 30 + 14;
        p::text(
            f,
            cam,
            (x - 8, 270),
            CHANNELS[i as usize],
            Face::Micro,
            16,
            pal.text,
        );
        p::text(
            f,
            cam,
            (x - 8, 281),
            CHANNELS[(if i < 8 {
                i
            } else if i < 16 {
                (i - 8) % 4
            } else {
                i - 16
            }) as usize],
            Face::Micro,
            16,
            pal.muted,
        );
        p::socket(f, cam, x, 310, i == 3 || i == 16, pal.green);
    }
    // At small scales, never substitute new fonts or rearrange the patchbay.
}

#[allow(clippy::too_many_arguments)] // A module is one composite with explicit geometry and style.
fn module(
    f: &mut Frame,
    cam: Camera,
    pal: &Palette,
    atlas: &Atlas,
    rect: Rect,
    name: &str,
    tint: Color,
    input: &str,
) {
    if !cam.visible(rect) {
        return;
    }
    atlas.frame(f, cam, "window", rect, Some(tint));
    title(f, cam, rect.x + 4, rect.y + 4, rect.w - 8, name, pal);
    p::rect_world(
        f,
        cam,
        Rect {
            x: rect.x + 12,
            y: rect.y + 37,
            w: rect.w - 24,
            h: 45,
        },
        0x152a35,
    );
    for (i, label) in [input, "IN 2", "OUT 1", "OUT 2"].iter().enumerate() {
        let x = rect.x + 43 + i as i32 * 94;
        p::text(
            f,
            cam,
            (x - 15, rect.y + 42),
            label,
            Face::Body,
            70,
            pal.text,
        );
        p::socket(f, cam, x, rect.y + 69, i == 0 || i == 2, pal.green);
    }
    p::text(
        f,
        cam,
        (rect.x + 14, rect.y + 89),
        "DYNAMICS  /  LINE LEVEL",
        Face::Micro,
        rect.w - 20,
        pal.muted,
    );
}

fn cable(
    f: &mut Frame,
    cam: Camera,
    from: (i32, i32),
    to: (i32, i32),
    pal: &Palette,
    color: Color,
    light: Color,
) {
    let mid = ((from.0 + to.0) / 2, (from.1 + to.1) / 2);
    let h = (to.1 - from.1).abs().max(85);
    p::curve(
        f,
        cam,
        [from, (from.0, from.1 + h / 2), (to.0, to.1 - h / 2), to],
        5,
        color,
        light,
    );
    for (x, y) in [from, to] {
        let (sx, sy) = cam.point(x as f64, y as f64);
        let d = (cam.zoom * 11.0).round().max(3.0) as i32;
        f.disc(sx, sy, d + 2, 0x080f1c);
        f.disc(sx, sy, d, color);
        f.disc(sx - 1, sy - 1, (d / 3).max(1), light);
    }
    let _ = (mid, pal);
}

pub fn draw_world(f: &mut Frame, cam: Camera, pal: &Palette, atlas: &Atlas) {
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
    let rack = Rect {
        x: 18,
        y: 17,
        w: 816,
        h: 458,
    };
    atlas.frame(f, cam, "window", rack, Some(0x101f2c));
    title(
        f,
        cam,
        22,
        21,
        808,
        "PATCH / CONVERSION    +    DYNAMICS",
        pal,
    );
    p::text(
        f,
        cam,
        (645, 29),
        "RACK 01   /   REAR",
        Face::Body,
        170,
        pal.muted,
    );
    patchbay(f, cam, pal, atlas);
    module(
        f,
        cam,
        pal,
        atlas,
        Rect {
            x: 42,
            y: 353,
            w: 372,
            h: 105,
        },
        "DRAWMER DL241",
        0x354858,
        "IN 1",
    );
    module(
        f,
        cam,
        pal,
        atlas,
        Rect {
            x: 438,
            y: 353,
            w: 372,
            h: 105,
        },
        "BSS DPR-404",
        0x315446,
        "IN 1",
    );
    // Physical curves and distinct synthetic aggregate; no recomposition at zoom.
    cable(f, cam, (143, 189), (85, 422), pal, pal.cables[0], 0xffaaa5);
    cable(f, cam, (443, 189), (481, 422), pal, pal.cables[1], 0xffce88);
    cable(f, cam, (173, 310), (273, 422), pal, pal.cables[2], 0xffe6a3);
    cable(f, cam, (563, 310), (763, 422), pal, pal.cables[3], 0xa1ebcb);
    p::curve(
        f,
        cam,
        [(367, 422), (460, 466), (570, 466), (670, 422)],
        3,
        pal.blue,
        0xc3e6fb,
    );
    p::box_world(
        f,
        cam,
        Rect {
            x: 490,
            y: 441,
            w: 40,
            h: 21,
        },
        pal.panel,
        pal.border,
        pal.blue,
    );
    p::text(f, cam, (497, 446), "×4", Face::Body, 26, pal.text);
}

pub fn draw_ui(f: &mut Frame, pal: &Palette, atlas: &Atlas, zoom: f64) {
    let (w, h) = (f.width, f.height);
    f.clip(Rect { x: 0, y: 0, w, h });
    f.frame(
        Rect {
            x: 0,
            y: 0,
            w,
            h: 40,
        },
        pal.chrome,
        pal.border,
        pal.blue,
    );
    f.rect(
        Rect {
            x: 12,
            y: 9,
            w: 5,
            h: 19,
        },
        pal.orange,
    );
    f.rect(
        Rect {
            x: 20,
            y: 9,
            w: 5,
            h: 19,
        },
        pal.green,
    );
    f.rect(
        Rect {
            x: 28,
            y: 9,
            w: 5,
            h: 19,
        },
        pal.blue,
    );
    p::screen_text(f, 43, 12, "WIREBAY", Face::Title, 100, pal.text);
    p::screen_text(
        f,
        155,
        13,
        "FILE   EDIT   DEVICE   WIRING   VIEW",
        Face::Body,
        w - 160,
        pal.text,
    );
    f.frame(
        Rect {
            x: 0,
            y: 40,
            w,
            h: 42,
        },
        pal.panel,
        pal.border,
        pal.blue,
    );
    for (x, width, label, active) in [
        (7, 100, "DEVICE", false),
        (112, 65, "PB", false),
        (183, 75, "REAR", true),
        (263, 79, "FRONT", false),
        (347, 75, "SPLIT", false),
        (427, 85, "MATRIX", false),
    ] {
        if x + width > w {
            break;
        }
        atlas.frame(
            f,
            screen_camera(w, h),
            if active { "tab_active" } else { "tab_normal" },
            Rect {
                x,
                y: 45,
                w: width,
                h: 31,
            },
            Some(if active { pal.accent } else { pal.chrome }),
        );
        p::screen_text(
            f,
            x + 12,
            53,
            label,
            Face::Title,
            width - 17,
            if active { 0x061b24 } else { pal.text },
        );
    }
    let side_h = h - 110;
    atlas.frame(
        f,
        screen_camera(w, h),
        "window",
        Rect {
            x: 0,
            y: 82,
            w: 181,
            h: side_h,
        },
        Some(pal.chrome),
    );
    f.frame(
        Rect {
            x: 5,
            y: 89,
            w: 171,
            h: 30,
        },
        pal.panel,
        pal.border,
        pal.blue,
    );
    p::screen_text(f, 15, 98, "LIBRARY", Face::Title, 150, pal.text);
    let entries = [
        "RACKS",
        "\u{f03a} PATCH / DYNAMICS",
        "  MODULES (2)",
        "DEVICES",
        "  DRAWMER DL241",
        "  BSS DPR-404",
        "PATCHBAYS",
        "  SAMSON S-PATCH",
        "  TOP   24",
        "  BOTTOM 24",
    ];
    for (i, entry) in entries.iter().enumerate() {
        let y = 131 + i as i32 * 28;
        if y + 12 < h - 38 {
            p::screen_text(
                f,
                12,
                y,
                entry,
                if i == 0 || i == 3 || i == 6 {
                    Face::Title
                } else {
                    Face::Body
                },
                160,
                if i == 0 || i == 3 || i == 6 {
                    pal.text
                } else {
                    pal.muted
                },
            );
        }
    }
    // Permanently visible native widget/font specimen; not a new interactive panel.
    if h >= 580 {
        let camera = screen_camera(w, h);
        let top = h - 162;
        p::screen_text(f, 12, top, "BITMAP  /  GFX", Face::Body, 160, pal.text);
        atlas.frame(
            f,
            camera,
            "button_normal",
            Rect {
                x: 9,
                y: top + 18,
                w: 71,
                h: 24,
            },
            Some(pal.panel),
        );
        atlas.frame(
            f,
            camera,
            "button_selected",
            Rect {
                x: 84,
                y: top + 18,
                w: 85,
                h: 24,
            },
            Some(pal.accent),
        );
        p::screen_text(f, 18, top + 24, "NORMAL", Face::Body, 59, pal.text);
        p::screen_text(f, 94, top + 24, "ACTIVE", Face::Body, 69, 0x081a24);
        atlas.frame(
            f,
            camera,
            "sunken_normal",
            Rect {
                x: 9,
                y: top + 46,
                w: 135,
                h: 19,
            },
            Some(pal.chrome),
        );
        p::screen_text(f, 16, top + 50, "COZETTE  Aa  é", Face::Body, 120, pal.text);
        atlas.sprite(f, camera, "icon_search", 147, top + 52);
        atlas.sprite(f, camera, "check_selected", 11, top + 70);
        p::screen_text(
            f,
            25,
            top + 70,
            "UNSCII-8  0123",
            Face::Micro,
            136,
            pal.text,
        );
        p::screen_text(
            f,
            11,
            top + 82,
            "UNSCII-ALT  0123",
            Face::Alt,
            157,
            pal.text,
        );
        p::screen_text(f, 11, top + 95, "UNSCII-16", Face::Title, 155, pal.text);
        atlas.frame(
            f,
            camera,
            "scrollbar_bg",
            Rect {
                x: 11,
                y: top + 117,
                w: 154,
                h: 12,
            },
            None,
        );
        atlas.frame(
            f,
            camera,
            "scrollbar_thumb",
            Rect {
                x: 40,
                y: top + 117,
                w: 42,
                h: 12,
            },
            None,
        );
    }
    f.frame(
        Rect {
            x: 0,
            y: h - 28,
            w,
            h: 28,
        },
        pal.chrome,
        pal.border,
        pal.blue,
    );
    p::screen_text(
        f,
        12,
        h - 19,
        "REAR  |  GRAPHIC PROTOTYPE",
        Face::Body,
        230,
        pal.text,
    );
    let label = format!(
        "{}%  |  WHEEL ZOOM  /  DRAG PAN  /  1 RESET",
        (zoom * 100.0).round() as i32
    );
    if w >= 800 {
        p::screen_text(f, 245, h - 19, &label, Face::Body, w - 255, pal.muted);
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
}
