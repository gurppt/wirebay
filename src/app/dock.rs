//! Side panels share commands and reserve space in the cameras.
use super::{App, Drag, Selection};
use crate::{
    commands::{character, Chord, Command, ENTER, ESC},
    layout::{Viewport, FOOT, HEADER, P, SIDEBAR},
};
pub(crate) use wirebay::document::project::DockTab;
pub(crate) const RAIL: i32 = 20;
pub(crate) const TAB_H: i32 = 61;
pub(crate) const DOCK_ROW: i32 = 25;
pub(crate) const TABS: [(DockTab, &str); 4] = [
    (DockTab::View, "Vue"),
    (DockTab::Studio, "Studio"),
    (DockTab::Colors, "Couleurs"),
    (DockTab::Item, "Objet"),
];
pub(crate) const FIELDS: [&str; 4] = ["Installation", "Ingénieur", "Lieu", "Notes"];

impl App {
    pub fn left_width(&self) -> i32 {
        if self.dock.left {
            SIDEBAR
        } else {
            RAIL
        }
    }
    pub fn canvas_area(&self) -> Viewport {
        let mut area = Viewport::studio(self.width, self.height);
        area.x = self.left_width();
        let spare = (self.width - area.x - RAIL - 96).max(0);
        let panel = if self.dock.open {
            self.dock.width.min(spare)
        } else {
            0
        };
        area.width = (self.width - area.x - RAIL - panel).max(1);
        area
    }
    pub(crate) fn dock_actions(&self) -> &'static [Command] {
        use Command::*;
        match self.dock.tab {
            DockTab::View => &[
                ToggleGrid,
                ToggleLinks,
                ToggleBridges,
                ToggleIds,
                ToggleConnectorIcons,
                FoldLinks,
                ToggleFrontFocus,
            ],
            DockTab::Colors => &[CycleColor, Preferences],
            DockTab::Item => match self.sel {
                Selection::Units(_)
                    if self
                        .frame_target
                        .is_some_and(|id| self.frames.contains_key(&id)) =>
                {
                    &[
                        FoldFrame,
                        RenameFrame,
                        ColorFrame,
                        LockFrame,
                        AddFrameMembers,
                        RemoveFrameMembers,
                        DissolveFrame,
                        AlignLeft,
                        AlignRight,
                        AlignCenter,
                        DistributeX,
                        DistributeY,
                    ]
                }
                Selection::Units(_) => &[
                    CreateFrame,
                    AlignLeft,
                    AlignRight,
                    AlignCenter,
                    DistributeX,
                    DistributeY,
                ],
                Selection::Unit(_) => &[EditModule, Rotate, CycleColor],
                Selection::Group(_) | Selection::Cable(_) => {
                    &[CableProps, EditMultipair, GoCableSource, GoCableDestination]
                }
                _ => &[],
            },
            DockTab::Studio => &[],
        }
    }
    pub(crate) fn dock_press(&mut self, button: u8, s: P) -> bool {
        let x = s.x as i32;
        let y = s.y as i32;
        if !(HEADER..self.height - FOOT).contains(&y) {
            return false;
        }
        if x >= self.width - RAIL {
            if button == 1 {
                if let Some(&(tab, _)) = TABS.get(((y - HEADER) / TAB_H) as usize) {
                    self.dock.open = !self.dock.open || self.dock.tab != tab;
                    self.dock.tab = tab;
                    self.update_viewports();
                }
            }
            return true;
        }
        let edge = self.canvas_area().right();
        if self.dock.open && x >= edge {
            if button == 1 {
                if x < edge + 5 {
                    self.drag = Some(Drag::Dock(self.dock.width));
                } else if self.dock.tab == DockTab::Colors
                    && (HEADER + 111..HEADER + 130).contains(&y)
                {
                    let slot = self.dock_palette().position(|(area, _)| area.contains(s));
                    if let Some(slot) = slot {
                        self.apply_module_color(slot);
                    }
                } else if y >= HEADER + 30 {
                    let row = ((y - HEADER - 30) / DOCK_ROW) as usize;
                    if self.dock.tab == DockTab::Studio && row < 4 {
                        self.studio_edit = Some((row, self.dock.studio[row].clone()));
                    } else if let Some(&cmd) = self.dock_actions().get(row) {
                        self.execute(cmd);
                    }
                }
            }
            return true;
        }
        false
    }

    pub(crate) fn dock_palette(&self) -> impl Iterator<Item = (Viewport, u32)> + '_ {
        let x = self.canvas_area().right() + 9;
        let width = ((self.width - RAIL - x - 6) / 10).max(1);
        self.preferences
            .devices
            .iter()
            .enumerate()
            .map(move |(i, &color)| {
                (
                    Viewport {
                        x: x + i as i32 * width,
                        y: HEADER + 111,
                        width: width - 1,
                        height: 19,
                    },
                    color,
                )
            })
    }
    pub(crate) fn studio_key(&mut self, chord: Chord, sym: u32) {
        let Some((field, text)) = self.studio_edit.as_mut() else {
            return;
        };
        match chord.key() {
            ESC => self.studio_edit = None,
            ENTER => {
                self.dock.studio[*field] = std::mem::take(text);
                self.studio_edit = None;
            }
            0xff08 => {
                text.pop();
            }
            _ => {
                if let Some(c) = character(sym).filter(|_| text.chars().count() < 120) {
                    text.push(c);
                }
            }
        }
    }
}

#[test]
fn both_panels_share_the_split_area_and_remember_the_active_tab() {
    use crate::{app::SplitAxis, document::Document, layout::p};
    let mut app = App::with_document(1024, 600, Document::empty());
    let width = app.canvas_area().width;
    app.execute(Command::ToggleParc);
    assert_eq!(app.canvas_area().width, width + SIDEBAR - RAIL);
    let s = p(1013., f64::from(HEADER + TAB_H + 5));
    app.press(1, s, false, false);
    assert_eq!(app.dock.tab, DockTab::Studio);
    app.set_split(Some(SplitAxis::SideBySide));
    let right = app.canvas_area().right();
    assert_eq!(app.front_camera.viewport.right(), right);
    app.press(1, p(f64::from(right + 1), 190.), false, false);
    app.motion(p(780., 190.));
    app.release();
    assert_eq!(app.dock.width, 224);
    app.press(1, s, false, false);
    assert!(!app.dock.open);
    app.execute(Command::ToggleDock);
    assert!(app.dock.open);
    assert_eq!(app.project().layout.dock.width, 224);
}
