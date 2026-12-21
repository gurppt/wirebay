mod assembly;
mod bay;
mod bend;
mod cable;
mod camera;
mod canvas;
mod catalog;
mod chrome;
mod cords;
mod distribution;
mod draw;
mod equipment;
mod events;
mod fanout;
mod geometry;
mod history;
mod interaction;
mod model;
mod movement;
mod pane;
mod panel;
mod placement;
mod project;
mod rack;
mod split;
mod tidy;
mod tools;
mod trace;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    events::run()
}
