mod app;
mod cable_props;
mod catalog;
mod document;
mod editing;
mod editor;
mod editor_ports;
mod instance;
mod layout;
mod library;
mod mackie;
mod relations;
mod render;
mod selection;

use app::App;
use layout::p;
use render::{Result, Surface};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

fn keys(c: &RustConnection) -> Result<GetKeyboardMappingReply> {
    let setup = c.setup();
    Ok(
        c.get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)?
            .reply()?,
    )
}
fn main() -> Result<()> {
    let started = std::time::Instant::now();
    let bench = std::env::args().any(|a| a == "--bench-view");
    let (c, screen_no) = x11rb::connect(None)?;
    let screen = &c.setup().roots[screen_no];
    let w = screen.width_in_pixels.saturating_sub(24).clamp(320, 1000);
    let h = screen.height_in_pixels.saturating_sub(68).clamp(280, 532);
    let win = c.generate_id()?;
    let events = EventMask::EXPOSURE
        | EventMask::STRUCTURE_NOTIFY
        | EventMask::KEY_PRESS
        | EventMask::BUTTON_PRESS
        | EventMask::BUTTON_RELEASE
        | EventMask::POINTER_MOTION
        | EventMask::LEAVE_WINDOW;
    c.create_window(
        screen.root_depth,
        win,
        screen.root,
        0,
        0,
        w,
        h,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(events),
    )?
    .check()?;
    let protocols = c.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
    let close = c.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
    c.change_property32(PropMode::REPLACE, win, protocols, AtomEnum::ATOM, &[close])?;
    c.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_NAME,
        AtomEnum::STRING,
        b"Wirebay - Atelier de cablage",
    )?;
    c.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"wirebay\0Wirebay\0",
    )?;
    let mut keyboard = keys(&c)?;
    let mut app = if std::env::args().any(|a| a == "--dense-console") {
        App::with_document(w.into(), h.into(), document::Document::dense_console())
    } else if std::env::args().any(|a| a == "--studio") {
        App::with_document(w.into(), h.into(), document::Document::studio())
    } else {
        App::new(w.into(), h.into())
    };
    let mut surface = Surface::new(&c, win, screen, w, h)?;
    c.map_window(win)?;
    c.flush()?;
    if bench {
        surface.draw(&app)?;
        c.get_input_focus()?.reply()?;
        println!(
            "entry to first synced draw: {:.3} ms",
            started.elapsed().as_secs_f64() * 1000.
        );
        for mode in ["rear", "rear-focus", "front", "split"] {
            match mode {
                "rear-focus" => app.focus("CR1604"),
                "front" => app.press(1, p(265., 44.), false, false),
                "split" => app.press(1, p(350., 44.), false, false),
                _ => (),
            }
            let start = std::time::Instant::now();
            for n in 0..120 {
                let camera = if matches!(mode, "front" | "split") {
                    &mut app.front_camera
                } else {
                    &mut app.camera
                };
                camera.origin.x += if n % 2 == 0 { 8. } else { -8. };
                surface.draw(&app)?;
                c.get_input_focus()?.reply()?;
            }
            println!(
                "view={mode} 120 pans incl. X11 sync: {:.3} ms/frame",
                start.elapsed().as_secs_f64() * 1000. / 120.
            );
        }
        app.press(1, p(175., 44.), false, false);
        app.overview();
        let start = std::time::Instant::now();
        for n in 0..120 {
            let block = app.layout.blocks.get_mut(&"CR1604".into()).unwrap();
            block.pos.x += if n % 2 == 0 { 8. } else { -8. };
            surface.draw(&app)?;
            c.get_input_focus()?.reply()?;
        }
        println!(
            "global module drag incl. X11 sync: {:.3} ms/frame",
            start.elapsed().as_secs_f64() * 1000. / 120.
        );
        return Ok(());
    }
    let mut pressed_button = None;
    loop {
        let mut event = Some(c.wait_for_event()?);
        let mut dirty = false;
        let mut last_motion = None;
        while let Some(e) = event {
            if let Event::MotionNotify(m) = e {
                last_motion = Some(p(m.event_x.into(), m.event_y.into()));
                event = c.poll_for_event()?;
                continue;
            }
            if let Some(pos) = last_motion.take() {
                dirty |= app.motion(pos);
            }
            match e {
                Event::Expose(_) => dirty = true,
                Event::ConfigureNotify(e) => {
                    app.resize(e.width.into(), e.height.into());
                    dirty = true;
                }
                Event::ButtonPress(e) if pressed_button.is_none() => {
                    if e.detail <= 3 {
                        pressed_button = Some(e.detail);
                    }
                    app.press(
                        e.detail,
                        p(e.event_x.into(), e.event_y.into()),
                        e.state.contains(KeyButMask::SHIFT),
                        e.state.contains(KeyButMask::CONTROL),
                    );
                    dirty = true;
                }
                Event::ButtonRelease(e) => {
                    if pressed_button == Some(e.detail) {
                        pressed_button = None;
                        app.motion(p(e.event_x.into(), e.event_y.into()));
                        app.release();
                        dirty = true;
                    }
                }
                Event::LeaveNotify(_) => dirty |= app.clear_hover(),
                Event::MappingNotify(_) => keyboard = keys(&c)?,
                Event::KeyPress(e) => {
                    let ix = usize::from(e.detail - c.setup().min_keycode)
                        * usize::from(keyboard.keysyms_per_keycode);
                    let base = keyboard.keysyms[ix];
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    let upper = if keyboard.keysyms_per_keycode > 1 {
                        keyboard.keysyms[ix + 1]
                    } else {
                        0
                    };
                    let sym = if shift && upper != 0 { upper } else { base };
                    if app.cable_props.is_some() {
                        app.cable_props_key(sym, e.state.contains(KeyButMask::CONTROL));
                    } else if app.catalog.is_some() {
                        app.catalog_key(sym);
                    } else if app.editor.is_some() {
                        app.editor_key(sym, e.state.contains(KeyButMask::CONTROL));
                    } else {
                        let menu_key = if sym == 0xff1b
                            && (app.menu.is_some() || app.context_menu.is_some())
                        {
                            app.menu = None;
                            app.context_menu = None;
                            true
                        } else if matches!(base, 0x6d | 0x4d) && e.state.contains(KeyButMask::MOD1)
                        {
                            app.toggle_menu(crate::app::Menu::Module);
                            true
                        } else {
                            false
                        };
                        if !menu_key {
                            match base {
                                k if app.drag.is_some() && k != 0xff1b => (),
                                k @ 0x31..=0x34 => app.paint((k - 0x31) as usize),
                                0x67 => app.range_policy(),
                                0xff0d => app.commit_range(),
                                0x7a if e.state.contains(KeyButMask::CONTROL) => {
                                    app.undo(e.state.contains(KeyButMask::SHIFT))
                                }
                                0xffbf => app.open_editor(),
                                0xffc0 => app.open_cable_props(),
                                0xff1b => app.cancel(),
                                0xffff | 0xff08 => app.delete(),
                                0xff50 | 0x66 => app.overview(),
                                0x72 => app.rotate(),
                                0x63 => app.cycle_module_color(),
                                0x79 => app.toggle_insert_y(),
                                _ => {
                                    if (0x31..=0x34).contains(&sym) {
                                        app.paint((sym - 0x31) as usize)
                                    }
                                }
                            }
                        }
                    }
                    dirty = true;
                }
                Event::ClientMessage(e)
                    if e.type_ == protocols && e.data.as_data32()[0] == close =>
                {
                    return Ok(())
                }
                Event::DestroyNotify(_) => return Ok(()),
                Event::Error(e) => return Err(format!("X11: {e:?}").into()),
                _ => (),
            }
            event = c.poll_for_event()?;
        }
        if let Some(pos) = last_motion {
            dirty |= app.motion(pos);
        }
        if dirty {
            surface.draw(&app)?;
        }
    }
}
