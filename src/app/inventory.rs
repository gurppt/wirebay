use super::{App, TablePanel};
use crate::text_input::{TextField, TextInput};
use crate::{
    commands::{Chord, ENTER, ESC, SHIFT},
    document::Plug,
    layout::{Viewport, P},
};
use wirebay::document::inventory::{CableEnds, CableSpec, Inventory};

pub const PANEL_WIDTH: i32 = 790;
pub const ACTIONS: [&str; 5] = [
    "Inclure les presets",
    "Stock",
    "Ajouter",
    "Cordons",
    "Exporter achats",
];

#[derive(Default)]
pub struct InventoryPanel {
    pub data: Inventory,
    pub selected: usize,
    pub offset: usize,
    pub cover_presets: bool,
    pub individual: bool,
    pub purchases_only: bool,
    pub face: usize,
    pub stock: Option<StockForm>,
    pub notice: String,
}

impl InventoryPanel {
    pub fn tabs(bounds: Viewport) -> [Viewport; 3] {
        std::array::from_fn(|i| Viewport {
            x: bounds.x + 8 + i as i32 * 88,
            y: bounds.y + 25,
            width: 86,
            height: 18,
        })
    }

    pub fn rows(
        &self,
    ) -> impl Iterator<Item = (&CableSpec, &wirebay::document::inventory::Quantities)> {
        self.data
            .rows
            .iter()
            .filter(|(_, q)| match self.face {
                1 => q.rear > 0,
                2 => {
                    if self.cover_presets {
                        q.peak_front > 0
                    } else {
                        q.front > 0
                    }
                }
                _ => true,
            })
            .filter(|(_, q)| !self.purchases_only || q.to_buy(self.cover_presets) > 0)
    }
    pub fn filter_button(bounds: Viewport) -> Viewport {
        Viewport {
            x: bounds.right() - 210,
            y: bounds.y + 3,
            width: 132,
            height: 19,
        }
    }
}

pub fn inventory_table(width: i32, height: i32) -> TablePanel {
    let mut panel = TablePanel::new(width, height, PANEL_WIDTH);
    panel.list.y += 23;
    panel.list.height -= 23;
    panel
}

pub fn stock_cell(list: Viewport, row: usize) -> Viewport {
    let x = list.x + 67 * list.width / 100;
    Viewport {
        x: x + 1,
        y: list.y + row as i32 * TablePanel::ROW + 2,
        width: list.x + 78 * list.width / 100 - x - 5,
        height: TablePanel::ROW - 4,
    }
}

pub struct StockForm {
    pub ends: CableEnds,
    pub(crate) length: TextInput,
    pub(crate) quantity: TextInput,
    pub field: usize,
    pub(crate) lanes: TextInput,
    pub new: bool,
    spec: CableSpec,
}

impl StockForm {
    fn new(spec: CableSpec, owned: u32, new: bool) -> Self {
        let mut quantity = TextInput::new(
            if new {
                String::new()
            } else {
                owned.to_string()
            },
            10,
            false,
        );
        quantity.select_all();
        Self {
            ends: spec.ends.clone(),
            length: TextInput::new(
                spec.length_mm
                    .map(wirebay::document::inventory::metres_value)
                    .unwrap_or_default(),
                14,
                false,
            ),
            quantity,
            field: usize::from(!new),
            lanes: TextInput::new("8".into(), 3, false),
            new,
            spec,
        }
    }

    pub(crate) fn active(&mut self) -> &mut TextInput {
        match self.field {
            0 => &mut self.length,
            1 => &mut self.quantity,
            _ => &mut self.lanes,
        }
    }

    pub(crate) fn editor_area(&self, panel: &TablePanel, state: &InventoryPanel) -> Viewport {
        if self.new {
            let area = self.fields(panel)[self.field];
            Viewport {
                x: area.x + 82,
                y: area.y + 6,
                width: area.width - 90,
                height: 14,
            }
        } else {
            let area = stock_cell(panel.list, state.selected.saturating_sub(state.offset));
            Viewport {
                x: area.x + 4,
                y: area.y + 2,
                width: area.width - 8,
                height: 14,
            }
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
            CableEnds::Distribution {
                common,
                branches,
                pinout,
            } => [
                if pinout == wirebay::document::DistributionPinout::Unknown {
                    "Y brochage inconnu".into()
                } else {
                    "Y symétrique".into()
                },
                format!("Commune {}", common.short()),
                branches[0].short().into(),
                branches[1].short().into(),
                "Valider".into(),
            ],
            CableEnds::Multipair { a, b, .. } => [
                "Multipaire".into(),
                a.short().into(),
                b.short().into(),
                String::new(),
                "Valider".into(),
            ],
            CableEnds::MixedMultipair(_) => [
                "Multipaire mixte".into(),
                String::new(),
                String::new(),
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
        self.ends = match (self.ends.clone(), index) {
            (CableEnds::Pair(_, _), 0) => CableEnds::Insert {
                insert: Trs,
                send: Ts,
                ret: Ts,
            },
            (CableEnds::Insert { .. }, 0) => CableEnds::Distribution {
                common: Trs,
                branches: [Trs; 2],
                pinout: wirebay::document::DistributionPinout::BalancedMono,
            },
            (
                CableEnds::Distribution {
                    pinout: wirebay::document::DistributionPinout::BalancedMono,
                    ..
                },
                0,
            ) => CableEnds::Distribution {
                common: Trs,
                branches: [Trs; 2],
                pinout: wirebay::document::DistributionPinout::Unknown,
            },
            (CableEnds::Distribution { .. }, 0) => CableEnds::Multipair {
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
            (
                CableEnds::Distribution {
                    mut common,
                    mut branches,
                    pinout,
                },
                field @ 1..=3,
            ) => {
                let cycle_plug = |plug| {
                    let next = cycle(plug);
                    if pinout == wirebay::document::DistributionPinout::BalancedMono
                        && !next.balanced()
                    {
                        match plug {
                            Trs => XlrMale,
                            XlrFemale => Trs,
                            _ => XlrFemale,
                        }
                    } else {
                        next
                    }
                };
                match field {
                    1 => common = cycle_plug(common),
                    2 | 3 => branches[field - 2] = cycle_plug(branches[field - 2]),
                    _ => unreachable!(),
                }
                CableEnds::Distribution {
                    common,
                    branches,
                    pinout,
                }
            }
            (ends, _) => ends,
        };
    }

    fn parse(&self) -> Result<(CableSpec, u32), &'static str> {
        let quantity = self
            .quantity
            .value
            .trim()
            .parse::<u32>()
            .map_err(|_| "Indiquer la quantité possédée")?;
        if !self.new {
            return Ok((self.spec.clone(), quantity));
        }
        if quantity == 0 {
            return Err("Indiquer une quantité positive");
        }
        let length_mm = if self.length.value.trim().is_empty() {
            None
        } else {
            Some(
                wirebay::document::inventory::parse_metres(&self.length.value)
                    .ok_or("Longueur positive en mètres (trois décimales)")?,
            )
        };
        let ends = match self.ends.clone() {
            CableEnds::Pair(a, b) => CableEnds::Pair(a.min(b), a.max(b)),
            CableEnds::Multipair { a, b, .. } => {
                let lanes = self
                    .lanes
                    .value
                    .trim()
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (2..=256).contains(n))
                    .ok_or("Capacité de 2 à 256 voies")?;
                return Ok((CableSpec::multipair(a, b, lanes, length_mm), quantity));
            }
            CableEnds::Distribution {
                common,
                mut branches,
                pinout,
            } => {
                branches.sort_unstable();
                CableEnds::Distribution {
                    common,
                    branches,
                    pinout,
                }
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
            p.rows().count()
        }
    }

    fn select_inventory(&mut self, index: usize) {
        let count = self.inventory_count();
        let rows = inventory_table(self.width, self.height).rows();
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
            0 if !p.individual => {
                p.cover_presets = !p.cover_presets;
                p.selected = 0;
                p.offset = 0;
            }
            1 if !p.individual => {
                let chosen = p.rows().nth(p.selected).map(|(s, q)| (s.clone(), q.owned));
                if let Some((spec, owned)) = chosen {
                    p.stock = Some(StockForm::new(spec, owned, false));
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
                let (individual, cover) = (p.individual, p.cover_presets);
                self.inventory = None;
                if individual {
                    self.export_csv();
                } else {
                    self.export_purchases(cover);
                }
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
        let result =
            result.and_then(|(spec, owned)| self.edit_stock(spec.clone(), owned).map(|()| spec));
        match result {
            Ok(spec) => {
                let p = self.inventory.as_mut().unwrap();
                p.data = self.doc.inventory();
                p.stock = None;
                let index = p
                    .rows()
                    .position(|(key, _)| key == &spec)
                    .unwrap_or(p.selected);
                self.select_inventory(index);
                self.inventory.as_mut().unwrap().notice =
                    "Stock enregistré dans l’installation".into();
            }
            Err(error) => self.inventory.as_mut().unwrap().notice = error.into(),
        }
    }

    pub(super) fn inventory_press(&mut self, button: u8, at: P, extend: bool) {
        let panel = inventory_table(self.width, self.height);
        let p = self.inventory.as_ref().unwrap();
        if button == 1 && p.stock.as_ref().is_some_and(|form| !form.new) {
            let row = ((at.y as i32 - panel.list.y) / TablePanel::ROW).max(0) as usize;
            if row == p.selected.saturating_sub(p.offset)
                && panel.list.contains(at)
                && stock_cell(panel.list, row).contains(at)
            {
                let area = p.stock.as_ref().unwrap().editor_area(&panel, p);
                self.begin_text_selection(TextField::Stock(1), area, at, extend);
                return;
            }
            let target = (row < panel.rows() && panel.list.contains(at))
                .then(|| p.rows().nth(p.offset + row).map(|(key, _)| key.clone()))
                .flatten();
            self.finish_stock();
            let p = self.inventory.as_ref().unwrap();
            if p.stock.is_some() {
                return;
            }
            if let Some(key) = target {
                let index = p.rows().position(|(id, _)| id == &key);
                if let Some(index) = index {
                    self.select_inventory(index);
                    if stock_cell(panel.list, row).contains(at) {
                        self.inventory_action(1);
                    }
                }
                return;
            }
        }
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
                        let state = self.inventory.as_ref().unwrap();
                        let region = state.stock.as_ref().unwrap().editor_area(&panel, state);
                        self.begin_text_selection(TextField::Stock(field), region, at, extend);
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
            if let Some(face) = InventoryPanel::tabs(panel.bounds)
                .iter()
                .position(|tab| tab.contains(at))
                .filter(|_| !p.individual)
            {
                p.face = face;
                p.selected = 0;
                p.offset = 0;
            } else if !p.individual && InventoryPanel::filter_button(panel.bounds).contains(at) {
                p.purchases_only = !p.purchases_only;
                p.selected = 0;
                p.offset = 0;
            } else if let Some(i) = panel.actions.iter().position(|area| area.contains(at)) {
                self.inventory_action(i);
            } else if panel.list.contains(at) {
                let row = ((at.y as i32 - panel.list.y) / TablePanel::ROW) as usize;
                if row < panel.rows() && p.offset + row < count {
                    let index = p.offset + row;
                    let stock = !p.individual && stock_cell(panel.list, row).contains(at);
                    self.select_inventory(index);
                    if stock {
                        self.inventory_action(1);
                    }
                }
            }
        }
    }

    pub(super) fn inventory_key(&mut self, chord: Chord, sym: u32) {
        let p = self.inventory.as_mut().unwrap();
        if let Some(form) = &mut p.stock {
            match chord.key() {
                ESC => {
                    p.stock = None;
                    p.notice.clear();
                }
                ENTER => self.finish_stock(),
                0xff09 if form.new => {
                    let fields = if form.has_capacity() { 3 } else { 2 };
                    let delta = if chord.modifiers() & SHIFT != 0 {
                        fields - 1
                    } else {
                        1
                    };
                    form.field = (form.field + delta) % fields;
                }
                0xff09 => {
                    let next = if chord.modifiers() & SHIFT != 0 {
                        p.selected.saturating_sub(1)
                    } else {
                        p.selected + 1
                    };
                    self.finish_stock();
                    if self.inventory.as_ref().unwrap().stock.is_none() {
                        self.select_inventory(next);
                        self.inventory_action(1);
                    }
                }
                _ if form.active().key(chord, sym) => p.notice.clear(),
                _ => (),
            }
            return;
        }
        let selected = p.selected;
        match chord.key() {
            ESC => self.inventory = None,
            ENTER | 0xff09 => self.inventory_action(1),
            0xff52 => self.select_inventory(selected.saturating_sub(1)),
            0xff54 => self.select_inventory(selected + 1),
            0xff63 => self.inventory_action(2),
            _ => (),
        }
    }
}

#[test]
fn stock_cells_edit_inline_and_tab_commits_the_previous_quantity() {
    let mut app = App::with_document(1024, 600, crate::document::Document::dense_console());
    app.open_inventory();
    let panel = inventory_table(app.width, app.height);
    let cell = stock_cell(panel.list, 0);
    let spec = app
        .inventory
        .as_ref()
        .unwrap()
        .data
        .rows
        .keys()
        .next()
        .unwrap()
        .clone();
    app.inventory_press(
        1,
        crate::layout::p(f64::from(cell.x + 5), f64::from(cell.y + 5)),
        false,
    );
    assert!(app.inventory.as_ref().unwrap().stock.is_some());
    app.inventory_key(Chord::new(b'7'.into(), 0), b'7'.into());
    app.inventory_key(Chord::new(0xff09, 0), 0xff09);
    assert_eq!(app.doc.owned_stock(&spec), 7);
    assert_eq!(app.inventory.as_ref().unwrap().selected, 1);
    app.inventory_key(Chord::new(ESC, 0), ESC);
    assert!(app.inventory.as_ref().unwrap().stock.is_none());
    app.undo(false);
    assert_eq!(app.doc.owned_stock(&spec), 0);
}
