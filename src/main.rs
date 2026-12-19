mod app;
mod cable_props;
mod catalog;
mod clipboard;
mod commands;
mod editing;
mod editor;
mod editor_ports;
mod layout;
mod library;
mod locale;
mod relations;
mod render;
mod selection;
mod text_input;
use wirebay::theme;

use app::App;
use commands::{Chord, ALT, CTRL, SHIFT, SUPER};
use layout::p;
use render::{Result, Surface};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use wirebay::{document, instance, paths};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

fn report_frames(label: &str, times: &mut [Duration]) {
    times.sort_unstable();
    let millis = |at: usize| times[at].as_secs_f64() * 1000.;
    let n = times.len();
    println!(
        "{label} / {n} images synchronisées / p50 {:.3} ms / p95 {:.3} ms / max {:.3} ms",
        millis(n / 2),
        millis((n * 95).div_ceil(100) - 1),
        millis(n - 1)
    );
}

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
    if args.iter().any(|arg| arg == "--version") {
        println!("wirebay {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if let Some(index) = args.iter().position(|arg| arg == "--validate-locale") {
        let path = args
            .get(index + 1)
            .ok_or("Usage : --validate-locale FICHIER")?;
        let source = std::fs::read_to_string(path)?;
        println!("{} messages", locale::validate(&source)?);
        return Ok(());
    }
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
        app.reload_theme();
        app.load_file_directories();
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
        let rear_overview = app.camera;
        for mode in [
            "rear",
            "rear-focus",
            "rear-expanded",
            "rear-all",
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
                    app.camera = rear_overview;
                    let largest = app
                        .rear_badges()
                        .into_iter()
                        .max_by_key(|(pair, _)| app.rear_links[pair].len());
                    if let Some((pair, _)) = largest {
                        app.unfolded.insert(pair.0);
                    }
                }
                "rear-all" => {
                    app.unfolded = app.rear_links.keys().flat_map(|&(a, b)| [a, b]).collect();
                }
                "matrix" => app.press(1, p(426., 44.), false, false),
                "front" => app.press(1, p(265., 44.), false, false),
                "split" => app.press(1, p(350., 44.), false, false),
                _ => (),
            }
            let mut timings = Vec::with_capacity(120);
            for n in 0..120 {
                let start = Instant::now();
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
                timings.push(start.elapsed());
            }
            report_frames(mode, &mut timings);
        }
        app.unfolded.clear();
        let Some(unit) = focus else {
            return Ok(());
        };
        app.press(1, p(175., 44.), false, false);
        app.overview();
        let mut timings = Vec::with_capacity(120);
        for n in 0..120 {
            let start = Instant::now();
            let block = app.layout.blocks.get_mut(&unit).unwrap();
            block.pos.x += if n % 2 == 0 { 8. } else { -8. };
            surface.draw(&app)?;
            c.get_input_focus()?.reply()?;
            timings.push(start.elapsed());
        }
        report_frames("déplacement global", &mut timings);
        return Ok(());
    }
    app.maybe_check_updates();
    let mut clipboard = clipboard::Clipboard::new(&c)?;
    let mut pointer = Pointer::default();
    let mut visible = true;
    let mut next_frame = Instant::now();
    let has_caret = |a: &App| {
        a.connect_to.is_some()
            || a.preferences_dialog
                .as_ref()
                .is_some_and(|d| d.field < app::PreferencesDialog::SLACK_FIELD)
            || a.studio_edit.is_some()
            || a.cable_props.is_some()
            || a.editor.as_ref().is_some_and(|ed| ed.field.is_some())
            || a.label_editor.is_some()
            || a.multipair_panel
                .as_ref()
                .and_then(|state| state.editor.as_ref())
                .is_some_and(|ed| ed.field.is_some())
            || a.paths.rename.is_some()
            || a.bay_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.text.is_some())
            || a.presets.as_ref().is_some_and(|state| state.name.is_some())
            || a.frame_name.is_some()
            || a.parc_search
            || a.inventory
                .as_ref()
                .is_some_and(|state| state.stock.is_some())
            || a.catalog.as_ref().is_some_and(|cat| cat.searching)
            || a.matrix.as_ref().is_some_and(|matrix| matrix.filtering)
            || a.shortcuts
                .as_ref()
                .is_some_and(|editor| editor.searching())
            || a.files
                .dialog
                .as_ref()
                .is_some_and(|d| d.captures_text() && d.browser.is_none())
    };
    let mut caret = None;
    let mut focused = true;
    loop {
        let deadline = [
            (visible && app.placement_flash.is_some()).then_some(next_frame),
            app.placement_flash.map(|(_, until)| until),
            app.updates
                .pending()
                .then(|| Instant::now() + Duration::from_millis(240)),
            (visible && (app.animation_visible() || app.ribbon_transition.is_some()))
                .then_some(next_frame),
            app.ribbon_transition.as_ref().map(|t| t.expires),
            app.flash.as_ref().map(|flash| flash.expires),
            app.shortcuts
                .as_ref()
                .and_then(|editor| editor.feedback.map(|(_, until)| until)),
            caret.filter(|_| cfg!(unix) && focused && visible && has_caret(&app)),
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
                    let chord = Chord::from_event(base, sym, modifiers);
                    let clipboard_key =
                        chord.modifiers() == CTRL && matches!(chord.key(), 0x63 | 0x76 | 0x78);
                    if let Some((field, input)) =
                        clipboard_key.then(|| app.clipboard_input()).flatten()
                    {
                        if chord.key() == 0x76 {
                            clipboard.paste(&c, win, e.time, field)?;
                        } else {
                            let selection = input.selection();
                            if !selection.is_empty() {
                                clipboard.copy(&c, win, e.time, &input.value[selection])?;
                                if chord.key() == 0x78 {
                                    input.insert("");
                                    app.clipboard_edited(field);
                                }
                            }
                        }
                    } else {
                        app.dispatch_key(chord, sym);
                    }
                    dirty = true;
                }
                Event::SelectionRequest(e) => {
                    clipboard.request(&c, e)?;
                    c.flush()?;
                }
                Event::SelectionNotify(e) => {
                    if let Some(((field, text), (current, input))) =
                        clipboard.receive(&c, e)?.zip(app.clipboard_input())
                    {
                        if field == current {
                            input.insert(&text);
                            app.clipboard_edited(field);
                            dirty = true;
                        }
                    }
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
        dirty |= app.poll_updates();
        let now = Instant::now();
        let animate_signal = visible && app.animation_visible();
        if visible
            && (animate_signal || app.ribbon_transition.is_some() || app.placement_flash.is_some())
            && now >= next_frame
        {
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
        if let Some(editor) = app.shortcuts.as_mut() {
            if editor.feedback.is_some_and(|(_, until)| until <= now) {
                editor.feedback = None;
                dirty |= visible;
            }
        }
        if app.placement_flash.is_some_and(|(_, until)| until <= now) {
            app.placement_flash = None;
            dirty |= visible;
        }
        let wants_caret = has_caret(&app) && focused && visible;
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
