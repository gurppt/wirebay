mod bay;
mod cable;
mod camera;
mod canvas;
mod draw;
mod equipment;
mod events;
mod geometry;
mod interaction;
mod model;
mod panel;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    events::run()
}
