use super::*;

fn argument(name: &str) -> Option<String> {
    let args: Vec<_> = std::env::args().collect();
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].clone())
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
                state.bay.side,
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

pub(super) fn run() -> Result<(), Box<dyn Error>> {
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
        Rack(u32, (i32, i32)),
        Unit(UnitId, (i32, i32)),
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
                Event::ButtonPress(e) => {
                    match e.detail {
                        1 => {
                            let point = (e.event_x.into(), e.event_y.into());
                            if point.0 >= state.sidebar - 3
                                && point.0 <= state.sidebar + 2
                                && point.1 >= scene::HEADER
                                && point.1 < frame.height - scene::STATUS
                                && state.sidebar != scene::COLLAPSED
                            {
                                drag = Some(Drag::Sidebar);
                            } else if let Some(end) =
                                state.project.as_ref().filter(|_| state.overview).and_then(
                                    |project| {
                                        studio::port_hit(project, state.cam, point, state.bay.side)
                                    },
                                )
                            {
                                state.click(point, frame.width, frame.height);
                                state.cable_drag = Some((end, point));
                                drag = Some(Drag::Cable);
                                dirty = true;
                            } else if state.overview
                                && state
                                    .project
                                    .as_ref()
                                    .and_then(|project| {
                                        studio::bay_hit(project, state.cam, point, state.bay.side)
                                    })
                                    .is_some_and(|(_, _, row)| row == "MODE")
                            {
                                dirty = state.click(point, frame.width, frame.height);
                            } else if let Some(id) =
                                state.project.as_ref().filter(|_| state.overview).and_then(
                                    |project| studio::rack_header(project, state.cam, point),
                                )
                            {
                                drag = Some(Drag::Rack(id, point));
                                state.status = "DRAG RACK / ESC CANCEL".into();
                                dirty = true;
                            } else if let Some(id) = state
                                .project
                                .as_ref()
                                .filter(|_| state.overview)
                                .and_then(|project| studio::hit(project, state.cam, point))
                            {
                                drag = Some(Drag::Unit(id, point));
                                state.status = "DRAG MODULE / ESC CANCEL".into();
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
                    }
                }
                Event::ButtonRelease(e) if e.detail == 1 || e.detail == 2 => {
                    if matches!(drag, Some(Drag::Cable)) {
                        if let Some((from, _)) = state.cable_drag.take() {
                            let point = (e.event_x.into(), e.event_y.into());
                            let target = state.project.as_ref().and_then(|p| {
                                studio::port_hit(p, state.cam, point, state.bay.side)
                            });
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
                    let point: (i32, i32) = (e.event_x.into(), e.event_y.into());
                    match drag {
                        Some(Drag::Rack(_, start)) | Some(Drag::Unit(_, start))
                            if (point.0 - start.0).abs() + (point.1 - start.1).abs() <= 4 =>
                        {
                            if matches!(drag, Some(Drag::Unit(..))) {
                                dirty |= state.click(point, frame.width, frame.height);
                            }
                        }
                        Some(Drag::Rack(id, start)) => {
                            state.move_rack(id, start, point);
                            dirty = true;
                        }
                        Some(Drag::Unit(id, start)) => {
                            state.move_unit(id, start, point);
                            dirty = true;
                        }
                        _ => {}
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
                    Some(Drag::Rack(..) | Drag::Unit(..)) => {}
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
                        0x46 if e.state.contains(KeyButMask::SHIFT) => {
                            state.toggle_fold();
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
                        0xff1b if matches!(drag, Some(Drag::Rack(..) | Drag::Unit(..))) => {
                            state.status = "MOVE CANCELLED / ESC".into();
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
