mod atlas;
mod font;
mod paint;
mod patchbay;
mod scene;

use paint::{Camera, Frame};
use std::{error::Error, time::Instant};
use wirebay::{document::project::Project, instance::UnitId};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

fn argument(name: &str) -> Option<String> {
    let args: Vec<_> = std::env::args().collect();
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
}

struct State {
    cam: Camera,
    sidebar: i32,
    bay: patchbay::Bay,
    project: Option<Project>,
    unit: Option<UnitId>,
    selected: Option<(usize, &'static str)>,
    status: String,
}

impl State {
    fn new(width: i32, height: i32, project: Option<Project>) -> Result<Self, Box<dyn Error>> {
        let unit = project
            .as_ref()
            .and_then(|p| p.document.units().find(|&id| p.document.is_bay(id)));
        let bay = if let (Some(p), Some(id)) = (&project, unit) {
            patchbay::Bay::from_project(p, id, patchbay::Side::Rear).ok_or("missing patchbay")?
        } else if project.is_some() {
            return Err("document contains no patchbay".into());
        } else {
            patchbay::Bay::reference()
        };
        Ok(Self {
            cam: scene::initial_camera(scene::viewport(width, height, scene::DEFAULT_SIDEBAR)),
            sidebar: scene::DEFAULT_SIDEBAR,
            bay,
            project,
            unit,
            selected: None,
            status: "READ ONLY | 12 PAIRS/PAGE | WHEEL ZOOM | DRAG PAN | R RELOAD GFX".into(),
        })
    }

    fn viewport(&mut self, w: i32, h: i32) {
        self.cam.viewport = scene::viewport(w, h, self.sidebar);
    }

    fn click(&mut self, point: (i32, i32), w: i32, h: i32) -> bool {
        let (x, y) = point;
        if (24..50).contains(&y) {
            if x < 23 {
                self.sidebar = if self.sidebar == scene::COLLAPSED {
                    scene::DEFAULT_SIDEBAR
                } else {
                    scene::COLLAPSED
                };
                self.viewport(w, h);
                return true;
            }
            let start = self.sidebar + 3;
            if x >= start && x < start + 48 {
                self.set_side(patchbay::Side::Rear);
                return true;
            }
            if !self.bay.reference && x >= start + 50 && x < start + 102 {
                self.set_side(patchbay::Side::Front);
                return true;
            }
            let pages = start + if self.bay.reference { 52 } else { 104 };
            if (pages..pages + 20).contains(&x) {
                self.bay.select_page(false);
                self.selected = None;
                return true;
            }
            if (pages + 22..pages + 42).contains(&x) {
                self.bay.select_page(true);
                self.selected = None;
                return true;
            }
            return false;
        }
        if x < self.sidebar && y >= scene::HEADER && y < h - scene::STATUS {
            if y >= 72 {
                let index = (y - 72) / 21;
                let next = self.project.as_ref().and_then(|p| {
                    p.document
                        .units()
                        .filter(|&id| p.document.is_bay(id))
                        .nth(index as usize)
                });
                if let (Some(p), Some(id)) = (self.project.as_ref(), next) {
                    if let Some(bay) = patchbay::Bay::from_project(p, id, self.bay.side) {
                        self.bay = bay;
                        self.unit = Some(id);
                        self.selected = None;
                        self.status = format!("{} / READ ONLY", p.document.name(id));
                        return true;
                    }
                }
            }
            return false;
        }
        if let Some((number, row)) = self.bay.hit(self.cam, point) {
            self.selected = Some((number, row));
            self.status = format!("{} {} | {} | READ ONLY", row, number, self.bay.title);
            return true;
        }
        false
    }

    fn set_side(&mut self, side: patchbay::Side) {
        if self.bay.side == side || self.bay.reference {
            return;
        }
        if let (Some(p), Some(id)) = (&self.project, self.unit) {
            if let Some(bay) = patchbay::Bay::from_project(p, id, side) {
                self.bay = bay;
                self.selected = None;
                self.status = format!(
                    "{} / READ ONLY",
                    if side == patchbay::Side::Rear {
                        "REAR"
                    } else {
                        "FRONT"
                    }
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)] // X11 drawable and pixel format are explicit at the upload boundary.
fn draw(
    c: &RustConnection,
    win: Window,
    gc: Gcontext,
    frame: &mut Frame,
    state: &State,
    palette: &scene::Palette,
    atlas: &atlas::Atlas,
    transfer: &mut Vec<u8>,
    masks: [u32; 3],
    byte_order: ImageOrder,
) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    scene::draw_world(frame, state.cam, palette, atlas, &state.bay, state.selected);
    scene::draw_ui(
        frame,
        palette,
        atlas,
        &state.bay,
        state.project.as_ref(),
        state.unit,
        state.sidebar,
        state.selected,
        &state.status,
        state.cam.zoom,
    );
    // Keep requests under the server's ordinary maximum length (without BIG-REQUESTS).
    let stripe = (100_000 / (frame.width as usize * 4)).clamp(1, 48);
    transfer.resize(frame.width as usize * stripe * 4, 0);
    for y in (0..frame.height as usize).step_by(stripe) {
        let rows = stripe.min(frame.height as usize - y);
        for (src, dest) in frame.pixels[y * frame.width as usize..(y + rows) * frame.width as usize]
            .iter()
            .zip(
                transfer[..rows * frame.width as usize * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut(),
            )
        {
            let rgb = *src;
            let convert = |component: u32, mask: u32| {
                if mask == 0 {
                    return 0;
                }
                let shift = mask.trailing_zeros();
                (((component * (mask >> shift) + 127) / 255) << shift) & mask
            };
            let pixel = convert((rgb >> 16) & 255, masks[0])
                | convert((rgb >> 8) & 255, masks[1])
                | convert(rgb & 255, masks[2]);
            let bytes = if byte_order == ImageOrder::LSB_FIRST {
                pixel.to_le_bytes()
            } else {
                pixel.to_be_bytes()
            };
            dest.copy_from_slice(&bytes);
        }
        c.put_image(
            ImageFormat::Z_PIXMAP,
            win,
            gc,
            frame.width as u16,
            rows as u16,
            0,
            y as i16,
            0,
            24,
            &transfer[..rows * frame.width as usize * 4],
        )?;
    }
    c.flush()?;
    if std::env::var_os("WIREBAY_PROTO_TIMING").is_some() {
        eprintln!(
            "redraw {}x{} {:.3} ms (raster + upload)",
            frame.width,
            frame.height,
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let width: i32 = argument("--width")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(1024);
    let height: i32 = argument("--height")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(600);
    if !(320..=2048).contains(&width) || !(300..=1200).contains(&height) {
        return Err("window must be 320..2048 by 300..1200".into());
    }
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("missing project root")?;
    let theme = std::fs::read_to_string(
        argument("--theme")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| base.join("config/theme.json")),
    )?;
    let cables = std::fs::read_to_string(
        argument("--cables")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| base.join("config/cables/wbcables_classic.json")),
    )?;
    let palette = scene::Palette::load(&theme, &cables)?;
    let atlas_dir = argument("--gfx")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("gfx/wirebay"));
    let mut atlas = atlas::Atlas::load(&atlas_dir)?;
    let project = argument("--open")
        .map(|path| Project::load(std::path::Path::new(&path)))
        .transpose()
        .map_err(|error| format!("Invalid project: {error}"))?;
    let mut state = State::new(width, height, project)?;
    let (c, root) = x11rb::connect(None)?;
    let screen = &c.setup().roots[root];
    let format = c
        .setup()
        .pixmap_formats
        .iter()
        .find(|f| f.depth == screen.root_depth)
        .ok_or("missing screen pixmap format")?;
    if screen.root_depth != 24 || format.bits_per_pixel != 32 {
        return Err("P0 requires 24-bit TrueColor / 32-bit storage X11 screen".into());
    }
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == screen.root_visual)
        .ok_or("missing visual")?;
    let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
    let order = c.setup().image_byte_order;
    let win = c.generate_id()?;
    c.create_window(
        screen.root_depth,
        win,
        screen.root,
        0,
        0,
        width as u16,
        height as u16,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &CreateWindowAux::new().background_pixel(0).event_mask(
            EventMask::EXPOSURE
                | EventMask::STRUCTURE_NOTIFY
                | EventMask::BUTTON_PRESS
                | EventMask::BUTTON_RELEASE
                | EventMask::POINTER_MOTION
                | EventMask::KEY_PRESS,
        ),
    )?
    .check()?;
    c.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Wirebay Graphic Prototype - Patchbay",
    )?;
    let protocols = c.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
    let close = c.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
    c.change_property32(PropMode::REPLACE, win, protocols, AtomEnum::ATOM, &[close])?;
    let gc = c.generate_id()?;
    c.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;
    c.map_window(win)?;
    c.flush()?;
    let mut frame = Frame::new(width, height);
    let mut transfer = Vec::new();
    enum Drag {
        Pan((i32, i32)),
        Sidebar,
    }
    let mut drag: Option<Drag> = None;
    let mut dirty = true;
    'running: loop {
        let mut event = c.wait_for_event()?;
        loop {
            match event {
                Event::Expose(_) => dirty = true,
                Event::ConfigureNotify(e) => {
                    if e.width as i32 != frame.width || e.height as i32 != frame.height {
                        frame = Frame::new(e.width as i32, e.height as i32);
                        state.viewport(frame.width, frame.height);
                        dirty = true;
                    }
                }
                Event::ButtonPress(e) => match e.detail {
                    1 => {
                        let point = (e.event_x.into(), e.event_y.into());
                        if point.0 >= state.sidebar - 3
                            && point.0 <= state.sidebar + 2
                            && point.1 >= scene::HEADER
                            && point.1 < frame.height - scene::STATUS
                            && state.sidebar != scene::COLLAPSED
                        {
                            drag = Some(Drag::Sidebar);
                        } else if state.click(point, frame.width, frame.height) {
                            dirty = true;
                        } else if point.0 >= state.cam.viewport.x
                            && point.1 >= state.cam.viewport.y
                            && point.1 < frame.height - scene::STATUS
                        {
                            drag = Some(Drag::Pan(point));
                        }
                    }
                    2 if (e.event_x as i32) >= state.cam.viewport.x
                        && (e.event_y as i32) >= state.cam.viewport.y
                        && (e.event_y as i32) < frame.height - scene::STATUS =>
                    {
                        drag = Some(Drag::Pan((e.event_x.into(), e.event_y.into())))
                    }
                    4 | 5
                        if (e.event_x as i32) >= state.cam.viewport.x
                            && (e.event_y as i32) >= state.cam.viewport.y
                            && (e.event_y as i32) < frame.height - scene::STATUS =>
                    {
                        state.cam.anchor_zoom(
                            (e.event_x.into(), e.event_y.into()),
                            if e.detail == 4 { 1.25 } else { 0.8 },
                        );
                        dirty = true;
                    }
                    _ => {}
                },
                Event::ButtonRelease(e) if e.detail == 1 || e.detail == 2 => drag = None,
                Event::MotionNotify(e) => match drag {
                    Some(Drag::Pan((x, y))) => {
                        state.cam.x -= (f64::from(e.event_x) - f64::from(x)) / state.cam.zoom;
                        state.cam.y -= (f64::from(e.event_y) - f64::from(y)) / state.cam.zoom;
                        drag = Some(Drag::Pan((e.event_x.into(), e.event_y.into())));
                        dirty = true;
                    }
                    Some(Drag::Sidebar) => {
                        state.sidebar = (e.event_x as i32).clamp(110, (frame.width - 320).max(110));
                        state.viewport(frame.width, frame.height);
                        dirty = true;
                    }
                    None => {}
                },
                Event::KeyPress(e) => {
                    // Resolve keysyms rather than relying on a server-specific keycode layout.
                    let mapping = c.get_keyboard_mapping(e.detail, 1)?.reply()?;
                    let sym = mapping
                        .keysyms
                        .get(if e.state.contains(KeyButMask::SHIFT) {
                            1
                        } else {
                            0
                        })
                        .copied()
                        .unwrap_or(0);
                    match sym {
                        0x31 => {
                            state.cam = scene::initial_camera(scene::viewport(
                                frame.width,
                                frame.height,
                                state.sidebar,
                            ));
                            dirty = true;
                        }
                        0x72 | 0x52 => match atlas::Atlas::load(&atlas_dir) {
                            Ok(new) => {
                                atlas = new;
                                state.status = "GFX RELOADED / MANUAL".into();
                                dirty = true;
                            }
                            Err(error) => {
                                state.status = format!("GFX RELOAD FAILED: {error}");
                                dirty = true;
                            }
                        },
                        0x71 | 0x51 | 0xff1b => break 'running,
                        0x2b | 0x3d => {
                            let center = (
                                state.cam.viewport.x + state.cam.viewport.w / 2,
                                state.cam.viewport.y + state.cam.viewport.h / 2,
                            );
                            state.cam.anchor_zoom(center, 1.25);
                            dirty = true;
                        }
                        0x2d => {
                            let center = (
                                state.cam.viewport.x + state.cam.viewport.w / 2,
                                state.cam.viewport.y + state.cam.viewport.h / 2,
                            );
                            state.cam.anchor_zoom(center, 0.8);
                            dirty = true;
                        }
                        _ => {}
                    }
                }
                Event::ClientMessage(e) if e.data.as_data32()[0] == close => break 'running,
                _ => {}
            }
            if let Some(next) = c.poll_for_event()? {
                event = next;
            } else {
                break;
            }
        }
        if dirty {
            draw(
                &c,
                win,
                gc,
                &mut frame,
                &state,
                &palette,
                &atlas,
                &mut transfer,
                masks,
                order,
            )?;
            dirty = false;
        }
    }
    Ok(())
}
