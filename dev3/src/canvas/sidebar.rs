use super::*;
use crate::{
    camera::Camera,
    draw::Font,
    placement::{Layer, Placement},
};

pub(super) const WIDTH: i32 = 200;
pub(super) const LIBRARY: Rect = Rect::new(10, HEADER + 10, 146, 32);
pub(super) const COLLAPSE: Rect = Rect::new(162, HEADER + 10, 28, 32);
pub(super) const TAB: Rect = Rect::new(0, HEADER + 28, 16, 62);
pub(super) const TOP: i32 = HEADER + 84;
pub(super) const ROW: i32 = 30;

#[derive(Default)]
pub(super) struct Sidebar {
    pub collapsed: bool,
    racks_closed: bool,
    free_closed: bool,
    folded: Vec<usize>,
    first: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Racks,
    Rack(usize),
    Free,
    Unit(Device),
}

impl Sidebar {
    fn rows<'a>(&'a self, placement: &'a Placement) -> impl Iterator<Item = Row> + 'a {
        let racks = placement
            .racks
            .iter()
            .enumerate()
            .filter(|_| !self.racks_closed)
            .flat_map(|(i, rack)| {
                let open = !self.folded.contains(&i);
                std::iter::once(Row::Rack(i)).chain(
                    rack.devices
                        .iter()
                        .filter(move |_| open)
                        .copied()
                        .map(Row::Unit),
                )
            });
        let free = placement.layers.iter().filter_map(|l| match *l {
            Layer::Free(d, _) if !self.free_closed => Some(Row::Unit(d)),
            _ => None,
        });
        std::iter::once(Row::Racks)
            .chain(racks)
            .chain([Row::Free])
            .chain(free)
    }

    fn capacity(height: usize) -> usize {
        ((height as i32 - FOOTER - TOP) / ROW).max(1) as usize
    }

    fn limit(&self, placement: &Placement, height: usize) -> usize {
        self.rows(placement)
            .count()
            .saturating_sub(Self::capacity(height))
    }

    fn visible<'a>(
        &'a self,
        placement: &'a Placement,
        height: usize,
        limit: usize,
    ) -> impl Iterator<Item = Row> + 'a {
        self.rows(placement)
            .skip(self.first.min(limit))
            .take(Self::capacity(height))
    }
}

fn devices_tab() -> &'static Bitmap {
    static IMAGE: std::sync::OnceLock<Bitmap> = std::sync::OnceLock::new();
    IMAGE.get_or_init(|| {
        let mut tab = Bitmap::new(TAB.w as usize, TAB.h as usize);
        let ink = chrome::button(&mut tab, Rect::new(0, 0, TAB.w, TAB.h), false);
        tab.text((4, 0), ">", Font::Label, rgb(0x57ddcc));
        let mut label = Bitmap::new(Font::Point.width("devices") as usize, 12);
        label.text((0, 1), "devices", Font::Point, rgb(ink));
        for (i, &pixel) in label.pixels.iter().enumerate() {
            if pixel == rgb(ink) {
                *tab.pixel(
                    2 + (i / label.width) as i32,
                    TAB.h - 5 - (i % label.width) as i32,
                ) = pixel;
            }
        }
        tab
    })
}

impl Canvas {
    pub(super) fn on_devices_tab(&self, point: Point) -> bool {
        self.sidebar.collapsed && TAB.contains(point) && self.viewport().contains(point)
    }

    pub(super) fn toggle_sidebar(&mut self) {
        self.sidebar.collapsed = !self.sidebar.collapsed;
        let view = self.viewport();
        let areas = self.split.as_ref().map(|s| s.areas(view));
        for (i, pane) in self.panes.iter_mut().enumerate() {
            let area = areas.map_or(view, |a| a[i * 2]);
            let bounds = self.studio.bounds(pane.side);
            // Only refit an untouched camera; keep manual pans and zooms.
            if pane.camera == Camera::fit(pane.view, bounds) {
                pane.view = area;
                pane.camera = Camera::fit(area, bounds);
                pane.update_faces(self.studio.layout(pane.side), &self.wiring.bay, &self.names);
            } else {
                pane.resize(area);
            }
        }
    }

    pub(super) fn reveal_row(&mut self, device: Device) {
        let placement = self.studio.placement_for(self.panes[self.active].side);
        let bar = &mut self.sidebar;
        if let Some(i) = placement
            .racks
            .iter()
            .position(|r| r.devices.contains(&device))
        {
            bar.racks_closed = false;
            bar.folded.retain(|&j| j != i);
        } else {
            bar.free_closed = false;
        }
        let index = bar.rows(placement).position(|row| row == Row::Unit(device));
        if let Some(i) = index {
            bar.first = bar.first.clamp(
                (i + 1).saturating_sub(Sidebar::capacity(self.frame.height)),
                i,
            );
        }
    }

    pub(super) fn scroll_sidebar(&mut self, up: bool) -> bool {
        let bar = &mut self.sidebar;
        let placement = self.studio.placement_for(self.panes[self.active].side);
        let limit = bar.limit(placement, self.frame.height);
        let next = bar
            .first
            .min(limit)
            .saturating_add_signed(if up { -2 } else { 2 })
            .min(limit);
        std::mem::replace(&mut bar.first, next) != next
    }

    fn sidebar_row(&self, point: Point) -> Option<Row> {
        let view = self.viewport();
        if !(0..view.x).contains(&point.0) || !(TOP..view.bottom()).contains(&point.1) {
            return None;
        }
        let placement = self.studio.placement_for(self.panes[self.active].side);
        let limit = self.sidebar.limit(placement, self.frame.height);
        self.sidebar
            .visible(placement, self.frame.height, limit)
            .nth(((point.1 - TOP) / ROW) as usize)
    }

    pub fn rename_row(&mut self, point: Point, double: bool) -> bool {
        if self.library.is_some() || self.split_menu.is_some() || self.rename.is_some() {
            return false;
        }
        let Some(Row::Unit(device)) = self.sidebar_row(point) else {
            return false;
        };
        if double && self.selected != Some(device) {
            return false;
        }
        self.rename_device(device);
        true
    }

    pub(super) fn sidebar_press(&mut self, point: Point) {
        self.hover = None;
        if COLLAPSE.contains(point) {
            self.toggle_sidebar();
        } else if LIBRARY.contains(point) {
            self.library = Some(Library::new(self.frame.bounds(), &self.studio));
        } else if point.1 >= TOP {
            let row = self.sidebar_row(point);
            let bar = &mut self.sidebar;
            match row {
                Some(Row::Racks) => bar.racks_closed = !bar.racks_closed,
                Some(Row::Free) => bar.free_closed = !bar.free_closed,
                Some(Row::Rack(i)) => {
                    if let Some(n) = bar.folded.iter().position(|&j| j == i) {
                        bar.folded.swap_remove(n);
                    } else {
                        bar.folded.push(i);
                    }
                }
                Some(Row::Unit(d)) => {
                    self.wiring.tools = Default::default();
                    self.selected = Some(d);
                    self.show_device(d);
                }
                None => {}
            }
        }
    }

    pub(super) fn draw_sidebar(&mut self) {
        let view = self.viewport();
        self.frame.set_clip(Rect::new(0, HEADER, WIDTH, view.h));
        if self.sidebar.collapsed {
            self.frame.blit(devices_tab(), (TAB.x, TAB.y));
            self.frame.set_clip(self.frame.bounds());
            return;
        }
        let bar = &mut self.sidebar;
        let placement = self.studio.placement_for(self.panes[self.active].side);
        let frame = &mut self.frame;
        frame.fill(Rect::new(0, HEADER, WIDTH, view.h), rgb(0x151f32));
        frame.fill(Rect::new(WIDTH - 1, HEADER, 1, view.h), rgb(0x41536d));
        let ink = chrome::button(frame, LIBRARY, true);
        frame.text((38, LIBRARY.y + 8), "+ LIBRARY", Font::Label, rgb(ink));
        let ink = chrome::button(frame, COLLAPSE, false);
        frame.text((168, COLLAPSE.y + 8), "<<", Font::Label, rgb(ink));
        let title = format!("DEVICES ({})", placement.devices().count());
        frame.text((12, HEADER + 57), &title, Font::Label, rgb(0xeaf0f9));
        let limit = bar.limit(placement, frame.height);
        bar.first = bar.first.min(limit);
        let visible = Sidebar::capacity(frame.height);
        if limit > 0 {
            let track = view.bottom() - TOP;
            let thumb = (track * visible as i32 / (visible + limit) as i32).max(8);
            let y = TOP + (track - thumb) * bar.first as i32 / limit as i32;
            frame.fill(Rect::new(WIDTH - 5, y, 3, thumb), rgb(0x7392ad));
        }
        for (i, row) in bar.visible(placement, frame.height, limit).enumerate() {
            let y = TOP + i as i32 * ROW;
            let (name, count, folded) = match row {
                Row::Racks => ("Racks", placement.racks.len(), bar.racks_closed),
                Row::Free => (
                    "Free devices",
                    placement.layers.len() - placement.racks.len(),
                    bar.free_closed,
                ),
                Row::Rack(j) => (
                    self.names[j].as_str(),
                    placement.racks[j].devices.len(),
                    bar.folded.contains(&j),
                ),
                Row::Unit(d) => {
                    let selected = self.selected == Some(d);
                    if selected {
                        frame.bevel(
                            Rect::new(6, y + 1, 186, 28),
                            rgb(0xffce68),
                            rgb(0x354158),
                            rgb(0xffce68),
                        );
                    }
                    let Device::Native(_, model) = d else {
                        continue;
                    };
                    library::icon(frame, (33, y + 7), model);
                    let label = self.wiring.bay.name(d);
                    let ink = if selected { 0xffda83 } else { 0xd1deec };
                    frame.text((65, y + 7), &label, Font::Label, rgb(ink));
                    continue;
                }
            };
            let rack = matches!(row, Row::Rack(_));
            let x = if rack { 20 } else { 9 };
            if !rack {
                frame.fill(Rect::new(1, y, WIDTH - 7, ROW - 1), rgb(0x213149));
            }
            frame.text(
                (x, y + 7),
                if folded { ">" } else { "v" },
                Font::Label,
                rgb(0x57ddcc),
            );
            let font = if name.len() > 15 {
                Font::Point
            } else {
                Font::Label
            };
            let dy = if matches!(font, Font::Point) { 11 } else { 7 };
            frame.text((x + 15, y + dy), name, font, rgb(0xe4ebf6));
            let count = count.to_string();
            frame.text(
                (184 - Font::Label.width(&count), y + 7),
                &count,
                Font::Label,
                rgb(0x98b7d1),
            );
        }
        frame.set_clip(frame.bounds());
    }
}
