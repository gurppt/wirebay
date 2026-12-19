use super::{files::dialog::button, files::Export, *};
use paint::{Face, Rect};
use wirebay::document::inventory::{metres, CableSpec, Inventory, Quantities};

const ROW: i32 = 20;

pub(super) struct InventoryPanel {
    data: Inventory,
    selected: usize,
    offset: usize,
    cover_presets: bool,
    purchases_only: bool,
    stock_input: Option<String>,
}

impl InventoryPanel {
    fn new(data: Inventory) -> Self {
        Self {
            data,
            selected: 0,
            offset: 0,
            cover_presets: false,
            purchases_only: false,
            stock_input: None,
        }
    }

    fn rows(&self) -> impl Iterator<Item = (&CableSpec, &Quantities)> {
        self.data
            .rows
            .iter()
            .filter(|(_, q)| !self.purchases_only || q.to_buy(self.cover_presets) > 0)
    }

    fn select(&mut self, index: usize, visible: usize) {
        self.selected = index.min(self.rows().count().saturating_sub(1));
        self.offset = self.offset.clamp(
            self.selected.saturating_sub(visible.saturating_sub(1)),
            self.selected,
        );
    }

    fn start_stock(&mut self) {
        if self.rows().nth(self.selected).is_some() {
            self.stock_input = Some(String::new());
        }
    }

    fn visible_offset(&self, visible: usize) -> usize {
        self.offset.max(self.selected.saturating_sub(visible - 1))
    }
}

struct Table {
    panel: Rect,
    rows: Rect,
}

impl Table {
    fn new((width, height): (i32, i32)) -> Self {
        let w = (width - 20).clamp(1, 770);
        let count = ((height - 145) / ROW).clamp(1, 21);
        let h = 107 + count * ROW;
        let panel = Rect {
            x: (width - w) / 2,
            y: (height - h) / 2,
            w,
            h,
        };
        Self {
            panel,
            rows: Rect {
                x: panel.x + 8,
                y: panel.y + 64,
                w: panel.w - 16,
                h: count * ROW,
            },
        }
    }

    fn visible(&self) -> usize {
        (self.rows.h / ROW) as usize
    }

    fn buttons(&self, y: i32) -> [Rect; 4] {
        let w = (self.rows.w - 9) / 4;
        std::array::from_fn(|i| Rect {
            x: self.rows.x + (w + 3) * i as i32,
            y,
            w,
            h: 19,
        })
    }

    fn top(&self) -> [Rect; 4] {
        self.buttons(self.panel.y + 25)
    }

    fn bottom(&self) -> [Rect; 4] {
        self.buttons(self.rows.y + self.rows.h + 19)
    }

    fn columns(&self, y: i32) -> [Rect; 9] {
        let edges = [0, 37, 49, 56, 63, 70, 77, 84, 92, 100];
        std::array::from_fn(|i| {
            let x = self.rows.w * edges[i] / 100;
            Rect {
                x: self.rows.x + x,
                y,
                w: self.rows.w * edges[i + 1] / 100 - x,
                h: ROW,
            }
        })
    }
}

impl State {
    pub(super) fn inventory_press(
        &mut self,
        point: (i32, i32),
        mouse: u8,
        size: (i32, i32),
    ) -> bool {
        let Some(panel) = &mut self.inventory else {
            if mouse == 1 && scene::INVENTORY_TAB.contains(point) {
                if let Some(project) = &self.project {
                    self.context = None;
                    self.inventory = Some(InventoryPanel::new(project.document.inventory()));
                    return true;
                }
            }
            return false;
        };
        let table = Table::new(size);
        if mouse == 1 {
            let [presets, purchases, stock, close] = table.top();
            let [cables_csv, purchases_csv, stikbay, _] = table.bottom();
            if close.contains(point) || scene::INVENTORY_TAB.contains(point) {
                self.inventory = None;
            } else if stock.contains(point) {
                if panel.stock_input.is_some() {
                    self.apply_stock(size);
                } else {
                    panel.start_stock();
                }
            } else if panel.stock_input.is_none() {
                if presets.contains(point) || purchases.contains(point) {
                    if presets.contains(point) {
                        panel.cover_presets = !panel.cover_presets;
                    } else {
                        panel.purchases_only = !panel.purchases_only;
                    }
                    panel.select(0, table.visible());
                } else if table.rows.contains(point) {
                    let row = ((point.1 - table.rows.y) / ROW) as usize;
                    panel.select(panel.visible_offset(table.visible()) + row, table.visible());
                } else if cables_csv.contains(point) {
                    self.export_dialog(Export::Cables);
                } else if purchases_csv.contains(point) {
                    let export = Export::Purchases(panel.cover_presets);
                    self.export_dialog(export);
                } else if stikbay.contains(point) {
                    if let Some(unit) = self.unit.filter(|_| !self.bay.pairs.is_empty()) {
                        self.export_dialog(Export::Stikbay(unit));
                    }
                }
            }
        } else if panel.stock_input.is_none() && table.rows.contains(point) {
            let next = match mouse {
                4 => panel.selected.saturating_sub(3),
                5 => panel.selected.saturating_add(3),
                _ => panel.selected,
            };
            panel.select(next, table.visible());
        }
        true
    }

    pub(super) fn inventory_key(&mut self, sym: u32, ctrl: bool, size: (i32, i32)) -> bool {
        let Some(panel) = &mut self.inventory else {
            return false;
        };
        if let Some(value) = &mut panel.stock_input {
            match sym {
                0xff1b => panel.stock_input = None,
                0xff0d | 0xff8d => self.apply_stock(size),
                0xff08 => {
                    value.pop();
                }
                _ if !ctrl && value.len() < 10 => {
                    if let Some(digit) = text_symbol(sym).filter(char::is_ascii_digit) {
                        value.push(digit);
                    }
                }
                _ => {}
            }
        } else {
            let visible = Table::new(size).visible();
            match sym {
                0xff1b => self.inventory = None,
                0xff0d | 0xff8d => panel.start_stock(),
                0xff52 => panel.select(panel.selected.saturating_sub(1), visible),
                0xff54 => panel.select(panel.selected.saturating_add(1), visible),
                0xff55 => panel.select(panel.selected.saturating_sub(visible), visible),
                0xff56 => panel.select(panel.selected.saturating_add(visible), visible),
                0x7a | 0x5a | 0x79 | 0x59 if ctrl => {
                    self.step_edit(sym != 0x7a);
                    self.refresh_inventory(size);
                }
                _ => {}
            }
        }
        true
    }

    fn apply_stock(&mut self, size: (i32, i32)) {
        let (Some(panel), Some(project)) = (&mut self.inventory, &mut self.project) else {
            return;
        };
        let Some(input) = panel.stock_input.as_ref() else {
            return;
        };
        let Ok(after) = input.parse::<u32>() else {
            self.status = "STOCK: ENTER A WHOLE QUANTITY (0 REMOVES IT)".into();
            return;
        };
        let Some((spec, q)) = panel.rows().nth(panel.selected) else {
            return;
        };
        let (spec, before) = (spec.clone(), q.owned);
        if before != after {
            if let Err(error) = project.document.set_stock(spec.clone(), after) {
                self.status = error.into();
                return;
            }
            self.push_edit(Edit::Stock {
                spec,
                before,
                after,
            });
            self.status = "STOCK UPDATED / UNSAVED".into();
        }
        self.refresh_inventory(size);
    }

    fn refresh_inventory(&mut self, size: (i32, i32)) {
        if let (Some(panel), Some(project)) = (&mut self.inventory, &self.project) {
            panel.data = project.document.inventory();
            panel.stock_input = None;
            panel.select(panel.selected, Table::new(size).visible());
        }
    }

    pub(super) fn draw_inventory(&self, f: &mut Frame, pal: &scene::Palette) {
        let Some(panel) = &self.inventory else { return };
        let table = Table::new((f.width, f.height));
        let rect = table.panel;
        f.clip(rect);
        f.frame(rect, pal.panel, pal.border, pal.accent);
        let presets = panel.data.unavailable_presets;
        let title = if presets == 0 {
            "Physical cable inventory".into()
        } else {
            format!("Physical cable inventory | {presets} unavailable preset(s)")
        };
        paint::screen_text(
            f,
            rect.x + 8,
            rect.y + 5,
            &title,
            Face::Title,
            rect.w - 16,
            pal.text,
        );
        for (area, label, active) in [
            (table.top()[0], "Include presets", panel.cover_presets),
            (table.top()[1], "Purchases only", panel.purchases_only),
            (
                table.top()[2],
                if panel.stock_input.is_some() {
                    "Apply stock"
                } else {
                    "Edit stock / Enter"
                },
                panel.stock_input.is_some(),
            ),
            (table.top()[3], "Close / Esc", false),
            (table.bottom()[0], "Cabling CSV", false),
            (table.bottom()[1], "Purchases CSV", false),
        ] {
            button(f, pal, area, label, active);
        }
        if let Some(unit) = self.unit.filter(|_| !self.bay.pairs.is_empty()) {
            let project = self.project.as_ref().expect("inventory has a project");
            let label = format!("Stikbay: {}", project.document.alias(unit));
            button(f, pal, table.bottom()[2], &label, false);
        }
        let column_text = |f: &mut Frame, area: Rect, text: &str, color| {
            paint::screen_text(
                f,
                area.x + 4,
                area.y + 3,
                text,
                Face::Body,
                area.w - 7,
                color,
            );
        };
        for (area, title) in table.columns(table.rows.y - ROW).into_iter().zip([
            "Connectors",
            "Length",
            "Rear",
            "Front",
            "Peak",
            "Need",
            "Owned",
            "Buy",
            "Spare",
        ]) {
            column_text(f, area, title, pal.muted);
        }
        let count = panel.rows().count();
        let offset = panel.visible_offset(table.visible());
        for (index, (spec, q)) in panel.rows().enumerate().skip(offset).take(table.visible()) {
            let y = table.rows.y + (index - offset) as i32 * ROW;
            let current = panel.selected == index;
            f.rect(
                Rect {
                    y,
                    h: ROW - 1,
                    ..table.rows
                },
                if current { pal.chrome } else { pal.canvas },
            );
            let cover = panel.cover_presets;
            let columns = [
                spec.label(),
                spec.length_mm.map_or_else(|| "Measure".into(), metres),
                q.rear.to_string(),
                q.front.to_string(),
                q.peak_front.to_string(),
                q.required(cover).to_string(),
                q.owned.to_string(),
                q.to_buy(cover).to_string(),
                q.remaining(cover).to_string(),
            ];
            for (column, (area, value)) in table.columns(y).into_iter().zip(&columns).enumerate() {
                let color = if column == 7 && q.to_buy(cover) > 0 {
                    pal.pending
                } else {
                    pal.text
                };
                column_text(f, area, value, color);
            }
        }
        let footer = if let Some(input) = &panel.stock_input {
            format!("New owned quantity (includes installed cables): {input}_")
        } else if count == 0 {
            "No matching physical cables".into()
        } else {
            format!(
                "Row {} / {count}  |  Owned includes installed cables",
                panel.selected + 1
            )
        };
        paint::screen_text(
            f,
            table.rows.x + 4,
            table.rows.y + table.rows.h + 2,
            &footer,
            Face::Body,
            table.rows.w - 8,
            pal.muted,
        );
    }
}
