mod app;
mod atlas;
mod font;
mod paint;
mod patchbay;
mod scene;
mod studio;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}
