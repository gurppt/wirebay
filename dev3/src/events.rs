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

    let mut canvas = Canvas::new(width.into(), height.into());
    let mut pointer: Option<Point> = None;
    let mut drag: Option<(u8, Point)> = None;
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
                    let point = (e.event_x.into(), e.event_y.into());
                    pointer = Some(point);
                    if drag.is_none() {
                        match e.detail {
                            1 | 2 if canvas.viewport().contains(point) => {
                                drag = Some((e.detail, point));
                                dirty |= canvas.point_at(None);
                            }
                            1 => dirty |= canvas.select(point),
                            4 | 5 => dirty |= canvas.zoom(point, e.detail == 4),
                            _ => {}
                        }
                    }
                }
                Event::ButtonRelease(e) => {
                    if let Some((button, last)) = drag
                        && button == e.detail
                    {
                        let point = (i32::from(e.event_x), i32::from(e.event_y));
                        dirty |= canvas.pan((point.0 - last.0, point.1 - last.1));
                        drag = None;
                        pointer = Some(point);
                        dirty |= canvas.point_at(pointer);
                    }
                }
                Event::MotionNotify(e) => {
                    let point = (i32::from(e.event_x), i32::from(e.event_y));
                    pointer = Some(point);
                    if let Some((_, last)) = &mut drag {
                        dirty |= canvas.pan((point.0 - last.0, point.1 - last.1));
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
