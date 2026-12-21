use crate::{canvas::Canvas, draw::Point};
use std::error::Error;
use x11rb::{
    COPY_DEPTH_FROM_PARENT,
    connection::Connection,
    protocol::{Event, xproto::*},
    wrapper::ConnectionExt as _,
};

pub fn run() -> Result<(), Box<dyn Error>> {
    let (conn, screen_index) = x11rb::connect(None)?;
    let setup = conn.setup();
    let screen = &setup.roots[screen_index];
    let depth = screen.root_depth;
    let root_visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|visual| visual.visual_id == screen.root_visual);
    // The software buffer is packed BGRX, the native format on the target X11.
    if setup.image_byte_order != ImageOrder::LSB_FIRST
        || !setup
            .pixmap_formats
            .iter()
            .any(|f| f.depth == depth && f.bits_per_pixel == 32 && f.scanline_pad == 32)
        || !root_visual.is_some_and(|v| {
            v.class == VisualClass::TRUE_COLOR
                && (v.red_mask, v.green_mask, v.blue_mask) == (0xff0000, 0x00ff00, 0x0000ff)
        })
    {
        return Err("Wirebay DEV3 requires a BGRX TrueColor X11 display".into());
    }

    let (width, height) = (
        screen.width_in_pixels.min(1024),
        screen.height_in_pixels.min(600),
    );
    let window = conn.generate_id()?;
    let gc = conn.generate_id()?;
    let protocols = conn.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
    let delete = conn.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        window,
        screen.root,
        0,
        0,
        width,
        height,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &CreateWindowAux::new()
            .background_pixel(screen.black_pixel)
            .event_mask(
                EventMask::EXPOSURE
                    | EventMask::STRUCTURE_NOTIFY
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE
                    | EventMask::KEY_PRESS
                    | EventMask::FOCUS_CHANGE
                    | EventMask::POINTER_MOTION
                    | EventMask::LEAVE_WINDOW
                    | EventMask::ENTER_WINDOW,
            ),
    )?
    .check()?;
    conn.create_gc(gc, window, &CreateGCAux::new())?.check()?;
    conn.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Wirebay DEV3",
    )?;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        protocols,
        AtomEnum::ATOM,
        &[delete],
    )?;
    conn.map_window(window)?.check()?;
    let keyboard = conn
        .get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)?
        .reply()?;

    let mut canvas = Canvas::new(width.into(), height.into());
    if let Some(path) = std::env::args_os().nth(1) {
        canvas.open(std::path::Path::new(&path))?;
    }
    let mut pointer: Option<Point> = None;
    let mut drag: Option<(u8, usize, Point)> = None;
    let mut last_click: Option<(u32, Point)> = None;
    loop {
        let mut event = conn.wait_for_event()?;
        let mut dirty = false;
        // Coalesce bursts while still presenting frames during continuous motion.
        for i in 0..64 {
            match event {
                Event::Expose(_) => dirty = true,
                Event::ConfigureNotify(e) => {
                    if canvas.resize(e.width.into(), e.height.into()) {
                        canvas.point_at(pointer.filter(|_| drag.is_none()));
                        dirty = true;
                    }
                }
                Event::ButtonPress(e) => {
                    let point = (i32::from(e.event_x), i32::from(e.event_y));
                    pointer = Some(point);
                    let previous = last_click.take();
                    if drag.is_none() && !canvas.dragging() {
                        let double = e.detail == 1
                            && previous.is_some_and(|(time, (x, y))| {
                                e.time.wrapping_sub(time) <= 350
                                    && point.0.abs_diff(x) <= 4
                                    && point.1.abs_diff(y) <= 4
                            });
                        if e.detail == 1 && !double {
                            last_click = Some((e.time, point));
                        }
                        match e.detail {
                            1 if double && canvas.rename_row(point, true) => dirty = true,
                            1 if canvas
                                .press_with(point, e.state.contains(KeyButMask::CONTROL)) =>
                            {
                                dirty = true
                            }
                            1 | 2 => {
                                if let Some(pane) = canvas.pane_at(point) {
                                    drag = Some((e.detail, pane, point));
                                    dirty |= canvas.point_at(None);
                                    dirty |= e.detail == 1;
                                }
                            }
                            3 => {
                                dirty |=
                                    canvas.local_view(point, e.state.contains(KeyButMask::SHIFT))
                            }
                            4 | 5 => dirty |= canvas.zoom(point, e.detail == 4),
                            _ => {}
                        }
                    }
                }
                Event::ButtonRelease(e) => {
                    let point = (i32::from(e.event_x), i32::from(e.event_y));
                    if e.detail == 1 && canvas.dragging() {
                        pointer = Some(point);
                        canvas.release(point);
                        dirty = true;
                    } else if let Some((button, pane, last)) = drag
                        && button == e.detail
                    {
                        dirty |= canvas.pan(pane, (point.0 - last.0, point.1 - last.1));
                        drag = None;
                        pointer = Some(point);
                        dirty |=
                            canvas.point_at(pointer.filter(|&p| canvas.pane_at(p) == Some(pane)));
                    }
                }
                Event::KeyPress(e) => {
                    last_click = None;
                    let stride = usize::from(keyboard.keysyms_per_keycode);
                    let index = usize::from(e.detail.saturating_sub(setup.min_keycode)) * stride;
                    if let Some(&base) = keyboard.keysyms.get(index) {
                        let shift = e.state.contains(KeyButMask::SHIFT);
                        let upper = if stride > 1 {
                            keyboard.keysyms[index + 1]
                        } else {
                            0
                        };
                        if e.state.contains(KeyButMask::CONTROL) {
                            if drag.is_none() && matches!(base, 0x7a | 0x79) {
                                dirty |= canvas.history(shift || base == 0x79, pointer);
                            } else if drag.is_none() && base == 0x6d {
                                dirty |= canvas.command(if shift { 0x4d } else { 0x6d });
                            }
                        } else {
                            dirty |= canvas.key(if shift && upper != 0 { upper } else { base });
                        }
                    }
                }
                Event::FocusOut(_) => {
                    last_click = None;
                    drag = None;
                    dirty |= canvas.key(0xff1b);
                }
                Event::MotionNotify(e) => {
                    let point = (i32::from(e.event_x), i32::from(e.event_y));
                    pointer = Some(point);
                    if let Some((_, pane, last)) = &mut drag {
                        dirty |= canvas.pan(*pane, (point.0 - last.0, point.1 - last.1));
                        *last = point;
                    } else {
                        dirty |= canvas.point_at(pointer);
                    }
                }
                Event::EnterNotify(e) if drag.is_none() => {
                    pointer = Some((e.event_x.into(), e.event_y.into()));
                    dirty |= canvas.point_at(pointer);
                }
                Event::LeaveNotify(_) => {
                    pointer = None;
                    dirty |= canvas.point_at(None);
                }
                Event::ClientMessage(e)
                    if e.type_ == protocols && e.data.as_data32()[0] == delete =>
                {
                    return Ok(());
                }
                Event::DestroyNotify(e) if e.window == window => return Ok(()),
                Event::Error(e) => return Err(format!("X11: {e:?}").into()),
                _ => {}
            }
            if i == 63 {
                break;
            }
            let Some(next) = conn.poll_for_event()? else {
                break;
            };
            event = next;
        }

        if dirty {
            let frame = canvas.render();
            let width = frame.width;
            // Stay below the ordinary PutImage request limit, with no transfer copy.
            let budget = (usize::from(setup.maximum_request_length) * 4 - 24).min(100_000);
            let rows = budget / (width * 4);
            if rows == 0 {
                return Err("Window exceeds the X11 image request limit".into());
            }
            for (i, stripe) in frame.pixels.chunks(width * rows).enumerate() {
                conn.put_image(
                    ImageFormat::Z_PIXMAP,
                    window,
                    gc,
                    width as u16,
                    (stripe.len() / width) as u16,
                    0,
                    (i * rows) as i16,
                    0,
                    depth,
                    stripe.as_flattened(),
                )?;
            }
            conn.flush()?;
        }
    }
}
