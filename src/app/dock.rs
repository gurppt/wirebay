//! Side panels share commands and reserve space in the cameras.
use super::{App, Drag, Selection};
use crate::{
    commands::{Chord, Command, CTRL, ENTER, ESC, SHIFT},
    layout::{Viewport, FOOT, HEADER, P, SIDEBAR},
    text_input::{TextField, TextInput, CELL},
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
                Selection::Frame(_) | Selection::Units(_)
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
                Selection::Frame(_) | Selection::Units(_) => &[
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
    pub(crate) fn studio_field(&self, row: usize) -> Viewport {
        let x = self.canvas_area().right() + 9;
        Viewport {
            x,
            y: HEADER + 30 + row as i32 * DOCK_ROW,
            width: self.width - RAIL - x - 6,
            height: if row == 3 { 104 } else { DOCK_ROW - 2 },
        }
    }

    pub(crate) fn commit_studio(&mut self) {
        if let Some((field, input)) = self.studio_edit.take() {
            self.dock.studio[field] = input.value;
        }
    }

    pub(crate) fn dock_press(&mut self, button: u8, s: P, extend: bool) -> bool {
        let x = s.x as i32;
        let y = s.y as i32;
        if !(HEADER..self.height - FOOT).contains(&y) {
            return false;
        }
        if x >= self.width - RAIL {
            if button == 1 {
                self.commit_studio();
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
                    if self.dock.tab == DockTab::Studio {
                        if let Some(row) =
                            (0..FIELDS.len()).find(|&r| self.studio_field(r).contains(s))
                        {
                            let area = self.studio_field(row);
                            if self
                                .studio_edit
                                .as_ref()
                                .is_none_or(|(field, _)| *field != row)
                            {
                                self.commit_studio();
                                self.studio_edit = Some((
                                    row,
                                    TextInput::new(
                                        self.dock.studio[row].clone(),
                                        if row == 3 { 4096 } else { 120 },
                                        row == 3,
                                    ),
                                ));
                            }
                            self.begin_text_selection(
                                TextField::Studio(row),
                                Viewport {
                                    x: area.x + 4,
                                    y: area.y + 11,
                                    width: area.width - 8,
                                    height: area.height - 11,
                                },
                                s,
                                extend,
                            );
                        } else {
                            self.commit_studio();
                        }
                    } else {
                        let row = ((y - HEADER - 30) / DOCK_ROW) as usize;
                        if let Some(&cmd) = self.dock_actions().get(row) {
                            self.execute(cmd);
                        }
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
        let Some((field, _)) = self.studio_edit.as_ref() else {
            return;
        };
        let row = *field;
        if chord.key() == ESC {
            self.studio_edit = None;
        } else if (chord.key() == ENTER && (row != 3 || chord.modifiers() == CTRL))
            || matches!(chord.key(), 0xff09 | 0xfe20)
        {
            self.commit_studio();
            if matches!(chord.key(), 0xff09 | 0xfe20) {
                let next = (row + if chord.modifiers() & SHIFT == 0 { 1 } else { 3 }) % 4;
                self.studio_edit = Some((
                    next,
                    TextInput::new(
                        self.dock.studio[next].clone(),
                        if next == 3 { 4096 } else { 120 },
                        next == 3,
                    ),
                ));
            }
        } else if let Some(command @ (Command::SaveProject | Command::SaveProjectAs)) =
            self.keymap.lookup(chord, |_| true)
        {
            self.commit_studio();
            self.execute(command);
        } else {
            let columns = ((self.studio_field(row).width - 8) / CELL).max(1) as usize;
            let (_, input) = self.studio_edit.as_mut().unwrap();
            match chord.key() {
                0xff52 | 0xff54 if row == 3 => input.vertical(
                    columns,
                    chord.key() == 0xff54,
                    chord.modifiers() & SHIFT != 0,
                ),
                _ => {
                    input.key(chord, sym);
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

#[test]
fn studio_blur_and_save_keep_metadata_including_multiline_notes() {
    use crate::{document::Document, layout::p};
    let mut app = App::with_document(1024, 600, Document::empty());
    let path = std::env::temp_dir().join(format!("wirebay-studio-{}.json", std::process::id()));
    app.dock.open = true;
    app.dock.tab = DockTab::Studio;
    app.update_viewports();
    let focus = |app: &mut App, index| {
        let area = app.studio_field(index);
        app.press(
            1,
            p((area.x + 5).into(), (area.y + 16).into()),
            false,
            false,
        );
        app.release();
    };
    focus(&mut app, 0);
    app.studio_edit.as_mut().unwrap().1.insert("Session été");
    focus(&mut app, 1);
    app.studio_edit.as_mut().unwrap().1.insert("Ingénieure");
    focus(&mut app, 3);
    app.studio_edit.as_mut().unwrap().1.insert("Prise 1");
    app.dispatch_key(Chord::new(ENTER, 0), ENTER);
    app.studio_edit.as_mut().unwrap().1.insert("Idée 2");
    let project = app.project();
    project.save(&path, true).unwrap();
    let read = wirebay::document::project::Project::load(&path).unwrap();
    assert_eq!(
        read.layout.dock.studio,
        ["Session été", "Ingénieure", "", "Prise 1\nIdée 2"]
    );
    std::fs::remove_file(path).unwrap();
}
