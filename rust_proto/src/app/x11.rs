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
    settings: &super::settings::Settings,
    palette: &scene::Palette,
    atlas: &atlas::Atlas,
    transfer: &mut Vec<u8>,
    masks: [u32; 3],
    byte_order: ImageOrder,
) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    if state.matrix.is_some() {
        state.draw_matrix(frame, palette);
    } else if state.overview {
        state.draw_canvas(frame, palette, atlas);
    } else {
        scene::draw_world(
            frame,
            state.cam,
            palette,
            atlas,
            &state.bay,
            state.selected,
            state.project.as_ref(),
        );
        if let (Some(project), Some(unit), Some(signal)) =
            (&state.project, state.unit, &state.signal.result)
        {
            studio::draw_bay_signal(
                frame,
                state.cam,
                palette,
                &project.document,
                unit,
                &state.bay,
                patchbay::Geometry::detail(state.bay.pairs.len()),
                signal,
            );
        }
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
        state.split_visible().then_some(state.split.axis),
        state.matrix.is_some(),
        state.signal_status().as_deref(),
        state.inventory.is_some(),
    );
    if let Some(menu) = &state.context {
        menu.draw(frame, palette);
    }
    state.draw_editor(frame, palette, atlas);
    settings.draw(frame, palette);
    state.draw_inventory(frame, palette);
    state.draw_file_dialog(frame, palette);
    state.draw_library(frame, palette);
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
    let base = wirebay::paths::project_root().ok_or("missing portable project root")?;
    let (mut settings, mut palette, preference_error) =
        super::settings::Settings::load(base.join("config"));
    let overrides = [
        argument("--theme").map(PathBuf::from),
        argument("--cables").map(PathBuf::from),
    ];
    if overrides.iter().any(Option::is_some) {
        palette = settings.override_palette(overrides)?;
    }
    let atlas_dir = argument("--gfx")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("gfx/wirebay"));
    let mut atlas = atlas::Atlas::load(&atlas_dir)?;
    let copy = argument("--save-as").map(PathBuf::from);
    let mut state = State::new(width, height, None, None)?;
    if let Some(path) = argument("--open") {
        state.open_at_start(std::path::Path::new(&path), (width, height), copy)?;
    } else if copy.is_some() {
        return Err("--save-as requires --open".into());
    }
    if let Some(error) = preference_error {
        state.status = format!("PREFERENCES: {error}");
    }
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
                | EventMask::LEAVE_WINDOW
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
    let mut pointer = super::pointer::Pointer::default();
    let mut dirty = true;
    'running: loop {
        let mut event = c.wait_for_event()?;
        loop {
            let size = (frame.width, frame.height);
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
                    let point = (e.event_x.into(), e.event_y.into());
                    dirty |= state.file_press(point, e.detail, size, &palette)
                        || state.library_press(point, e.detail, size)
                        || state.editor_press(e, size)
                        || (!pointer.active()
                            && state.inventory.is_none()
                            && settings.press(point, e.detail, size, &mut palette))
                        || (!pointer.active()
                            && !settings.is_open()
                            && state.inventory_press(point, e.detail, size))
                        || (!pointer.active()
                            && e.detail == 1
                            && scene::SIGNAL_TAB.contains(point)
                            && {
                                state.context = None;
                                state.toggle_signal_view();
                                true
                            })
                        || state.matrix_press(e, size)
                        || pointer.press(&mut state, e, &frame);
                }
                Event::ButtonRelease(e) => {
                    if state.editor.is_some() {
                        if e.detail == 2 {
                            dirty |= state.editor_pointer(None);
                        }
                    } else if !settings.is_open() && state.inventory.is_none() {
                        dirty |= pointer.release(&mut state, e);
                    }
                }
                Event::MotionNotify(e)
                    if !state.files.is_modal()
                        && state.library.is_none()
                        && state.inventory.is_none()
                        && !settings.is_open() =>
                {
                    if state.editor.is_some() {
                        dirty |= state.editor_pointer(Some((e.event_x.into(), e.event_y.into())));
                    } else if state.matrix.is_some() {
                        dirty |= state.matrix_hover((e.event_x.into(), e.event_y.into()), size);
                    } else {
                        dirty |= pointer.motion(&mut state, e, &frame);
                    }
                }
                Event::LeaveNotify(_) => dirty |= state.matrix_hover((-1, -1), size),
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
                    let ctrl = e.state.contains(KeyButMask::CONTROL);
                    match sym {
                        _ if state.file_key(sym, ctrl, size, &palette) => dirty = true,
                        _ if state.library_key(sym, ctrl, size) => dirty = true,
                        _ if state.editor_key(sym, ctrl) => dirty = true,
                        _ if settings.key(sym) => dirty = true,
                        _ if state.inventory_key(sym, ctrl, size) => dirty = true,
                        _ if state.matrix_key(sym, ctrl, size) => dirty = true,
                        0xff1b if pointer.active() => {
                            pointer.cancel(&mut state, &frame);
                            dirty = true;
                        }
                        _ if pointer.active() => {}
                        0xff1b if state.context.take().is_some() => dirty = true,
                        0xff1b if state.wiring.clear() => {
                            state.selected_port = None;
                            state.status = "PORT SELECTION CLEARED".into();
                            dirty = true;
                        }
                        0xff0d if !state.wiring.sources.is_empty() => {
                            state.commit_range();
                            dirty = true;
                        }
                        0x67 | 0x47 if !state.wiring.sources.is_empty() => {
                            state.toggle_range_policy();
                            dirty = true;
                        }
                        0x6d | 0x4d if e.state.contains(KeyButMask::CONTROL) => {
                            state.edit_assembly(e.state.contains(KeyButMask::SHIFT));
                            dirty = true;
                        }
                        0x7a | 0x5a if e.state.contains(KeyButMask::CONTROL) => {
                            state.step_edit(e.state.contains(KeyButMask::SHIFT));
                            dirty = true;
                        }
                        0x79 | 0x59 if e.state.contains(KeyButMask::CONTROL) => {
                            state.step_edit(true);
                            dirty = true;
                        }
                        0x6e | 0x4e if ctrl => {
                            state.new_document(size);
                            dirty = true;
                        }
                        0xff63 => {
                            state.open_library();
                            dirty = true;
                        }
                        0x6f | 0x4f if ctrl => {
                            state.file_dialog(false);
                            dirty = true;
                        }
                        0x53 if ctrl && state.project.is_some() => {
                            state.file_dialog(true);
                            dirty = true;
                        }
                        0x73 if ctrl => {
                            state.save_document(size);
                            dirty = true;
                        }
                        0xffff => {
                            state.delete_modules();
                            dirty = true;
                        }
                        0x46 if e.state.contains(KeyButMask::SHIFT) => {
                            state.toggle_fold();
                            dirty = true;
                        }
                        0x31 => {
                            let view = state.cam.viewport;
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
                        0x71 | 0x51 | 0xff1b => {
                            state.quit_document(size);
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
                    if pointer.active() {
                        pointer.cancel(&mut state, &frame);
                    }
                    state.quit_document(size);
                    dirty = true;
                }
                _ => {}
            }
            if state.files.quit {
                break 'running;
            }
            if let Some(next) = c.poll_for_event()? {
                event = next;
            } else {
                break;
            }
        }
        if dirty {
            pointer.flush(&mut state);
            state.refresh_signal();
            draw(
                &c,
                win,
                gc,
                &mut frame,
                &state,
                &settings,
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
