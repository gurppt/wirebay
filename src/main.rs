mod app;
mod cable_props;
mod catalog;
mod commands;
mod editing;
mod editor;
mod editor_ports;
mod layout;
mod library;
mod relations;
mod render;
mod selection;

use app::App;
use commands::{Chord, ALT, CTRL, SHIFT, SUPER};
use layout::p;
use render::{Result, Surface};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use wirebay::{document, instance};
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

#[cfg(unix)]
fn wait_for_frame(c: &RustConnection, deadline: Instant) -> Result<Option<Event>> {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    if let Some(event) = c.poll_for_event()? {
        return Ok(Some(event));
    }
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Ok(None);
    }
    let timeout = Timespec {
        tv_sec: remaining.as_secs() as i64,
        tv_nsec: remaining.subsec_nanos().into(),
    };
    match poll(
        &mut [PollFd::new(c.stream(), PollFlags::IN)],
        Some(&timeout),
    ) {
        Ok(0) | Err(rustix::io::Errno::INTR) => Ok(None),
        Ok(_) => Ok(c.poll_for_event()?),
        Err(error) => Err(error.into()),
    }
}

#[cfg(not(unix))]
fn wait_for_frame(c: &RustConnection, _: Instant) -> Result<Option<Event>> {
    Ok(Some(c.wait_for_event()?))
}

#[derive(Default)]
struct Pointer {
    down: Option<u8>,
}

impl Pointer {
    fn press(&mut self, button: u8, state: KeyButMask, app: &mut App) -> bool {
        if let Some(down) = self.down {
            let masks = [
                KeyButMask::BUTTON1,
                KeyButMask::BUTTON2,
                KeyButMask::BUTTON3,
            ];
            if state.contains(masks[usize::from(down - 1)]) {
                return false;
            }
            self.cancel(app, "missing release");
        }
        if (1..=3).contains(&button) {
            self.down = Some(button);
        }
        true
    }

    fn release(&mut self, button: u8) -> bool {
        if self.down != Some(button) {
            return false;
        }
        self.down = None;
        true
    }

    fn cancel(&mut self, app: &mut App, reason: &str) {
        let had_button = self.down.take().is_some();
        #[cfg(debug_assertions)]
        if had_button {
            trace_input(reason);
        }
        #[cfg(not(debug_assertions))]
        let _ = (had_button, reason);
        app.abort_pointer_gesture();
    }
}

#[cfg(debug_assertions)]
fn trace_input(event: &str) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static REMAINING: AtomicUsize = AtomicUsize::new(64);
    if std::env::var_os("WIREBAY_TRACE_INPUT").is_some()
        && REMAINING
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_ok()
    {
        eprintln!("wirebay input: {event}");
    }
}

fn main() -> Result<()> {
    let started = std::time::Instant::now();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let bench = args.iter().any(|arg| arg == "--bench-view");
    let opened = if let Some(index) = args.iter().position(|arg| arg == "--open") {
        let path = PathBuf::from(args.get(index + 1).ok_or("Usage : --open CHEMIN")?);
        let project = document::project::Project::load(&path)
            .map_err(|error| format!("{} / {error}", path.display()))?;
        Some((std::fs::canonicalize(&path).unwrap_or(path), project))
    } else {
        None
    };
    let (c, screen_no) = x11rb::connect(None)?;
    let screen = &c.setup().roots[screen_no];
    let (w, h) = if bench {
        (
            screen.width_in_pixels.clamp(320, 1024),
            screen.height_in_pixels.clamp(280, 600),
        )
    } else {
        (
            screen.width_in_pixels.saturating_sub(24).clamp(320, 1000),
            screen.height_in_pixels.saturating_sub(68).clamp(280, 532),
        )
    };
    let win = c.generate_id()?;
    let events = EventMask::EXPOSURE
        | EventMask::STRUCTURE_NOTIFY
        | EventMask::VISIBILITY_CHANGE
        | EventMask::KEY_PRESS
        | EventMask::KEY_RELEASE
        | EventMask::BUTTON_PRESS
        | EventMask::BUTTON_RELEASE
        | EventMask::POINTER_MOTION
        | EventMask::LEAVE_WINDOW
        | EventMask::FOCUS_CHANGE;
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
    let wm_pid = c.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
    c.change_property32(
        PropMode::REPLACE,
        win,
        wm_pid,
        AtomEnum::CARDINAL,
        &[std::process::id()],
    )?;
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
    let new_project = opened.is_none();
    let mut app = if let Some((path, project)) = opened {
        App::from_project(w.into(), h.into(), path, project)
    } else if args.iter().any(|arg| arg == "--dense-console") {
        App::with_document(w.into(), h.into(), document::Document::dense_console())
    } else if args.iter().any(|arg| arg == "--studio") {
        App::with_document(w.into(), h.into(), document::Document::studio())
    } else if args.iter().any(|arg| arg == "--empty") {
        App::with_document(w.into(), h.into(), document::Document::empty())
    } else {
        App::new(w.into(), h.into())
    };
    if !bench {
        if new_project {
            app.execute(crate::commands::Command::SplitSide);
            app.set_file_baseline();
        }
        app.load_shortcuts();
        app.load_preferences();
    }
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
        let focus = app
            .doc
            .find_alias("CR1604")
            .or_else(|| app.layout.blocks.keys().next().copied());
        app.press(1, p(175., 44.), false, false);
        for mode in [
            "rear",
            "rear-focus",
            "rear-expanded",
            "front",
            "split",
            "matrix",
        ] {
            match mode {
                "rear-focus" => {
                    if let Some(unit) = focus {
                        app.focus(unit);
                    }
                }
                "rear-expanded" => {
                    let largest = app
                        .rear_badges()
                        .into_iter()
                        .max_by_key(|(pair, _)| app.rear_links[pair].len());
                    if let Some((pair, _)) = largest {
                        app.toggle_relation(pair);
                    }
                }
                "matrix" => app.press(1, p(426., 44.), false, false),
                "front" => app.press(1, p(265., 44.), false, false),
                "split" => app.press(1, p(350., 44.), false, false),
                _ => (),
            }
            let start = std::time::Instant::now();
            for n in 0..120 {
                if mode == "matrix" {
                    app.press(if n % 2 == 0 { 5 } else { 4 }, p(480., 245.), false, false);
                } else {
                    let camera = if matches!(mode, "front" | "split") {
                        &mut app.front_camera
                    } else {
                        &mut app.camera
                    };
                    camera.origin.x += if n % 2 == 0 { 8. } else { -8. };
                }
                surface.draw(&app)?;
                c.get_input_focus()?.reply()?;
            }
            println!(
                "view={mode} 120 redraws incl. X11 sync: {:.3} ms/frame",
                start.elapsed().as_secs_f64() * 1000. / 120.
            );
        }
        app.open_relations.clear();
        let Some(unit) = focus else {
            return Ok(());
        };
        app.press(1, p(175., 44.), false, false);
        app.overview();
        let start = std::time::Instant::now();
        for n in 0..120 {
            let block = app.layout.blocks.get_mut(&unit).unwrap();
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
    let mut pointer = Pointer::default();
    let mut visible = true;
    let mut next_frame = Instant::now();
    let mut caret = None;
    let mut focused = true;
    loop {
        let deadline = [
            (visible && (app.animation_visible() || app.ribbon_transition.is_some()))
                .then_some(next_frame),
            app.ribbon_transition.as_ref().map(|t| t.expires),
            app.flash.as_ref().map(|flash| flash.expires),
            caret.filter(|_| cfg!(unix) && focused && visible && app.connect_to.is_some()),
        ]
        .into_iter()
        .flatten()
        .min();
        let mut event = if let Some(deadline) = deadline {
            wait_for_frame(&c, deadline)?
        } else {
            Some(c.wait_for_event()?)
        };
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
                Event::VisibilityNotify(e) => visible = e.state != Visibility::FULLY_OBSCURED,
                Event::FocusIn(_) => {
                    focused = true;
                    dirty = true;
                }
                Event::FocusOut(e)
                    if matches!(e.mode, NotifyMode::NORMAL | NotifyMode::WHILE_GRABBED) =>
                {
                    focused = false;
                    pointer.cancel(&mut app, "focus lost");
                    dirty = true;
                }
                Event::UnmapNotify(_) => {
                    visible = false;
                    pointer.cancel(&mut app, "window unmapped");
                }
                Event::MapNotify(_) => visible = true,
                Event::ConfigureNotify(e) => {
                    app.resize(e.width.into(), e.height.into());
                    dirty = true;
                }
                Event::ButtonPress(e) if pointer.press(e.detail, e.state, &mut app) => {
                    app.press(
                        e.detail,
                        p(e.event_x.into(), e.event_y.into()),
                        e.state.contains(KeyButMask::SHIFT),
                        e.state.contains(KeyButMask::CONTROL),
                    );
                    dirty = true;
                }
                Event::ButtonRelease(e) => {
                    if pointer.release(e.detail) {
                        let at = p(e.event_x.into(), e.event_y.into());
                        if e.detail == 1 {
                            app.release_editor_route(at);
                        }
                        app.motion(at);
                        app.release();
                        dirty = true;
                    }
                }
                Event::LeaveNotify(_) => dirty |= app.clear_hover(),
                Event::MappingNotify(_) => keyboard = keys(&c)?,
                Event::KeyRelease(e) => {
                    event = c.poll_for_event()?;
                    if app.editor.is_none()
                        && app.catalog.is_none()
                        && !app.parc_search
                        && app.frame_name.is_none()
                        && app.studio_edit.is_none()
                        && app.cable_props.is_none()
                        && app.bay_dialog.is_none()
                        && app.connect_to.is_none()
                        && app.paths.rename.is_none()
                        && app.label_editor.is_none()
                        && app
                            .multipair_panel
                            .as_ref()
                            .and_then(|panel| panel.editor.as_ref())
                            .is_none_or(|ed| ed.field.is_none())
                        && app
                            .inventory
                            .as_ref()
                            .is_none_or(|panel| panel.stock.is_none())
                        && app
                            .presets
                            .as_ref()
                            .is_none_or(|panel| panel.name.is_none())
                        && app
                            .files
                            .dialog
                            .as_ref()
                            .is_none_or(|dialog| !dialog.captures_text())
                        && matches!(&event, Some(Event::KeyPress(next)) if next.time == e.time && next.detail == e.detail)
                    {
                        event = c.poll_for_event()?;
                    }
                    continue;
                }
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
                    let keypad_digit = (0xffb0..=0xffb9).contains(&upper);
                    let upper_level = if keypad_digit {
                        e.state.contains(KeyButMask::MOD2) ^ shift
                    } else {
                        shift
                    };
                    let sym = if upper_level && upper != 0 {
                        upper
                    } else {
                        base
                    };
                    let modifiers = (u8::from(shift) * SHIFT)
                        | (u8::from(e.state.contains(KeyButMask::CONTROL)) * CTRL)
                        | (u8::from(e.state.contains(KeyButMask::MOD1)) * ALT)
                        | (u8::from(e.state.contains(KeyButMask::MOD4)) * SUPER);
                    app.dispatch_key(Chord::from_event(base, sym, modifiers), sym);
                    dirty = true;
                }
                Event::ClientMessage(e)
                    if e.type_ == protocols && e.data.as_data32()[0] == close =>
                {
                    app.request_quit();
                    dirty = true;
                }
                Event::DestroyNotify(_) => return Ok(()),
                Event::Error(e) => return Err(format!("X11: {e:?}").into()),
                _ => (),
            }
            if app.files.quit {
                return Ok(());
            }
            event = c.poll_for_event()?;
        }
        if let Some(pos) = last_motion {
            dirty |= app.motion(pos);
        }
        let now = Instant::now();
        let animate_signal = visible && app.animation_visible();
        if visible && (animate_signal || app.ribbon_transition.is_some()) && now >= next_frame {
            if animate_signal {
                app.signal_frame = app.signal_frame.wrapping_add(1);
            }
            next_frame = now + Duration::from_millis(60);
            dirty = true;
        }
        if app
            .ribbon_transition
            .as_ref()
            .is_some_and(|t| t.expires <= now)
        {
            app.ribbon_transition = None;
            dirty |= visible;
        }
        if app.flash.as_ref().is_some_and(|flash| flash.expires <= now) {
            app.flash = None;
            dirty |= visible;
        }
        let wants_caret = app.connect_to.is_some() && focused && visible;
        if dirty {
            surface.draw(&app)?;
            caret = wants_caret.then_some(now + Duration::from_millis(525));
            if wants_caret {
                surface.address_caret(&app, true)?;
            }
        } else if wants_caret && caret.is_some_and(|deadline| deadline <= now) {
            surface.toggle_address_caret(&app)?;
            caret = Some(now + Duration::from_millis(525));
        } else if !wants_caret {
            caret = None;
        }
    }
}

#[test]
fn missed_release_and_focus_loss_keep_rear_canvas_interactive() {
    use crate::{
        app::{Drag, Selection},
        commands::Command,
        document::Document,
    };
    let mut app = App::with_document(1024, 600, Document::empty());
    let bay = app.doc.install_patchbay(4).unwrap();
    app.place_unit(bay);
    app.execute(Command::PathTests);
    let b = crate::app::PathPanel::new(1024, 600).actions[0];
    app.press(1, p(f64::from(b.x + 5), f64::from(b.y + 5)), false, false);
    assert!(app.paths.draft.is_some());
    let pos = p(900., 530.);
    let mut pointer = Pointer::default();
    assert!(pointer.press(1, KeyButMask::default(), &mut app));
    app.press(1, pos, false, false);
    assert!(matches!(app.drag, Some(Drag::Box { .. })));
    assert!(app.paths.draft.is_none());
    assert!(pointer.press(1, KeyButMask::default(), &mut app));
    assert!(app.drag.is_none());
    let center = {
        let b = &app.layout.blocks[&bay];
        app.camera.screen(b.pos + b.size * 0.5)
    };
    app.press(1, center, false, false);
    let origin = app.layout.blocks[&bay].pos;
    app.motion(center + p(30., 25.));
    assert_ne!(app.layout.blocks[&bay].pos, origin);
    pointer.cancel(&mut app, "test");
    assert_eq!(app.layout.blocks[&bay].pos, origin);
    assert!(app.sel == Selection::Unit(bay));
    assert!(!pointer.release(1));
    assert!(pointer.press(1, KeyButMask::default(), &mut app));
    app.press(1, center, false, false);
    assert!(matches!(app.drag, Some(Drag::Block { .. })));
}
