use super::{App, TablePanel};
use crate::{
    commands::{character, Chord, CTRL, ENTER, ESC, SHIFT},
    document::Plug,
    layout::{Viewport, P},
};
use wirebay::document::inventory::{CableEnds, CableSpec, Inventory};

pub const PANEL_WIDTH: i32 = 790;
pub const ACTIONS: [&str; 5] = ["Périmètre", "Stock", "Ajouter", "Cordons", "Exporter CSV"];

#[derive(Default)]
pub struct InventoryPanel {
    pub data: Inventory,
    pub selected: usize,
    pub offset: usize,
    pub cover_presets: bool,
    pub individual: bool,
    pub stock: Option<StockForm>,
    pub notice: String,
}

pub struct StockForm {
    pub ends: CableEnds,
    pub length: String,
    pub quantity: String,
    pub field: usize,
    pub lanes: String,
    pub new: bool,
    spec: CableSpec,
}

impl StockForm {
    fn new(spec: CableSpec, owned: u32, new: bool) -> Self {
        Self {
            ends: spec.ends,
            length: spec.length_mm.map(|mm| mm.to_string()).unwrap_or_default(),
            quantity: if new {
                String::new()
            } else {
                owned.to_string()
            },
            field: usize::from(!new),
            lanes: "8".into(),
            new,
            spec,
        }
    }

    pub fn has_capacity(&self) -> bool {
        self.new && matches!(self.ends, CableEnds::Multipair { .. })
    }

    pub fn fields(&self, panel: &TablePanel) -> [Viewport; 3] {
        let w = panel.list.width / if self.has_capacity() { 3 } else { 2 };
        std::array::from_fn(|i| Viewport {
            x: panel.list.x + if self.new { i as i32 * w } else { 0 },
            y: panel.bounds.bottom() - 61,
            width: w - 4,
            height: 22,
        })
    }

    pub fn actions(&self) -> [String; 5] {
        match self.ends {
            CableEnds::Pair(a, b) => [
                "Simple".into(),
                a.short().into(),
                b.short().into(),
                String::new(),
                "Valider".into(),
            ],
            CableEnds::Insert { insert, send, ret } => [
                "Insert Y".into(),
                format!("Insert {}", insert.short()),
                format!("Send {}", send.short()),
                format!("Return {}", ret.short()),
                "Valider".into(),
            ],
            CableEnds::Multipair { a, b, .. } => [
                "Multipaire".into(),
                a.short().into(),
                b.short().into(),
                String::new(),
                "Valider".into(),
            ],
        }
    }

    fn cycle(&mut self, index: usize) {
        use Plug::*;
        let cycle = |plug| {
            let plugs = [Trs, Ts, XlrMale, XlrFemale, Rca, Unknown];
            plugs[(plugs.iter().position(|&p| p == plug).unwrap() + 1) % plugs.len()]
        };
        self.ends = match (self.ends, index) {
            (CableEnds::Pair(_, _), 0) => CableEnds::Insert {
                insert: Trs,
                send: Ts,
                ret: Ts,
            },
            (CableEnds::Insert { .. }, 0) => CableEnds::Multipair {
                a: Trs,
                b: Trs,
                lanes: 8,
            },
            (CableEnds::Multipair { .. }, 0) => {
                self.field = self.field.min(1);
                CableEnds::Pair(Trs, Trs)
            }
            (CableEnds::Multipair { a, b, lanes }, 1) => CableEnds::Multipair {
                a: cycle(a),
                b,
                lanes,
            },
            (CableEnds::Multipair { a, b, lanes }, 2) => CableEnds::Multipair {
                a,
                b: cycle(b),
                lanes,
            },
            (CableEnds::Pair(a, b), 1) => CableEnds::Pair(cycle(a), b),
            (CableEnds::Pair(a, b), 2) => CableEnds::Pair(a, cycle(b)),
            (CableEnds::Insert { insert, send, ret }, 1) => CableEnds::Insert {
                insert: cycle(insert),
                send,
                ret,
            },
            (CableEnds::Insert { insert, send, ret }, 2) => CableEnds::Insert {
                insert,
                send: cycle(send),
                ret,
            },
            (CableEnds::Insert { insert, send, ret }, 3) => CableEnds::Insert {
                insert,
                send,
                ret: cycle(ret),
            },
            _ => self.ends,
        };
    }

    fn parse(&self) -> Result<(CableSpec, u32), &'static str> {
        let quantity = self
            .quantity
            .parse::<u32>()
            .map_err(|_| "Indiquer la quantité possédée")?;
        if !self.new {
            return Ok((self.spec, quantity));
        }
        if quantity == 0 {
            return Err("Indiquer une quantité positive");
        }
        let length_mm = if self.length.is_empty() {
            None
        } else {
            Some(
                self.length
                    .parse::<u32>()
                    .ok()
                    .filter(|mm| *mm > 0)
                    .ok_or("Longueur en mm invalide")?,
            )
        };
        let ends = match self.ends {
            CableEnds::Pair(a, b) => CableEnds::Pair(a.min(b), a.max(b)),
            CableEnds::Multipair { a, b, .. } => {
                let lanes = self
                    .lanes
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (2..=256).contains(n))
                    .ok_or("Capacité de 2 à 256 voies")?;
                return Ok((CableSpec::multipair(a, b, lanes, length_mm), quantity));
            }
            insert => insert,
        };
        Ok((CableSpec { ends, length_mm }, quantity))
    }
}

impl App {
    pub(super) fn open_inventory(&mut self) {
        self.inventory = Some(InventoryPanel {
            data: self.doc.inventory(),
            ..InventoryPanel::default()
        });
    }

    fn inventory_count(&self) -> usize {
        let p = self.inventory.as_ref().unwrap();
        if p.individual {
            self.doc.cables.len()
        } else {
            p.data.rows.len()
        }
    }

    fn select_inventory(&mut self, index: usize) {
        let count = self.inventory_count();
        let rows = TablePanel::new(self.width, self.height, PANEL_WIDTH).rows();
        let p = self.inventory.as_mut().unwrap();
        p.selected = index.min(count.saturating_sub(1));
        p.offset = p
            .offset
            .clamp(p.selected.saturating_sub(rows - 1), p.selected);
        p.notice.clear();
    }

    fn inventory_action(&mut self, index: usize) {
        let p = self.inventory.as_mut().unwrap();
        p.notice.clear();
        match index {
            0 if !p.individual => p.cover_presets = !p.cover_presets,
            1 if !p.individual => {
                if let Some((&spec, item)) = p.data.rows.iter().nth(p.selected) {
                    p.stock = Some(StockForm::new(spec, item.owned, false));
                }
            }
            2 if !p.individual => {
                p.stock = Some(StockForm::new(
                    CableSpec {
                        ends: CableEnds::Pair(Plug::Trs, Plug::Trs),
                        length_mm: None,
                    },
                    0,
                    true,
                ));
            }
            3 => {
                p.individual = !p.individual;
                p.offset = 0;
                p.selected = 0;
            }
            4 => {
                self.inventory = None;
                self.export_csv();
            }
            _ => (),
        }
    }

    fn finish_stock(&mut self) {
        let p = self.inventory.as_ref().unwrap();
        let form = p.stock.as_ref().unwrap();
        let result = form.parse().and_then(|(spec, owned)| {
            if form.new && p.data.rows.contains_key(&spec) {
                Err("Référence existante / sélectionner sa ligne puis Stock")
            } else {
                Ok((spec, owned))
            }
        });
        let result = result.and_then(|(spec, owned)| self.edit_stock(spec, owned).map(|()| spec));
        match result {
            Ok(spec) => {
                let p = self.inventory.as_mut().unwrap();
                p.data = self.doc.inventory();
                p.stock = None;
                let index = p
                    .data
                    .rows
                    .keys()
                    .position(|&key| key == spec)
                    .unwrap_or(p.selected);
                self.select_inventory(index);
                self.inventory.as_mut().unwrap().notice =
                    "Stock enregistré dans l’installation".into();
            }
            Err(error) => self.inventory.as_mut().unwrap().notice = error.into(),
        }
    }

    pub(super) fn inventory_press(&mut self, button: u8, at: P) {
        let panel = TablePanel::new(self.width, self.height, PANEL_WIDTH);
        let count = self.inventory_count();
        let p = self.inventory.as_mut().unwrap();
        if button == 1 && (panel.close.contains(at) || !panel.bounds.contains(at)) {
            self.inventory = None;
        } else if let Some(form) = &mut p.stock {
            if button == 1 {
                if panel.actions[4].contains(at) {
                    self.finish_stock();
                } else if form.new {
                    let count = if form.has_capacity() { 3 } else { 2 };
                    if let Some(field) = form.fields(&panel)[..count]
                        .iter()
                        .position(|area| area.contains(at))
                    {
                        form.field = field;
                    } else if let Some(i) = panel.actions.iter().position(|area| area.contains(at))
                    {
                        form.cycle(i);
                    }
                }
            }
        } else if panel.list.contains(at) && matches!(button, 4 | 5) {
            p.offset = if button == 4 {
                p.offset.saturating_sub(3)
            } else {
                (p.offset + 3).min(count.saturating_sub(panel.rows()))
            };
        } else if button == 1 {
            if let Some(i) = panel.actions.iter().position(|area| area.contains(at)) {
                self.inventory_action(i);
            } else if panel.list.contains(at) {
                let row = ((at.y as i32 - panel.list.y) / TablePanel::ROW) as usize;
                if row < panel.rows() && p.offset + row < count {
                    let index = p.offset + row;
                    self.select_inventory(index);
                }
            }
        }
    }

    pub(super) fn inventory_key(&mut self, chord: Chord, sym: u32) {
        let p = self.inventory.as_mut().unwrap();
        if let Some(form) = &mut p.stock {
            let input = match form.field {
                0 => &mut form.length,
                1 => &mut form.quantity,
                _ => &mut form.lanes,
            };
            match chord.key() {
                ESC => {
                    p.stock = None;
                    p.notice.clear();
                }
                ENTER => self.finish_stock(),
                0xff09 if form.new => {
                    form.field = (form.field + 1) % if form.has_capacity() { 3 } else { 2 }
                }
                0xff08 => {
                    input.pop();
                    p.notice.clear();
                }
                0x61 if chord.modifiers() == CTRL => {
                    input.clear();
                    p.notice.clear();
                }
                _ if chord.modifiers() & !SHIFT == 0 && input.len() < 10 => {
                    if let Some(ch) = character(sym).filter(char::is_ascii_digit) {
                        input.push(ch);
                        p.notice.clear();
                    }
                }
                _ => (),
            }
            return;
        }
        let selected = p.selected;
        match chord.key() {
            ESC => self.inventory = None,
            ENTER => self.inventory_action(1),
            0xff52 => self.select_inventory(selected.saturating_sub(1)),
            0xff54 => self.select_inventory(selected + 1),
            0xff63 => self.inventory_action(2),
            _ => (),
        }
    }
}
