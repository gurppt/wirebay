mod camera;
mod canvas;
mod draw;
mod drawmer;
mod events;
mod panel;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    events::run()
}
