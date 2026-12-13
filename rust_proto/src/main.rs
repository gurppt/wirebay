mod atlas;
mod font;
mod paint;
mod scene;

use paint::{Camera, Frame, Rect};
use std::{error::Error, time::Instant};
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

#[allow(clippy::too_many_arguments)] // X11 drawable and pixel format are explicit at the upload boundary.
fn draw(
    c: &RustConnection,
    win: Window,
    gc: Gcontext,
    frame: &mut Frame,
    cam: Camera,
    palette: &scene::Palette,
    atlas: &atlas::Atlas,
    transfer: &mut Vec<u8>,
    masks: [u32; 3],
    byte_order: ImageOrder,
) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    scene::draw_world(frame, cam, palette, atlas);
    scene::draw_ui(frame, palette, atlas, cam.zoom);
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
    let atlas = atlas::Atlas::new()?;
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
        b"Wirebay Graphic Prototype - P0",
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
    let viewport = |w: i32, h: i32| Rect {
        x: 181,
        y: 82,
        w: (w - 181).max(1),
        h: (h - 110).max(1),
    };
    let mut cam = Camera {
        x: 0.0,
        y: 0.0,
        zoom: ((width - 181) as f64 / 850.0)
            .min((height - 110) as f64 / 485.0)
            .min(1.0),
        viewport: viewport(width, height),
    };
    let initial = cam;
    let mut drag: Option<(i32, i32)> = None;
    let mut dirty = true;
    'running: loop {
        let mut event = c.wait_for_event()?;
        loop {
            match event {
                Event::Expose(_) => dirty = true,
                Event::ConfigureNotify(e) => {
                    if e.width as i32 != frame.width || e.height as i32 != frame.height {
                        frame = Frame::new(e.width as i32, e.height as i32);
                        cam.viewport = viewport(frame.width, frame.height);
                        dirty = true;
                    }
                }
                Event::ButtonPress(e) => match e.detail {
                    1 | 2
                        if e.event_x as i32 >= cam.viewport.x
                            && e.event_y as i32 >= cam.viewport.y
                            && (e.event_y as i32) < frame.height - 28 =>
                    {
                        drag = Some((e.event_x.into(), e.event_y.into()))
                    }
                    4 | 5
                        if e.event_x as i32 >= cam.viewport.x
                            && e.event_y as i32 >= cam.viewport.y
                            && (e.event_y as i32) < frame.height - 28 =>
                    {
                        cam.anchor_zoom(
                            (e.event_x.into(), e.event_y.into()),
                            if e.detail == 4 { 1.25 } else { 0.8 },
                        );
                        dirty = true;
                    }
                    _ => {}
                },
                Event::ButtonRelease(e) if e.detail == 1 || e.detail == 2 => drag = None,
                Event::MotionNotify(e) => {
                    if let Some((x, y)) = drag {
                        cam.x -= (f64::from(e.event_x) - f64::from(x)) / cam.zoom;
                        cam.y -= (f64::from(e.event_y) - f64::from(y)) / cam.zoom;
                        drag = Some((e.event_x.into(), e.event_y.into()));
                        dirty = true;
                    }
                }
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
                            cam = initial;
                            cam.viewport = viewport(frame.width, frame.height);
                            dirty = true;
                        }
                        0x71 | 0x51 | 0xff1b => break 'running,
                        0x2b | 0x3d => {
                            let center = (
                                cam.viewport.x + cam.viewport.w / 2,
                                cam.viewport.y + cam.viewport.h / 2,
                            );
                            cam.anchor_zoom(center, 1.25);
                            dirty = true;
                        }
                        0x2d => {
                            let center = (
                                cam.viewport.x + cam.viewport.w / 2,
                                cam.viewport.y + cam.viewport.h / 2,
                            );
                            cam.anchor_zoom(center, 0.8);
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
                cam,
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
