use crate::{atlas, paint, patchbay, scene, studio};
use paint::{Camera, Frame};
use std::{collections::VecDeque, error::Error, path::PathBuf, time::Instant};
use wirebay::{
    document::{
        project::{Project, RouteDrawing, RouteKey, StudioFrame},
        Cable, End, NormalMode,
    },
    instance::UnitId,
};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

mod context;
mod history;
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
