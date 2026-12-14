use crate::paint::Rect;

// Cozette is 13 px high. The label and group bands each hold three lines
// without scaling the font. The jack has its own area apart from both labels.
pub const CELL: i32 = 52;
const INSET: i32 = 8;
const HEADER: i32 = 34;
const GROUP: i32 = 42;
const ROW: i32 = 84;
const MODE: i32 = 24;
pub const HEIGHT: i32 = HEADER + GROUP * 2 + ROW * 2 + MODE + INSET;

#[derive(Clone, Copy)]
pub struct Geometry {
    pub panel: Rect,
    pairs: usize,
}

impl Geometry {
    pub fn detail(pairs: usize) -> Self {
        Self {
            pairs,
            panel: Rect {
                x: 16,
                y: 44,
                w: Self::width(pairs),
                h: HEIGHT,
            },
        }
    }

    pub fn in_panel(panel: Rect, pairs: usize) -> Self {
        Self { panel, pairs }
    }

    pub fn width(pairs: usize) -> i32 {
        CELL * pairs as i32 + 2 * INSET
    }

    pub fn title(self) -> Rect {
        Rect {
            x: self.panel.x + INSET,
            y: self.panel.y + 4,
            w: self.panel.w - 2 * INSET,
            h: HEADER - 7,
        }
    }

    fn left(self, slot: usize) -> i32 {
        self.panel.x + INSET + CELL * slot as i32
    }

    pub fn group(self, start: usize, end: usize, top: bool) -> Rect {
        Rect {
            x: self.left(start),
            y: self.panel.y + if top { HEADER } else { HEIGHT - INSET - GROUP },
            w: CELL * (end - start) as i32,
            h: GROUP,
        }
    }

    pub fn row(self, slot: usize, top: bool) -> Rect {
        Rect {
            x: self.left(slot),
            y: self.panel.y + HEADER + GROUP + if top { 0 } else { ROW + MODE },
            w: CELL,
            h: ROW,
        }
    }

    pub fn mode(self, slot: usize) -> Rect {
        let top = self.row(slot, true);
        Rect {
            y: top.y + ROW,
            h: MODE,
            ..top
        }
    }

    pub fn jack(self, slot: usize, top: bool) -> (i32, i32) {
        let row = self.row(slot, top);
        (row.x + CELL / 2, row.y + 31)
    }

    pub fn slot(self, x: i32) -> Option<usize> {
        let x = x - self.left(0);
        (0..CELL * self.pairs as i32)
            .contains(&x)
            .then_some((x / CELL) as usize)
    }
}
