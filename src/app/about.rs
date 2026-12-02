use crate::{commands::config_directory, layout::Viewport};
use serde::Deserialize;
use std::{fs::File, io::Read};

const DEFAULT: &str = include_str!("../../gfx/about.json");
const MAX_BYTES: u64 = 16_384;

#[derive(Deserialize)]
pub struct About {
    pub text: String,
}

impl About {
    pub fn load() -> Self {
        let custom = config_directory()
            .and_then(|path| File::open(path.join("about.json")).ok())
            .and_then(|file| {
                let mut bytes = Vec::new();
                file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
                (bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
            })
            .and_then(|data| serde_json::from_slice::<Self>(&data).ok());
        custom
            .unwrap_or_else(|| serde_json::from_str(DEFAULT).expect("Invalid embedded about.json"))
    }

    pub fn bounds(width: i32, height: i32) -> Viewport {
        let w = (width - 24).clamp(1, 552);
        let h = (height - 24).clamp(1, 310);
        Viewport {
            x: (width - w) / 2,
            y: (height - h) / 2,
            width: w,
            height: h,
        }
    }

    pub fn close_button(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.right() - 69,
            y: bounds.y + 3,
            width: 65,
            height: 19,
        }
    }
}
