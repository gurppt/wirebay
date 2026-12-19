mod bay;
mod cable;
mod camera;
mod canvas;
mod draw;
mod equipment;
mod events;
mod geometry;
mod history;
mod interaction;
mod model;
mod movement;
mod panel;
mod placement;
mod rack;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    events::run()
}
