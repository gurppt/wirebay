use crate::layout::Viewport;

pub struct TablePanel {
    pub bounds: Viewport,
    pub close: Viewport,
    pub list: Viewport,
    pub actions: [Viewport; 5],
}

impl TablePanel {
    pub const ROW: i32 = 21;

    pub fn new(width: i32, height: i32, preferred_width: i32) -> Self {
        let w = (width - 24).clamp(1, preferred_width);
        let h = (height - 24).clamp(1, 330);
        let bounds = Viewport {
            x: (width - w) / 2,
            y: (height - h) / 2,
            width: w,
            height: h,
        };
        let close = Viewport {
            x: bounds.right() - 69,
            y: bounds.y + 3,
            width: 65,
            height: 19,
        };
        let list = Viewport {
            x: bounds.x + 8,
            y: bounds.y + 48,
            width: w - 16,
            height: h - 126,
        };
        let step = list.width / 5;
        let actions = std::array::from_fn(|i| Viewport {
            x: list.x + step * i as i32,
            y: bounds.bottom() - 31,
            width: step - 3,
            height: 22,
        });
        Self {
            bounds,
            close,
            list,
            actions,
        }
    }

    pub fn rows(&self) -> usize {
        (self.list.height / Self::ROW).max(1) as usize
    }
}
