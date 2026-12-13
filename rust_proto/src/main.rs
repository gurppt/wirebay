mod atlas;
mod font;
mod paint;
mod patchbay;
mod scene;
mod studio;

use paint::{Camera, Frame};
use std::{collections::VecDeque, error::Error, path::PathBuf, time::Instant};
use wirebay::{
    document::{
        project::{Project, RouteDrawing, RouteKey},
        Cable, End, NormalMode,
    },
    instance::UnitId,
};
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

#[derive(Clone, Copy)]
struct ModeChange {
    unit: UnitId,
    pair: usize,
    before: Option<NormalMode>,
    after: Option<NormalMode>,
}

enum Edit {
    Mode(ModeChange),
    Repatch {
        id: u32,
        from: End,
        to: End,
    },
    Create {
        id: u32,
        cable: Cable,
    },
    Disconnect {
        id: u32,
        cable: Cable,
        routes: Vec<(RouteKey, RouteDrawing)>,
    },
}

struct State {
    cam: Camera,
    inactive_cam: Camera,
    sidebar: i32,
    bay: patchbay::Bay,
    project: Option<Project>,
    unit: Option<UnitId>,
    selected: Option<(usize, &'static str)>,
    selected_port: Option<End>,
    status: String,
    overview: bool,
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
    saved_revision: Option<u64>,
    save_as: Option<PathBuf>,
    exit_armed: bool,
    cable_drag: Option<(End, (i32, i32))>,
}

impl State {
    fn new(
        width: i32,
        height: i32,
        project: Option<Project>,
        save_as: Option<PathBuf>,
    ) -> Result<Self, Box<dyn Error>> {
        if project.is_none() && save_as.is_some() {
            return Err("--save-as requires --open".into());
        }
        let saved_revision = project.as_ref().map(Project::revision).transpose()?;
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
        let view = scene::viewport(width, height, scene::DEFAULT_SIDEBAR);
        let overview = project.is_some();
        let cam = project.as_ref().map_or_else(
            || scene::initial_camera(view),
            |project| studio::fit(project, view),
        );
        Ok(Self {
            cam,
            inactive_cam: scene::initial_camera(view),
            sidebar: scene::DEFAULT_SIDEBAR,
            bay,
            project,
            unit,
            selected: None,
            selected_port: None,
            status: if overview {
                "STUDIO / REAR | CLICK RACK | DRAG PORTS TO PATCH/REPATCH".into()
            } else {
                "READ ONLY | 12 PAIRS/PAGE | WHEEL ZOOM | DRAG PAN | R RELOAD GFX".into()
            },
            overview,
            undo: VecDeque::new(),
            redo: Vec::new(),
            saved_revision,
            save_as,
            exit_armed: false,
            cable_drag: None,
        })
    }

    fn viewport(&mut self, w: i32, h: i32) {
        self.cam.viewport = scene::viewport(w, h, self.sidebar);
        self.inactive_cam.viewport = self.cam.viewport;
    }

    fn click(&mut self, point: (i32, i32), w: i32, h: i32) -> bool {
        self.exit_armed = false;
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
            if self.project.is_some() && (start + 218..start + 294).contains(&x) {
                self.toggle_overview(w, h);
                return true;
            }
            if x >= start && x < start + 48 {
                self.set_side(patchbay::Side::Rear);
                if self.overview {
                    self.switch_view();
                }
                return true;
            }
            if !self.bay.reference && x >= start + 50 && x < start + 102 {
                self.set_side(patchbay::Side::Front);
                if self.overview {
                    self.switch_view();
                }
                return true;
            }
            let pages = start + if self.bay.reference { 52 } else { 104 };
            if self.overview {
                return false;
            }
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
                if self.overview {
                    if let Some(camera) = self
                        .project
                        .as_ref()
                        .and_then(|p| studio::focus(p, self.cam.viewport, index as usize))
                    {
                        self.cam = camera;
                        self.status = "RACK / REAR | DRAG PORTS TO PATCH/REPATCH".into();
                        return true;
                    }
                    return false;
                }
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
                        self.selected_port = None;
                        self.overview = false;
                        self.cam = scene::initial_camera(self.cam.viewport);
                        self.status =
                            format!("{} / MODE CLICK / PORTS READ ONLY", p.document.name(id));
                        return true;
                    }
                }
            }
            return false;
        }
        if self.overview {
            if let Some(p) = self.project.as_ref() {
                if let Some(end) = studio::port_hit(p, self.cam, point) {
                    let doc = &p.document;
                    let socket = doc.socket(&end).expect("visible port belongs to document");
                    self.status = if let Some(cable_id) = doc.attached(&end) {
                        format!(
                            "{} / {} / CABLE #{cable_id} | DRAG TO REPATCH",
                            doc.alias(end.unit),
                            socket.label
                        )
                    } else {
                        format!(
                            "{} / {} / FREE | DRAG TO PATCH",
                            doc.alias(end.unit),
                            socket.label
                        )
                    };
                    self.selected_port = Some(end);
                    return true;
                }
                if let Some(id) = studio::hit(p, self.cam, point) {
                    self.selected_port = None;
                    let name = p.document.name(id).to_owned();
                    if p.document.is_bay(id) {
                        if let Some(bay) = patchbay::Bay::from_project(p, id, self.bay.side) {
                            self.bay = bay;
                            self.unit = Some(id);
                            self.switch_view();
                            self.selected = None;
                        }
                    }
                    self.status = format!(
                        "{} / {}",
                        name,
                        if self.overview {
                            "RACK / READ ONLY"
                        } else {
                            "PATCHBAY / MODE CLICK / PORTS READ ONLY"
                        }
                    );
                    return true;
                }
            }
            return false;
        }
        if let Some((number, row)) = self.bay.hit(self.cam, point) {
            self.selected = Some((number, row));
            if row == "MODE" && self.project.is_some() {
                self.edit_mode(number);
            } else {
                self.status = format!("{} {} | {} | READ ONLY", row, number, self.bay.title);
            }
            return true;
        }
        false
    }

    fn toggle_overview(&mut self, w: i32, h: i32) {
        if self.project.is_none() {
            return;
        }
        self.viewport(w, h);
        self.switch_view();
    }

    fn switch_view(&mut self) {
        std::mem::swap(&mut self.cam, &mut self.inactive_cam);
        self.overview = !self.overview;
        self.selected = None;
        self.selected_port = None;
        self.status = if self.overview {
            "STUDIO / REAR | CLICK RACK | DRAG PORTS TO PATCH/REPATCH".into()
        } else {
            "PATCHBAY / MODE CLICK / PORTS READ ONLY".into()
        };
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
                    "{} / MODE CLICK / PORTS READ ONLY",
                    if side == patchbay::Side::Rear {
                        "REAR"
                    } else {
                        "FRONT"
                    }
                );
            }
        }
    }

    fn refresh_bay(&mut self) {
        if let (Some(p), Some(id)) = (&self.project, self.unit) {
            if let Some(mut bay) = patchbay::Bay::from_project(p, id, self.bay.side) {
                bay.page = self.bay.page;
                self.bay = bay;
            }
        }
    }

    fn modified(&self) -> bool {
        match (&self.project, self.saved_revision) {
            (Some(p), Some(saved)) => p.revision().map_or(true, |revision| revision != saved),
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    fn edit_mode(&mut self, pair: usize) {
        let (Some(p), Some(unit)) = (self.project.as_mut(), self.unit) else {
            return;
        };
        let doc = &mut p.document;
        let Some(wiring) = doc.bay_wiring(unit) else {
            return;
        };
        let choices = wiring.normal_modes();
        if choices.is_empty() {
            self.status = "MODE FIXED / NOT EDITABLE".into();
            return;
        }
        let before = doc.normal_mode(unit, pair);
        let next_mode = before
            .and_then(|m| choices.iter().position(|&v| v == m))
            .map_or(choices[0], |index| choices[(index + 1) % choices.len()]);
        let after = Some(next_mode);
        if !doc.set_normal_mode(unit, pair, after) {
            return;
        }
        self.push_edit(Edit::Mode(ModeChange {
            unit,
            pair,
            before,
            after,
        }));
        self.refresh_bay();
        self.exit_armed = false;
        self.status = format!(
            "MODE {pair:02}: {} → {} | UNSAVED / CTRL Z UNDO",
            before.map_or("?", NormalMode::abbreviation),
            next_mode.abbreviation()
        );
    }

    fn push_edit(&mut self, edit: Edit) {
        if self.undo.len() == 32 {
            self.undo.pop_front();
        }
        self.undo.push_back(edit);
        self.redo.clear();
    }

    fn patch_ports(&mut self, from: End, to: End) {
        let Some(p) = self.project.as_mut() else {
            return;
        };
        let doc = &mut p.document;
        if from == to {
            self.status = "DRAG CANCELLED".into();
            return;
        }
        let previous = doc.attached(&from);
        match doc.drop_end(&from, to.clone()) {
            Ok(id) => {
                let edit = if previous.is_some() {
                    Edit::Repatch {
                        id,
                        from,
                        to: to.clone(),
                    }
                } else {
                    Edit::Create {
                        id,
                        cable: doc.cables[&id].clone(),
                    }
                };
                self.push_edit(edit);
                self.selected_port = Some(to);
                self.refresh_bay();
                self.exit_armed = false;
                self.status = format!(
                    "CABLE #{id} {} / UNSAVED | CTRL Z UNDO",
                    if previous.is_some() {
                        "REPATCHED"
                    } else {
                        "CREATED"
                    }
                );
            }
            Err(error) => self.status = format!("PATCH REJECTED: {error}"),
        }
    }

    fn disconnect(&mut self, from: End) {
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let doc = &mut project.document;
        let Some(id) = doc.attached(&from) else {
            self.status = "FREE PORT / NOTHING TO DISCONNECT".into();
            return;
        };
        let cable = doc.cables[&id].clone();
        if doc.multipair_for(id).is_some()
            || cable.insert_y.is_some()
            || cable.distribution_y.is_some()
        {
            self.status = "ASSEMBLY: DISCONNECT IN FULL EDITOR".into();
            return;
        }
        let routes = project
            .layout
            .routes
            .iter()
            .filter(|((cable_id, _), _)| *cable_id == id)
            .map(|(key, drawing)| (*key, drawing.clone()))
            .collect();
        project
            .layout
            .routes
            .retain(|(cable_id, _), _| *cable_id != id);
        doc.cables.remove(&id);
        self.push_edit(Edit::Disconnect { id, cable, routes });
        self.selected_port = Some(from);
        self.refresh_bay();
        self.exit_armed = false;
        self.status = format!("CABLE #{id} DISCONNECTED / UNSAVED | CTRL Z UNDO");
    }

    fn step_edit(&mut self, redo: bool) {
        let entry = if redo {
            self.redo.pop()
        } else {
            self.undo.pop_back()
        };
        let Some(entry) = entry else {
            self.status = "NOTHING TO UNDO / REDO".into();
            return;
        };
        let Some(project) = self.project.as_mut() else {
            return;
        };
        let doc = &mut project.document;
        let outcome = match &entry {
            Edit::Mode(mode) => {
                let expected = if redo { mode.before } else { mode.after };
                let value = if redo { mode.after } else { mode.before };
                if doc.normal_mode(mode.unit, mode.pair) == expected
                    && doc.set_normal_mode(mode.unit, mode.pair, value)
                {
                    Ok(())
                } else {
                    Err("mode changed outside history")
                }
            }
            Edit::Repatch { id, from, to } => {
                let (source, dest) = if redo { (from, to) } else { (to, from) };
                if doc.attached(source) != Some(*id) {
                    Err("cable changed outside history")
                } else {
                    doc.drop_end(source, dest.clone()).map(|_| ())
                }
            }
            Edit::Create { id, cable } => {
                if redo {
                    if doc.cables.contains_key(id) || doc.validate_drop(&cable.a, &cable.b).is_err()
                    {
                        Err("new cable no longer valid")
                    } else {
                        doc.cables.insert(*id, cable.clone());
                        Ok(())
                    }
                } else if doc.cables.get(id) == Some(cable) {
                    doc.cables.remove(id);
                    Ok(())
                } else {
                    Err("new cable changed outside history")
                }
            }
            Edit::Disconnect { id, cable, routes } => {
                if redo {
                    if doc.cables.get(id) != Some(cable) {
                        Err("cable changed outside history")
                    } else {
                        doc.cables.remove(id);
                        for (key, _) in routes {
                            project.layout.routes.remove(key);
                        }
                        Ok(())
                    }
                } else if doc.cables.contains_key(id)
                    || doc.validate_drop(&cable.a, &cable.b).is_err()
                    || routes
                        .iter()
                        .any(|(key, _)| project.layout.routes.contains_key(key))
                {
                    Err("disconnected cable cannot be restored")
                } else {
                    doc.cables.insert(*id, cable.clone());
                    project.layout.routes.extend(routes.iter().cloned());
                    Ok(())
                }
            }
        };
        if let Err(error) = outcome {
            if redo {
                self.redo.push(entry);
            } else {
                self.undo.push_back(entry);
            }
            self.status = format!("UNDO / REDO FAILED: {error}");
            return;
        }
        let description = match &entry {
            Edit::Mode(mode) => format!("MODE {}", mode.pair),
            Edit::Repatch { id, from, to } => {
                self.selected_port = Some(if redo { to.clone() } else { from.clone() });
                format!("CABLE #{id}")
            }
            Edit::Create { id, cable } => {
                self.selected_port = Some(if redo {
                    cable.b.clone()
                } else {
                    cable.a.clone()
                });
                format!("CABLE #{id}")
            }
            Edit::Disconnect { id, cable, .. } => {
                self.selected_port = Some(cable.a.clone());
                format!("CABLE #{id}")
            }
        };
        if redo {
            self.undo.push_back(entry);
        } else {
            self.redo.push(entry);
        }
        self.refresh_bay();
        self.exit_armed = false;
        self.status = format!(
            "{} / {}{}",
            description,
            if redo { "REDO" } else { "UNDO" },
            if self.modified() { " / UNSAVED" } else { "" }
        );
    }

    fn save_copy(&mut self) {
        let (Some(project), Some(path)) = (&self.project, &self.save_as) else {
            self.status = "SAVE NEEDS --save-as /NEW/PATH (NO OVERWRITE)".into();
            return;
        };
        if !self.modified() {
            self.status = "NO CHANGES TO SAVE".into();
            return;
        }
        match project.save(path, false) {
            Ok(()) => {
                self.saved_revision = project.revision().ok();
                self.status = format!("SAVED COPY: {}", path.display());
                self.exit_armed = false;
            }
            Err(error) => self.status = format!("SAVE FAILED (SOURCE UNTOUCHED): {error}"),
        }
    }

    fn may_exit(&mut self) -> bool {
        if self.modified() && !self.exit_armed {
            self.status = "UNSAVED EDITS: CTRL S SAVE COPY / Q AGAIN DISCARD SESSION".into();
            self.exit_armed = true;
            false
        } else {
            true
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
    if state.overview {
        if let Some(project) = state.project.as_ref() {
            studio::draw(
                frame,
                state.cam,
                palette,
                atlas,
                project,
                state.selected_port.as_ref(),
                state.cable_drag.as_ref().map(|(end, point)| (end, *point)),
            );
        }
    } else {
        scene::draw_world(frame, state.cam, palette, atlas, &state.bay, state.selected);
    }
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
        state.overview,
        state.selected_port.as_ref(),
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
    let mut state = State::new(
        width,
        height,
        project,
        argument("--save-as").map(PathBuf::from),
    )?;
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
        Cable,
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
                        } else if let Some(end) = state
                            .project
                            .as_ref()
                            .filter(|_| state.overview)
                            .and_then(|project| studio::port_hit(project, state.cam, point))
                        {
                            state.click(point, frame.width, frame.height);
                            state.cable_drag = Some((end, point));
                            drag = Some(Drag::Cable);
                            dirty = true;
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
                Event::ButtonRelease(e) if e.detail == 1 || e.detail == 2 => {
                    if matches!(drag, Some(Drag::Cable)) {
                        if let Some((from, _)) = state.cable_drag.take() {
                            let point = (e.event_x.into(), e.event_y.into());
                            let target = state
                                .project
                                .as_ref()
                                .and_then(|p| studio::port_hit(p, state.cam, point));
                            if let Some(to) = target {
                                state.patch_ports(from, to);
                            } else if state
                                .project
                                .as_ref()
                                .is_some_and(|p| studio::empty_canvas(p, state.cam, point))
                            {
                                state.disconnect(from);
                            } else {
                                state.status = "PATCH CANCELLED / OUTSIDE PORT".into();
                            }
                            dirty = true;
                        }
                    }
                    drag = None;
                }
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
                    Some(Drag::Cable) => {
                        if let Some((_, point)) = &mut state.cable_drag {
                            *point = (e.event_x.into(), e.event_y.into());
                            dirty = true;
                        }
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
                    if !matches!(sym, 0x71 | 0x51 | 0xff1b) {
                        state.exit_armed = false;
                    }
                    match sym {
                        0x7a | 0x5a if e.state.contains(KeyButMask::CONTROL) => {
                            state.step_edit(e.state.contains(KeyButMask::SHIFT));
                            dirty = true;
                        }
                        0x79 | 0x59 if e.state.contains(KeyButMask::CONTROL) => {
                            state.step_edit(true);
                            dirty = true;
                        }
                        0x73 | 0x53 if e.state.contains(KeyButMask::CONTROL) => {
                            state.save_copy();
                            dirty = true;
                        }
                        0x31 => {
                            let view = scene::viewport(frame.width, frame.height, state.sidebar);
                            state.cam = if state.overview {
                                studio::fit(
                                    state.project.as_ref().expect("overview has project"),
                                    view,
                                )
                            } else {
                                scene::initial_camera(view)
                            };
                            dirty = true;
                        }
                        0xff09 => {
                            state.toggle_overview(frame.width, frame.height);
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
                        0xff1b if matches!(drag, Some(Drag::Cable)) => {
                            state.cable_drag = None;
                            state.status = "REPATCH CANCELLED / ESC".into();
                            drag = None;
                            dirty = true;
                        }
                        0x71 | 0x51 | 0xff1b => {
                            if state.may_exit() {
                                break 'running;
                            }
                            dirty = true;
                        }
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
                Event::ClientMessage(e) if e.data.as_data32()[0] == close => {
                    if state.may_exit() {
                        break 'running;
                    }
                    dirty = true;
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_navigation_opens_real_patchbay_and_returns_to_racks() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let first = project
            .layout
            .frames
            .values()
            .find_map(|frame| frame.rack.as_ref())
            .unwrap();
        let id = first.order[0];
        let origin = first.origin;
        let mut state = State::new(800, 600, Some(project), None).unwrap();
        assert!(state.overview);
        assert!(state.click((20, 80), 800, 600));
        assert!(state.cam.zoom > 0.9);
        let studio_origin = (state.cam.x, state.cam.y);
        let point = (
            state.cam.viewport.x
                + (((origin[0] + 30) as f64 - state.cam.x) * state.cam.zoom) as i32,
            state.cam.viewport.y
                + (((origin[1] + 46 + 20) as f64 - state.cam.y) * state.cam.zoom) as i32,
        );
        assert!(state.click(point, 800, 600));
        assert!(!state.overview);
        assert_eq!(state.unit, Some(id));
        state.cam.anchor_zoom((300, 200), 1.25);
        let bay_zoom = state.cam.zoom;
        assert!(state.click((state.sidebar + 3 + 230, 35), 800, 600));
        assert!(state.overview);
        assert_eq!((state.cam.x, state.cam.y), studio_origin);
        state.toggle_overview(800, 600);
        assert_eq!(state.cam.zoom, bay_zoom);
    }

    #[test]
    fn mode_edit_undo_redo_and_copy_never_replace_fixture() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json");
        let original_file = std::fs::read(&fixture).unwrap();
        let copy = std::path::PathBuf::from(format!(
            "/tmp/opencode/wb-mode-copy-test-{}.wirebay.json",
            std::process::id()
        ));
        assert!(!copy.exists());
        let project = Project::load(&fixture).unwrap();
        let mut state = State::new(800, 600, Some(project), Some(copy.clone())).unwrap();
        let unit = state.unit.unwrap();
        let before = state
            .project
            .as_ref()
            .unwrap()
            .document
            .normal_mode(unit, 1);
        state.edit_mode(1);
        let after = state
            .project
            .as_ref()
            .unwrap()
            .document
            .normal_mode(unit, 1);
        assert_ne!(before, after);
        assert!(state.modified());
        assert!(!state.may_exit()); // First close warns about unsaved changes.
        state.step_edit(false);
        assert_eq!(
            state
                .project
                .as_ref()
                .unwrap()
                .document
                .normal_mode(unit, 1),
            before
        );
        assert!(!state.modified());
        state.step_edit(true);
        state.save_copy();
        assert!(!state.modified());
        assert_eq!(
            Project::load(&copy).unwrap().document.normal_mode(unit, 1),
            after
        );
        let saved = std::fs::read(&copy).unwrap();
        state.edit_mode(1);
        state.save_copy(); // Refuses to replace even its own previous copy.
        assert!(state.status.starts_with("SAVE FAILED"));
        assert_eq!(std::fs::read(&copy).unwrap(), saved);
        assert_eq!(std::fs::read(fixture).unwrap(), original_file);
        std::fs::remove_file(copy).unwrap();
    }

    #[test]
    fn rear_drag_repatch_keeps_cable_identity_and_undo_restores_it() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let mut state = State::new(800, 600, Some(project), None).unwrap();
        let unit = state.unit.unwrap();
        let from = End::new(unit, "rear-top-22");
        let to = End::new(unit, "rear-top-24");
        let occupied = End::new(unit, "rear-top-21");
        let doc = &state.project.as_ref().unwrap().document;
        let id = doc.attached(&from).unwrap();
        assert!(doc.attached(&to).is_none());
        assert!(doc.attached(&occupied).is_some());
        let original = doc.cables[&id].clone();
        state.patch_ports(from.clone(), occupied.clone());
        assert_eq!(
            state.project.as_ref().unwrap().document.cables[&id],
            original
        );
        state.patch_ports(from.clone(), to.clone());
        let doc = &state.project.as_ref().unwrap().document;
        assert_eq!(doc.attached(&to), Some(id));
        assert!(doc.attached(&from).is_none());
        assert!(state.modified());
        state.step_edit(false);
        assert_eq!(
            state.project.as_ref().unwrap().document.cables[&id],
            original
        );
        assert!(!state.modified());
        state.step_edit(true);
        assert_eq!(
            state.project.as_ref().unwrap().document.attached(&to),
            Some(id)
        );
    }

    #[test]
    fn new_rear_cable_undo_redo_preserves_identity_without_touching_occupied_ports() {
        let project = Project::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/wirebay-lab-base.wirebay.json"),
        )
        .unwrap();
        let mut state = State::new(800, 600, Some(project), None).unwrap();
        let unit = state.unit.unwrap();
        let a = End::new(unit, "rear-top-24");
        let b = End::new(unit, "rear-bottom-24");
        let occupied = End::new(unit, "rear-top-22");
        let doc = &state.project.as_ref().unwrap().document;
        assert!(doc.attached(&a).is_none() && doc.attached(&b).is_none());
        let count = doc.cables.len();
        state.patch_ports(a.clone(), occupied.clone());
        assert_eq!(state.project.as_ref().unwrap().document.cables.len(), count);
        state.patch_ports(a.clone(), b.clone());
        let doc = &state.project.as_ref().unwrap().document;
        let id = doc.attached(&a).unwrap();
        let cable = doc.cables[&id].clone();
        assert_eq!(doc.attached(&b), Some(id));
        assert_eq!(doc.cables.len(), count + 1);
        state.step_edit(false);
        assert!(state
            .project
            .as_ref()
            .unwrap()
            .document
            .attached(&a)
            .is_none());
        state.step_edit(true);
        assert_eq!(state.project.as_ref().unwrap().document.cables[&id], cable);
        let copy = PathBuf::from(format!(
            "/tmp/opencode/wb-create-cable-test-{}.wirebay.json",
            std::process::id()
        ));
        assert!(!copy.exists());
        state.project.as_ref().unwrap().save(&copy, false).unwrap();
        assert_eq!(Project::load(&copy).unwrap().document.cables[&id], cable);
        std::fs::remove_file(copy).unwrap();
    }

    #[test]
    fn disconnect_on_studio_background_restores_cable_and_routes_on_undo() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/wirebay-lab-base.wirebay.json");
        let project = Project::load(&fixture).unwrap();
        let mut state = State::new(800, 600, Some(project), None).unwrap();
        let unit = state.unit.unwrap();
        let from = End::new(unit, "rear-top-22");
        let id = state
            .project
            .as_ref()
            .unwrap()
            .document
            .attached(&from)
            .unwrap();
        let original = state.project.as_ref().unwrap().document.cables[&id].clone();
        let route = RouteDrawing::default();
        // A saved route is document presentation data belonging to the cable.
        state
            .project
            .as_mut()
            .unwrap()
            .layout
            .routes
            .insert((id, false), route.clone());
        assert!(studio::empty_canvas(
            state.project.as_ref().unwrap(),
            state.cam,
            (state.cam.viewport.x + 3, state.cam.viewport.y + 3)
        ));
        state.disconnect(from.clone());
        assert!(state
            .project
            .as_ref()
            .unwrap()
            .document
            .attached(&from)
            .is_none());
        assert!(!state
            .project
            .as_ref()
            .unwrap()
            .layout
            .routes
            .contains_key(&(id, false)));
        state.step_edit(false);
        let project = state.project.as_ref().unwrap();
        assert_eq!(project.document.cables[&id], original);
        assert_eq!(project.layout.routes[&(id, false)], route);
        state.step_edit(true);
        let project = state.project.as_ref().unwrap();
        assert!(!project.document.cables.contains_key(&id));
        assert!(!project.layout.routes.contains_key(&(id, false)));
        let copy = PathBuf::from(format!(
            "/tmp/opencode/wb-disconnect-test-{}.wirebay.json",
            std::process::id()
        ));
        assert!(!copy.exists());
        project.save(&copy, false).unwrap();
        assert!(!Project::load(&copy)
            .unwrap()
            .document
            .cables
            .contains_key(&id));
        std::fs::remove_file(copy).unwrap();
    }
}
