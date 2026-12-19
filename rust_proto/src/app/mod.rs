use crate::{atlas, paint, patchbay, scene, studio};
use paint::{Camera, Frame};
use std::{error::Error, path::PathBuf, time::Instant};
#[cfg(test)]
use wirebay::document::project::RouteDrawing;
use wirebay::{
    document::{
        project::{cable_edits, Project, StudioFrame},
        End, NormalMode,
    },
    edit_history::EditHistory,
    instance::UnitId,
};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

mod context;
mod editor;
mod files;
mod history;
mod inventory;
mod library;
mod matrix;
mod placement;
mod pointer;
mod settings;
mod signal;
mod split;
mod state;
mod wiring;
use state::{Edit, ModeChange, State};
#[cfg(test)]
mod tests;
mod x11;

pub fn run() -> Result<(), Box<dyn Error>> {
    x11::run()
}

fn text_symbol(sym: u32) -> Option<char> {
    let value = match sym {
        0x20..=0xff => sym,
        0x13bc => 0x152,
        0x13bd => 0x153,
        0xffb0..=0xffb9 => sym - 0xffb0 + u32::from(b'0'),
        0x01000000..=0x0110ffff => sym & 0x00ff_ffff,
        _ => return None,
    };
    char::from_u32(value).filter(|ch| !ch.is_control())
}
