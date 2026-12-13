use super::{cords, rear::segment_distance, App, Hit, Selection, TablePanel, View};
use crate::{
    commands::{Chord, CTRL, ENTER, ESC},
    layout::{p, Camera, Viewport, P},
    selection::Rect,
    text_input::{TextField, TextInput},
};
use wirebay::document::{
    inventory::{metres_value, parse_metres},
    multipair::Multipair,
};

pub const MULTIPAIR_WIDTH: i32 = 760;
pub const MULTIPAIR_ACTIONS: [&str; 5] =
    ["Monter", "Descendre", "Couleur", "Dissocier", "Appliquer"];

pub struct MultEditor {
    pub id: u32,
    pub pair: Multipair,
    pub(crate) fields: [TextInput; 3],
    pub field: Option<usize>,
}

pub struct MultPanel {
    pub editor: Option<MultEditor>,
    pub offset: usize,
    pub selected: usize,
    pub notice: String,
}

impl MultPanel {
    fn new(editor: Option<MultEditor>) -> Self {
        Self {
            editor,
            offset: 0,
            selected: 0,
            notice: String::new(),
        }
    }

    pub fn fields(panel: &TablePanel) -> [Viewport; 3] {
        let w = panel.list.width / 4;
        std::array::from_fn(|i| Viewport {
            x: panel.list.x + (if i == 0 { 0 } else { i + 1 }) as i32 * w,
            y: panel.bounds.bottom() - 61,
            width: w * if i == 0 { 2 } else { 1 } - 4,
            height: 22,
        })
    }

    pub(crate) fn text_area(panel: &TablePanel, field: usize) -> Viewport {
        let area = Self::fields(panel)[field];
        Viewport {
            x: area.x + 42,
            y: area.y + 6,
            width: area.width - 50,
            height: 14,
        }
    }

    fn set_row(&mut self, row: usize, total: usize, capacity: usize) {
        self.selected = row.min(total.saturating_sub(1));
        self.offset = self
            .offset
            .clamp(self.selected.saturating_sub(capacity - 1), self.selected);
    }

    fn row_count(&self, assemblies: usize) -> usize {
        self.editor
            .as_ref()
            .map_or(assemblies, |editor| editor.pair.lanes.len())
    }
}

impl MultEditor {
    fn new(id: u32, pair: Multipair) -> Self {
        Self {
            id,
            fields: [
                TextInput::new(pair.name.clone(), 48, false),
                TextInput::new(pair.lanes.len().to_string(), 3, false),
                TextInput::new(
                    pair.length_mm.map(metres_value).unwrap_or_default(),
                    14,
                    false,
                ),
            ],
            pair,
            field: None,
        }
    }

    fn resize(&mut self) -> Result<(), &'static str> {
        let capacity = self.fields[1]
            .value
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (2..=256).contains(n))
            .ok_or("Capacité physique de 2 à 256 voies")?;
        if self.pair.lanes.iter().skip(capacity).any(Option::is_some) {
            return Err("Déplacer les voies affectées avant de réduire la capacité");
        }
        self.pair.lanes.resize(capacity, None);
        Ok(())
    }

    fn finish(&mut self) -> Result<Multipair, &'static str> {
        self.resize()?;
        let mm = self.fields[2].value.trim();
        self.pair.length_mm = if mm.is_empty() {
            None
        } else {
            Some(parse_metres(mm).ok_or("Longueur positive en mètres (trois décimales)")?)
        };
        self.pair.name = self.fields[0].value.trim().to_owned();
        Ok(self.pair.clone())
    }
}

pub(crate) struct RibbonTransition {
    start: std::time::Instant,
    pub expires: std::time::Instant,
    pub releasing: bool,
    pub pair: Multipair,
    pub id: u32,
}

impl RibbonTransition {
    pub fn progress(&self) -> f64 {
        let t = (self.start.elapsed().as_secs_f64() / 0.3).min(1.);
        let smooth = t * t * (3. - 2. * t);
        if self.releasing {
            1. - smooth
        } else {
            smooth
        }
    }
}

impl App {
    pub(super) fn open_multipairs(&mut self) {
        self.multipair_panel = Some(MultPanel::new(None));
    }

    pub(crate) fn selected_multipair(&self) -> Option<(u32, &Multipair)> {
        let selected = match &self.sel {
            Selection::Cable(id) => return self.doc.multipair_for(*id),
            Selection::Group(ids) => ids,
            _ => return None,
        };
        let (id, pair) = self.doc.multipair_for(*selected.first()?)?;
        (pair.member_ids().filter(|id| selected.contains(id)).count() == selected.len())
            .then_some((id, pair))
    }

    pub(super) fn assemble_selection(&mut self) {
        let result = (|| {
            let id = self.doc.next_multipair()?;
            let mut pair = self.doc.propose_multipair(&self.selected_ids())?;
            pair.name = format!("MP{id:02}");
            self.edit_multipair(id, Some(pair))?;
            Ok::<_, String>(id)
        })();
        match result {
            Ok(id) => {
                self.focus_multipair(id);
                self.start_ribbon_transition(id, self.doc.multipairs()[&id].clone(), false);
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn dissolve_selection(&mut self) {
        if let Some((id, _)) = self.selected_multipair() {
            if let Err(error) = self.dissolve_multipair(id) {
                self.status = error;
            }
        }
    }

    fn dissolve_multipair(&mut self, id: u32) -> Result<(), String> {
        let pair = self
            .doc
            .multipairs()
            .get(&id)
            .ok_or("Multipaire absent")?
            .clone();
        self.edit_multipair(id, None)?;
        self.start_ribbon_transition(id, pair, true);
        self.status = format!("MP{id:02} dissocié / voies toujours câblées");
        Ok(())
    }

    fn start_ribbon_transition(&mut self, id: u32, pair: Multipair, releasing: bool) {
        if self.preferences.effects {
            let start = std::time::Instant::now();
            self.ribbon_transition = Some(RibbonTransition {
                start,
                expires: start + std::time::Duration::from_millis(300),
                releasing,
                pair,
                id,
            });
        } else {
            self.ribbon_transition = None;
        }
    }

    pub(super) fn open_multipair(&mut self) {
        if let Some((id, pair)) = self.selected_multipair() {
            self.multipair_panel = Some(MultPanel::new(Some(MultEditor::new(id, pair.clone()))));
        }
    }

    fn multipair_action(&mut self, action: usize) {
        let state = self.multipair_panel.as_mut().unwrap();
        let Some(editor) = &mut state.editor else {
            let Some((&id, pair)) = self.doc.multipairs().iter().nth(state.selected) else {
                return;
            };
            if action == 4 {
                self.multipair_panel =
                    Some(MultPanel::new(Some(MultEditor::new(id, pair.clone()))));
            } else if action == 3 {
                self.focus_multipair(id);
            }
            return;
        };
        state.notice.clear();
        let rows = TablePanel::new(self.width, self.height, MULTIPAIR_WIDTH).rows();
        match action {
            0 | 1 => {
                if let Err(error) = editor.resize() {
                    state.notice = error.into();
                    return;
                }
                let index = state.selected.min(editor.pair.lanes.len() - 1);
                let next = if action == 0 {
                    index.saturating_sub(1)
                } else {
                    (index + 1).min(editor.pair.lanes.len() - 1)
                };
                let total = editor.pair.lanes.len();
                editor.pair.lanes.swap(index, next);
                state.set_row(next, total, rows);
            }
            2 => {
                editor.pair.color = match editor.pair.color {
                    None => Some(0),
                    Some(i) if i + 1 < crate::document::Cable::COLOR_COUNT => Some(i + 1),
                    _ => None,
                }
            }
            3 | 4 => {
                let id = editor.id;
                if action == 3 && !self.doc.multipairs().contains_key(&id) {
                    return;
                }
                let result = if action == 3 {
                    self.dissolve_multipair(id)
                } else {
                    editor
                        .finish()
                        .map_err(str::to_owned)
                        .and_then(|pair| self.edit_multipair(id, Some(pair)))
                };
                match result {
                    Ok(()) if action == 4 => {
                        let state = self.multipair_panel.as_mut().unwrap();
                        state.notice = "Multipaire mis à jour".into();
                    }
                    Ok(()) => {
                        self.multipair_panel = None;
                        self.reset_edit();
                    }
                    Err(error) => self.multipair_panel.as_mut().unwrap().notice = error,
                }
            }
            _ => (),
        }
    }

    pub(super) fn focus_multipair(&mut self, id: u32) {
        let Some(pair) = self.doc.multipairs().get(&id) else {
            return;
        };
        for cable in pair.member_ids().filter_map(|id| self.doc.cables.get(&id)) {
            self.unfolded.insert(cable.a.unit);
            self.unfolded.insert(cable.b.unit);
        }
        self.multipair_panel = None;
        self.matrix = None;
        if self.view != View::Rear {
            if let Some(pane) = self
                .split
                .and_then(|_| self.panes.iter().position(|&face| face == View::Rear))
            {
                self.activate_pane(pane);
            } else {
                self.activate(View::Rear);
            }
        }
        self.select_multipair(id);
    }

    pub(super) fn select_multipair(&mut self, id: u32) {
        let Some(pair) = self.doc.multipairs().get(&id) else {
            return;
        };
        let selected = pair
            .member_ids()
            .filter(|id| self.doc.cables.contains_key(id))
            .collect();
        let status = format!(
            "MP{id:02} / {} / {} sur {} voies / F3 : propriétés",
            pair.name,
            pair.connected(&self.doc),
            pair.lanes.len()
        );
        self.set_cables(selected, false);
        self.status = status;
    }

    pub(super) fn multipair_press(&mut self, button: u8, at: P, extend: bool) {
        let panel = TablePanel::new(self.width, self.height, MULTIPAIR_WIDTH);
        let state = self.multipair_panel.as_mut().unwrap();
        let total = state.row_count(self.doc.multipairs().len());
        if panel.list.contains(at) && matches!(button, 4 | 5) {
            if button == 4 {
                state.offset = state.offset.saturating_sub(3);
            } else {
                state.offset = (state.offset + 3).min(total.saturating_sub(panel.rows()));
            }
        } else if button == 1 {
            if panel.close.contains(at) || !panel.bounds.contains(at) {
                self.multipair_panel = None;
            } else if let Some(action) = panel.actions.iter().position(|v| v.contains(at)) {
                self.multipair_action(action);
            } else if let Some(index) = MultPanel::fields(&panel)
                .iter()
                .position(|v| v.contains(at))
            {
                if let Some(editor) = &mut state.editor {
                    editor.field = Some(index);
                    self.begin_text_selection(
                        TextField::Multipair(index),
                        MultPanel::text_area(&panel, index),
                        at,
                        extend,
                    );
                }
            } else if panel.list.contains(at) {
                if let Some(editor) = &mut state.editor {
                    editor.field = None;
                    if let Err(error) = editor.resize() {
                        state.notice = error.into();
                    }
                }
                let row = ((at.y as i32 - panel.list.y) / TablePanel::ROW) as usize;
                if row < panel.rows() {
                    state.set_row(
                        state.offset + row,
                        state.row_count(self.doc.multipairs().len()),
                        panel.rows(),
                    );
                }
            }
        }
    }

    pub(super) fn reverse_lane(&mut self) {
        let state = self.multipair_panel.as_mut().unwrap();
        let Some(editor) = &mut state.editor else {
            return;
        };
        if let Some(Some(lane)) = editor.pair.lanes.get_mut(state.selected) {
            let defaults = (editor.pair.left, editor.pair.right);
            let (a, b) = lane.plugs.unwrap_or(defaults);
            lane.reversed = !lane.reversed;
            lane.plugs = ((b, a) != defaults).then_some((b, a));
            state.notice = "Voie inversée A/B".into();
        }
    }

    #[cfg(test)]
    pub(crate) fn ribbons(&self) -> impl Iterator<Item = Ribbon> + '_ {
        self.ribbons_for_camera(self.camera_for(View::Rear))
    }

    pub(crate) fn ribbons_for_camera<'a>(
        &'a self,
        camera: &'a Camera,
    ) -> impl Iterator<Item = Ribbon> + 'a {
        let releasing = self.ribbon_transition.as_ref().filter(|t| t.releasing);
        self.doc
            .multipairs()
            .iter()
            .map(|(&id, pair)| (id, pair))
            .chain(releasing.map(|t| (t.id, &t.pair)))
            .filter_map(move |(id, pair)| self.ribbon_for(id, pair, camera))
    }

    pub(super) fn multipair_hit(&self, at: P, camera: &Camera) -> Option<Hit> {
        if !camera.viewport.contains(at) {
            return None;
        }
        let selected = self.selected_multipair().map(|(id, _)| id);
        let mut trunk: Option<(u32, f64)> = None;
        let mut branch: Option<(u32, f64)> = None;
        let nearest = |best: &mut Option<(u32, f64)>, id, distance, radius| {
            if distance <= radius && best.is_none_or(|(_, previous)| distance < previous) {
                *best = Some((id, distance));
            }
        };
        // The hit region includes the displayed outline and selected halo.
        let edge = camera.zoom.round().max(1.);
        let lane_radius = (f64::from(crate::layout::cable_body_width(
            self.preferences.cable_thickness,
            camera.zoom,
            true,
        )) / 2.
            + 2. * edge)
            .max(5.);
        for ribbon in self.ribbons_for_camera(camera) {
            if let Some(transition) = self
                .ribbon_transition
                .as_ref()
                .filter(|t| t.id == ribbon.id && t.progress() < 1.)
            {
                for lane in &ribbon.branches {
                    let path = ribbon.animated_lane_path(
                        lane.2,
                        camera,
                        self.preferences.cable_slack,
                        transition.progress(),
                    );
                    for pair in path.windows(2) {
                        nearest(
                            &mut branch,
                            lane.0,
                            segment_distance(at, pair[0], pair[1]),
                            lane_radius,
                        );
                    }
                }
                continue;
            }
            let picked = selected == Some(ribbon.id);
            let edge = (camera.zoom.round() as u32).max(1);
            let width = Ribbon::trunk_width(camera.zoom, picked)
                + crate::layout::logical_stroke(
                    f64::from(self.preferences.cable_thickness.saturating_sub(2)),
                    camera.zoom,
                    0,
                );
            let radius = f64::from(width) / 2. + f64::from(edge * if picked { 2 } else { 1 });
            let distance = segment_distance(at, ribbon.start, ribbon.end);
            nearest(&mut trunk, ribbon.id, distance, radius);
            if trunk.is_none() {
                for (id, _, left, right) in ribbon.fanouts() {
                    for line in [left, right] {
                        for pair in line.windows(2) {
                            nearest(
                                &mut branch,
                                id,
                                segment_distance(at, pair[0], pair[1]),
                                lane_radius,
                            );
                        }
                    }
                }
            }
        }
        trunk
            .map(|(id, _)| Hit::Ribbon(id))
            .or_else(|| branch.map(|(id, _)| Hit::Cable(id)))
    }

    fn ribbon_for(&self, id: u32, pair: &Multipair, camera: &Camera) -> Option<Ribbon> {
        let blocks = &self.layout.blocks;
        let mut center_a = p(0., 0.);
        let mut center_b = p(0., 0.);
        let branches: Vec<_> = pair
            .lanes
            .iter()
            .flatten()
            .filter_map(|lane| {
                let cable = self.doc.cables.get(&lane.cable)?;
                if self.folded_owner(cable.a.unit).is_some()
                    || self.folded_owner(cable.b.unit).is_some()
                    || !self.unfolded.contains(&cable.a.unit)
                        && !self.unfolded.contains(&cable.b.unit)
                {
                    return None;
                }
                let (a, b) = if lane.reversed {
                    (&cable.b, &cable.a)
                } else {
                    (&cable.a, &cable.b)
                };
                let (from, from_direction) = self.layout.terminal(a);
                let (to, to_direction) = self.layout.terminal(b);
                let exit_a = from + from_direction * 12.;
                let exit_b = to + to_direction * 12.;
                center_a = center_a + exit_a;
                center_b = center_b + exit_b;
                Some((lane.cable, lane.reversed, [from, exit_a, exit_b, to]))
            })
            .collect();
        if branches.is_empty() {
            return None;
        }
        let count = branches.len() as f64;
        let dock = |t| (center_a + (center_b - center_a) * t) * (1. / count);
        let clear = |a, b, own_panel| {
            !blocks
                .iter()
                .filter(|(unit, _)| Some(**unit) != own_panel)
                .any(|(_, block)| {
                    let rect = Rect {
                        a: block.pos + p(0.5, 0.5),
                        b: block.pos + block.size - p(0.5, 0.5),
                    };
                    rect.intersects_segment(a, b)
                })
        };
        let direction = center_b - center_a;
        let normal = if direction.x.abs() >= direction.y.abs() {
            p(0., 1.)
        } else {
            p(1., 0.)
        };
        let (mut start, mut end) = (dock(0.30), dock(0.70));
        if (end - start).x.hypot((end - start).y) < 1. {
            let center = dock(0.50);
            start = center - p(24., 0.);
            end = center + p(24., 0.);
        }
        // Prefer a fully clear placement, then a clear trunk, then the
        // central placement. A valid assembly always retains its fan-out.
        let mut clear_trunk = None;
        let mut clear_fanout = None;
        for offset in [0., 24., -24., 48., -48., 96., -96., 144., -144.] {
            let (start, end) = (start + normal * offset, end + normal * offset);
            if !clear(start, end, None) {
                continue;
            }
            clear_trunk.get_or_insert((start, end));
            if branches
                .iter()
                .all(|(id, reversed, [a, exit_a, exit_b, b])| {
                    let cable = &self.doc.cables[id];
                    let (left, right) = if *reversed {
                        (cable.b.unit, cable.a.unit)
                    } else {
                        (cable.a.unit, cable.b.unit)
                    };
                    clear(*a, *exit_a, Some(left))
                        && clear(*exit_a, start, Some(left))
                        && clear(end, *exit_b, Some(right))
                        && clear(*exit_b, *b, Some(right))
                })
            {
                clear_fanout = Some((start, end));
                break;
            }
        }
        let (start, end) = clear_fanout.or(clear_trunk).unwrap_or((start, end));
        Some(Ribbon {
            id,
            color: pair.color,
            capacity: pair.lanes.len(),
            branches: branches
                .into_iter()
                .map(|(id, reversed, points)| (id, reversed, points.map(|at| camera.screen(at))))
                .collect(),
            start: camera.screen(start),
            end: camera.screen(end),
        })
    }

    pub(super) fn multipair_key(&mut self, chord: Chord, sym: u32) {
        let state = self.multipair_panel.as_mut().unwrap();
        let total = state.row_count(self.doc.multipairs().len());
        let rows = TablePanel::new(self.width, self.height, MULTIPAIR_WIDTH).rows();
        let key = chord.key();
        match key {
            ESC => {
                if let Some(editor) = state
                    .editor
                    .as_mut()
                    .filter(|editor| editor.field.is_some())
                {
                    editor.field = None;
                } else {
                    self.multipair_panel = None;
                }
            }
            ENTER => self.multipair_action(4),
            0xff52 | 0xff54 => {
                if chord.modifiers() == CTRL {
                    self.multipair_action(usize::from(key == 0xff54));
                } else {
                    if let Some(editor) = &mut state.editor {
                        editor.field = None;
                    }
                    let row = if key == 0xff52 {
                        state.selected.saturating_sub(1)
                    } else {
                        state.selected + 1
                    };
                    state.set_row(row, total, rows);
                }
            }
            0xff09 => {
                if let Some(editor) = &mut state.editor {
                    editor.field = match editor.field {
                        Some(2) => None,
                        previous => Some(previous.map_or(0, |field| field + 1)),
                    };
                }
            }
            0x72 if state
                .editor
                .as_ref()
                .is_some_and(|editor| editor.field.is_none()) =>
            {
                self.reverse_lane();
            }
            _ => {
                let Some(editor) = &mut state.editor else {
                    return;
                };
                let Some(field) = editor.field else {
                    return;
                };
                editor.fields[field].key(chord, sym);
            }
        }
    }
}

pub(crate) struct Ribbon {
    pub id: u32,
    pub branches: Vec<(u32, bool, [P; 4])>,
    pub color: Option<usize>,
    pub capacity: usize,
    pub start: P,
    pub end: P,
}

impl Ribbon {
    pub fn trunk_width(zoom: f64, selected: bool) -> u32 {
        let width = if selected { 10. } else { 8. };
        ((width * zoom).round() as u32).max(5)
    }

    pub fn fanouts(&self) -> impl Iterator<Item = (u32, bool, [P; 3], [P; 3])> + '_ {
        self.branches
            .iter()
            .map(|&(id, reversed, [a, exit_a, exit_b, b])| {
                (id, reversed, [a, exit_a, self.start], [self.end, exit_b, b])
            })
    }

    pub fn animated_lane_path(
        &self,
        [from, exit_a, exit_b, to]: [P; 4],
        camera: &Camera,
        slack: u8,
        progress: f64,
    ) -> [P; cords::SAMPLES] {
        let direction = |exit: P, at: P| (exit - at) * (1. / (12. * camera.zoom));
        let original = cords::cord_world(
            camera.world(from),
            direction(exit_a, from),
            camera.world(to),
            direction(exit_b, to),
            slack,
        )
        .map(|point| camera.screen(point));
        let ribbon = [from, exit_a, self.start, self.end, exit_b, to];
        let (_, length) = cords::on_path(&ribbon, 0., false);
        std::array::from_fn(|i| {
            let target = cords::on_path(
                &ribbon,
                length * i as f64 / (cords::SAMPLES - 1) as f64,
                false,
            )
            .0;
            original[i] + (target - original[i]) * progress
        })
    }
}

#[test]
fn direct_conversion_and_dissociation_keep_connections_and_stock() {
    use crate::{
        commands::Command,
        document::{Definition, Document, End, Role},
    };
    let mut doc = Document::empty();
    let a = doc.install_patchbay(4).unwrap();
    let b = doc.install_patchbay(4).unwrap();
    let mut device = Definition::new("Effet XLR");
    device.add_series("IN", 1, Role::Input, "XLRF").unwrap();
    let c = doc.install("fx", "Effet XLR".into(), device).unwrap();
    let destination = [End::new(b, "rear-bottom-1"), End::new(c, "user-1")];
    let ids = (1..=2)
        .zip(destination)
        .map(|(n, target)| {
            doc.connect(End::new(a, format!("rear-top-{n}")), target)
                .unwrap()
        })
        .collect();
    let mut app = App::with_document(1024, 600, doc);
    let links = app.doc.cables.clone();
    app.set_cables(ids, false);
    app.execute(Command::AssembleMultipair);
    assert_eq!(app.doc.multipairs().len(), 1);
    if app.preferences.effects {
        assert!(app.ribbon_transition.as_ref().is_some_and(|t| !t.releasing));
    }
    assert!(matches!(
        app.doc.multipairs().values().next().unwrap().spec().ends,
        wirebay::document::inventory::CableEnds::MixedMultipair(_)
    ));
    assert_eq!(app.unfolded.len(), 3);
    assert!(app.multipair_panel.is_none());
    assert_eq!(
        app.doc
            .inventory()
            .rows
            .values()
            .map(|q| q.rear)
            .sum::<u32>(),
        1
    );
    app.execute(Command::DissolveMultipair);
    if app.preferences.effects {
        assert!(app.ribbon_transition.as_ref().is_some_and(|t| t.releasing));
    }
    assert_eq!(
        app.doc
            .inventory()
            .rows
            .values()
            .map(|q| q.rear)
            .sum::<u32>(),
        2
    );
    assert_eq!(app.doc.cables, links);
    app.undo(false);
    assert!(app.ribbon_transition.is_none());
    assert_eq!(app.doc.multipairs().len(), 1);
    app.undo(false);
    assert!(app.doc.multipairs().is_empty());
}

#[test]
fn two_deployed_multipairs_keep_their_own_ribbons_after_selection_and_reopen() {
    use crate::{
        app::BoxSelection,
        commands::Command,
        document::{Document, End},
        selection::Rect,
    };
    let mut doc = Document::empty();
    let units: Vec<_> = (0..4).map(|_| doc.install_patchbay(3).unwrap()).collect();
    let mut groups = Vec::new();
    for bays in units.as_chunks::<2>().0 {
        groups.push(
            (1..=2)
                .map(|n| {
                    doc.connect(
                        End::new(bays[0], format!("rear-bottom-{n}")),
                        End::new(bays[1], format!("rear-top-{n}")),
                    )
                    .unwrap()
                })
                .collect(),
        );
    }
    let mut app = App::with_document(1024, 600, doc);
    for (i, &id) in units.iter().enumerate() {
        let block = app.layout.blocks.get_mut(&id).unwrap();
        block.pos = p(
            ((i % 2) * 70 + (i / 2) * 750) as f64,
            ((i % 2) * 340) as f64,
        );
    }
    app.unfolded.extend(units.iter().copied());
    app.overview();
    assert_eq!(app.rear_geometry().paths.len(), 4);
    for ids in groups {
        app.set_cables(ids, false);
        app.execute(Command::AssembleMultipair);
    }
    app.sel = Selection::None;
    assert_eq!(app.ribbons().count(), 2);
    let ribbon = app.ribbons().last().unwrap();
    let ribbon_ids: std::collections::BTreeSet<_> =
        ribbon.branches.iter().map(|lane| lane.0).collect();
    let center = (ribbon.start + ribbon.end) * 0.5;
    app.finish_canvas_box(
        Rect {
            a: center - p(4., 4.),
            b: center + p(4., 4.),
        },
        BoxSelection::Replace,
    );
    assert_eq!(app.selected_ids(), ribbon_ids);
    app.sel = Selection::None;
    let ribbon = app.ribbons().last().unwrap();
    let camera = app.camera_for(View::Rear);
    let lane = ribbon.branches[0].2;
    let initial = ribbon.animated_lane_path(lane, camera, app.preferences.cable_slack, 0.);
    let final_path = ribbon.animated_lane_path(lane, camera, app.preferences.cable_slack, 1.);
    assert_eq!(initial[0], lane[0]);
    assert_eq!(initial[cords::SAMPLES - 1], lane[3]);
    assert_eq!(final_path[0], lane[0]);
    assert_eq!(final_path[cords::SAMPLES - 1], lane[3]);
    assert_ne!(initial[cords::SAMPLES / 2], final_path[cords::SAMPLES / 2]);
    assert!(app.rear_geometry().paths.is_empty());
    app.undo(false);
    assert_eq!(app.rear_geometry().paths.len(), 2);
    app.undo(true);
    assert!(app.rear_geometry().paths.is_empty());
    let mut reopened =
        App::from_project(1024, 600, "multipaires.wirebay.json".into(), app.project());
    assert_eq!(reopened.ribbons().count(), 2);
    reopened.unfolded.remove(&units[0]);
    reopened.unfolded.remove(&units[1]);
    assert_eq!(reopened.ribbons().count(), 1);
    let remaining: std::collections::BTreeSet<_> = reopened
        .ribbons()
        .next()
        .unwrap()
        .branches
        .iter()
        .map(|lane| lane.0)
        .collect();
    reopened.preferences.effects = false;
    reopened.set_cables(remaining.clone(), false);
    reopened.execute(Command::DissolveMultipair);
    assert!(reopened.ribbon_transition.is_none());
    assert_eq!(reopened.doc.multipairs().len(), 1);
    reopened.undo(false);
    assert_eq!(reopened.doc.multipairs().len(), 2);
    reopened.set_cables(
        std::collections::BTreeSet::from([*remaining.iter().next().unwrap()]),
        false,
    );
    reopened.execute(Command::AssembleMultipair);
    assert_eq!(reopened.doc.multipairs().len(), 2);
    assert!(reopened.ribbon_transition.is_none());
}
