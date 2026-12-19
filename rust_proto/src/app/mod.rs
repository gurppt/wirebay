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
mod files;
mod history;
mod library;
mod matrix;
mod placement;
mod pointer;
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
