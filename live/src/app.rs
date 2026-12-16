//! The egui app: the graph in the middle, the details of a task in a panel on the right.
//!
//! A click on a task selects it and highlights its cone, a click on the background clears it; a
//! highlight sent by the cli (`set_highlight`) wins while it is not empty, then the selection,
//! then the search box. The page only draws: the tasks to show and their order come from the cli.

use crate::card;
use crate::model::{self, Input, TaskGraph, TITLE_CHARS};
use crate::route;
use eframe::egui::{self, Color32, RichText};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_graphs::{
    set_layout_state, GraphChange, GraphView, LayoutHierarchicalOrientation, LayoutLayered,
    LayoutStateLayered, MetadataFrame, SettingsInteraction, SettingsNavigation, SettingsStyle,
};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

/// What the page tells the app.
pub enum Msg {
    Graph(Input),
    Highlight(HashSet<u64>),
}

thread_local! {
    static INBOX: RefCell<Vec<Msg>> = const { RefCell::new(Vec::new()) };
    static ALL: Cell<bool> = const { Cell::new(false) };
}

/// Queues a message for the app; it is taken on the next frame.
pub fn send(m: Msg) {
    INBOX.with(|i| i.borrow_mut().push(m));
}

/// Whether the closed tasks are asked for too; the page reads it to pick the url of the graph.
pub fn wants_all() -> bool {
    ALL.with(Cell::get)
}

/// The frames after a change of the tree in which the view is fitted to the screen, so that the
/// layout has settled when the fit is done.
const FIT_FRAMES: u8 = 5;

/// The fit looks at the centres of the cards only, so a graph of one card or a few close ones would
/// be zoomed until a card fills the page; the fit never zooms in beyond the real size of a card.
const MAX_FIT_ZOOM: f32 = 1.0;
/// the zoom per point of the mouse wheel, without a modifier key (the factor is `exp(delta * speed)`)
const WHEEL_ZOOM_SPEED: f32 = 0.002;

/// The knobs of the view, for a quick setup by hand; the defaults are what the page looked like
/// before they existed.
#[derive(Clone, Debug, PartialEq)]
struct Settings {
    /// Levels go top to bottom instead of left to right.
    vertical: bool,
    /// The gap between two levels, card edge to card edge.
    level_gap: f32,
    /// The gap between two cards of a level.
    row_gap: f32,
    card_w: f32,
    card_h: f32,
    title_chars: usize,
    wires: bool,
    corner: f32,
    stroke: f32,
    head: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            vertical: false,
            level_gap: 110.0,
            row_gap: 40.0,
            card_w: card::W,
            card_h: card::H,
            title_chars: TITLE_CHARS,
            wires: true,
            corner: 10.0,
            stroke: 1.0,
            head: 7.0,
        }
    }
}

impl Settings {
    /// Whether a change from `old` moves the cards, so the layout is made again.
    fn relayouts(&self, old: &Settings) -> bool {
        (
            self.vertical,
            self.level_gap,
            self.row_gap,
            self.card_w,
            self.card_h,
            self.title_chars,
        ) != (
            old.vertical,
            old.level_gap,
            old.row_gap,
            old.card_w,
            old.card_h,
            old.title_chars,
        )
    }
}

pub struct App {
    settings: Settings,
    input: Input,
    cli_highlight: HashSet<u64>,
    selected: Option<u64>,
    query: String,
    /// Hide the tasks the search does not find.
    filter: bool,
    /// The ids of the tasks the graph was built for.
    built_for: Vec<u64>,
    graph: TaskGraph,
    relayout: bool,
    fit_frames: u8,
    markdown: CommonMarkCache,
    /// The wires and the card positions they were routed for.
    wires: Vec<route::Wire>,
    wires_for: Vec<(u64, i32, i32)>,
}

fn shape(i: &Input) -> (Vec<u64>, Vec<(u64, u64)>) {
    (i.nodes.iter().map(|t| t.id).collect(), i.edges.clone())
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let input = Input::default();
        Self {
            settings: Settings::default(),
            graph: model::build(&input, TITLE_CHARS),
            input,
            cli_highlight: HashSet::new(),
            selected: None,
            query: String::new(),
            filter: false,
            built_for: Vec::new(),
            relayout: true,
            fit_frames: FIT_FRAMES,
            markdown: CommonMarkCache::default(),
            wires: Vec::new(),
            wires_for: Vec::new(),
        }
    }

    fn take_messages(&mut self) {
        let msgs: Vec<Msg> = INBOX.with(|i| std::mem::take(&mut *i.borrow_mut()));
        for m in msgs {
            match m {
                Msg::Graph(input) => {
                    if shape(&input) != shape(&self.input) {
                        self.fit_frames = FIT_FRAMES;
                    }
                    self.input = input;
                    self.rebuild();
                }
                Msg::Highlight(h) => self.cli_highlight = h,
            }
        }
    }

    /// The tasks drawn: all of them, or only those the search finds when the filter is on.
    fn shown(&self) -> Input {
        if self.filter && !self.query.trim().is_empty() {
            model::only(&self.input, &model::search(&self.input, &self.query))
        } else {
            self.input.clone()
        }
    }

    fn rebuild(&mut self) {
        let shown = self.shown();
        self.graph = model::build(&shown, self.settings.title_chars);
        self.built_for = shown.nodes.iter().map(|t| t.id).collect();
        self.relayout = true;
        if self
            .selected
            .is_some_and(|id| !shown.nodes.iter().any(|t| t.id == id))
        {
            self.selected = None;
        }
    }

    fn highlight(&self) -> HashSet<u64> {
        if !self.cli_highlight.is_empty() {
            self.cli_highlight.clone()
        } else if let Some(id) = self.selected {
            model::cone(&self.input, id)
        } else {
            model::search(&self.input, &self.query)
        }
    }

    /// Colours the cards and marks the selected one.
    /// The plain mouse wheel zooms the graph around the pointer; ctrl+wheel and the pinch are
    /// left to the graph view. The wheel is consumed so that nothing else scrolls with it.
    fn wheel_zoom(&self, ui: &mut egui::Ui) {
        let Some(pointer) = ui.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let rect = ui.max_rect();
        if !rect.contains(pointer) || ui.input(|i| i.modifiers.command || i.zoom_delta() != 1.0) {
            return;
        }
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel == 0.0 {
            return;
        }
        ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        let mut meta = MetadataFrame::new(None).load(ui);
        let zoom = meta.zoom * (wheel * WHEEL_ZOOM_SPEED).exp();
        let at = pointer - rect.left_top();
        let on_canvas = (at - meta.pan) / meta.zoom;
        meta.pan = at - on_canvas * zoom;
        meta.zoom = zoom;
        meta.save(ui);
    }

    fn paint(&mut self) {
        let hl = self.highlight();
        model::paint(&mut self.graph, &self.input, &hl);
        let ids: Vec<_> = self
            .graph
            .nodes_iter()
            .map(|(i, n)| (i, n.payload().0))
            .collect();
        for (i, id) in ids {
            if let Some(n) = self.graph.node_mut(i) {
                n.set_selected(self.selected == Some(id));
            }
        }
    }

    /// Routes the links round the cards again when a card has moved.
    fn route(&mut self) {
        let mut cards: Vec<route::Card> = self
            .graph
            .nodes_iter()
            .map(|(_, n)| {
                let p = n.location();
                let (w, h) = card::size();
                route::Card {
                    id: n.payload().0,
                    x0: p.x - w / 2.0,
                    y0: p.y - h / 2.0,
                    x1: p.x + w / 2.0,
                    y1: p.y + h / 2.0,
                }
            })
            .collect();
        cards.sort_by_key(|c| c.id);
        let at: Vec<(u64, i32, i32)> = cards
            .iter()
            .map(|c| (c.id, c.x0 as i32, c.y0 as i32))
            .collect();
        if at != self.wires_for {
            let edges = self.input_edges();
            self.wires = if self.settings.vertical {
                route::route_vertical(&cards, &edges)
            } else {
                route::route(&cards, &edges)
            };
            self.wires_for = at;
        }
    }

    /// The links between the drawn tasks.
    fn input_edges(&self) -> Vec<(u64, u64)> {
        let shown: HashSet<u64> = self.built_for.iter().copied().collect();
        self.input
            .edges
            .iter()
            .filter(|(a, b)| shown.contains(a) && shown.contains(b))
            .copied()
            .collect()
    }

    /// Draws the wires over the graph: the links of the highlight bright, the others dimmed.
    fn draw_wires(&self, ui: &egui::Ui, area: egui::Rect) {
        let meta = MetadataFrame::new(None).load(ui);
        let hl = self.highlight();
        if !self.settings.wires {
            return;
        }
        let painter = ui.painter_at(area);
        let z = meta.canvas_to_screen_size(1.0);
        // the pan is stored relative to the widget; the cards are drawn with its top-left added
        let offset = area.left_top().to_vec2();
        for w in &self.wires {
            let lit = hl.is_empty() || (hl.contains(&w.from) && hl.contains(&w.to));
            let color = if lit {
                Color32::from_rgb(176, 184, 196)
            } else {
                Color32::from_rgba_unmultiplied(176, 184, 196, 40)
            };
            let line: Vec<egui::Pos2> = route::rounded(&w.points, self.settings.corner)
                .into_iter()
                .map(|(x, y)| meta.canvas_to_screen_pos(egui::pos2(x, y)) + offset)
                .collect();
            // the head and the stroke scale with the graph, with no floor
            let s = self.settings.head * z;
            let mut shaft = line.clone();
            let mut head = None;
            if let [.., prev, tip] = line[..] {
                let d = tip - prev;
                if d.length() > 0.0 {
                    let dir = d.normalized();
                    let base = tip - dir * (s * 1.6).min(d.length());
                    let side = egui::vec2(-dir.y, dir.x) * s * 0.7;
                    // the shaft ends where the head starts, not under its narrowing tip
                    if let Some(last) = shaft.last_mut() {
                        *last = base;
                    }
                    head = Some(vec![tip, base + side, base - side]);
                }
            }
            painter.add(egui::Shape::line(
                shaft,
                egui::Stroke::new(
                    (if lit && !hl.is_empty() { 2.0 } else { 1.2 }) * self.settings.stroke * z,
                    color,
                ),
            ));
            if let Some(head) = head {
                painter.add(egui::Shape::convex_polygon(head, color, egui::Stroke::NONE));
            }
        }
    }

    /// The collapsed settings of the view; a change applies at once.
    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let old = self.settings.clone();
        egui::CollapsingHeader::new("view settings")
            .default_open(false)
            .show(ui, |ui| {
                let s = &mut self.settings;
                ui.horizontal(|ui| {
                    ui.label("layout");
                    ui.selectable_value(&mut s.vertical, false, "horizontal");
                    ui.selectable_value(&mut s.vertical, true, "vertical");
                });
                ui.add(
                    egui::Slider::new(&mut s.level_gap, 20.0..=400.0).text("gap between levels"),
                );
                ui.add(egui::Slider::new(&mut s.row_gap, 0.0..=200.0).text("gap in a level"));
                ui.add(egui::Slider::new(&mut s.card_w, 120.0..=480.0).text("card width"));
                ui.add(egui::Slider::new(&mut s.card_h, 50.0..=200.0).text("card height"));
                ui.add(egui::Slider::new(&mut s.title_chars, 10..=160).text("title length"));
                ui.checkbox(&mut s.wires, "show the links");
                ui.add(egui::Slider::new(&mut s.corner, 0.0..=40.0).text("link corner"));
                ui.add(egui::Slider::new(&mut s.stroke, 0.3..=4.0).text("link width"));
                ui.add(egui::Slider::new(&mut s.head, 2.0..=24.0).text("arrowhead"));
                if ui.button("defaults").clicked() {
                    *s = Settings::default();
                }
            });
        if self.settings != old {
            card::set_size(self.settings.card_w, self.settings.card_h);
            self.wires_for.clear();
            if self.settings.relayouts(&old) {
                self.rebuild();
                self.fit_frames = FIT_FRAMES;
            }
        }
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        let mut all = wants_all();
        ui.heading("tf live");
        let trees = self
            .input
            .nodes
            .iter()
            .filter(|t| t.size > 0)
            .map(|t| 1.0 / t.size as f32)
            .sum::<f32>();
        ui.label(format!(
            "{} tasks, {} trees",
            self.input.nodes.len(),
            trees.round() as usize
        ));
        ui.horizontal(|ui| {
            if ui.checkbox(&mut all, "show closed").changed() {
                ALL.with(|a| a.set(all));
            }
            if ui.button("fit").clicked() {
                self.fit_frames = FIT_FRAMES;
            }
            // the layout as the layered layout makes it, with no dragged card, then the fit
            if ui.button("reset layout").clicked() {
                self.rebuild();
                self.fit_frames = FIT_FRAMES;
            }
        });
        ui.horizontal(|ui| {
            ui.label("search (id, title, text)");
            ui.text_edit_singleline(&mut self.query);
        });
        ui.checkbox(&mut self.filter, "hide the tasks the search does not find");
        self.settings_ui(ui);
        ui.separator();
        let Some(task) = self
            .selected
            .and_then(|id| self.input.nodes.iter().find(|t| t.id == id))
        else {
            ui.label("click a task to see it, its blockers and what waits for it");
            return;
        };
        let (id, title, state, tags) = (task.id, task.title.clone(), task.state, task.tags.clone());
        let (body, notes) = (task.body.clone(), task.notes.clone());
        let mut jump = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("{id}  {}", state.name()))
                        .color(state.color())
                        .monospace(),
                );
                if !tags.is_empty() {
                    ui.label(
                        RichText::new(tags.join("  ")).color(Color32::from_rgb(150, 158, 170)),
                    );
                }
                for (heading, from_to) in [("blocked by", false), ("blocks", true)] {
                    ui.add_space(8.0);
                    ui.label(RichText::new(heading).strong());
                    let ids: Vec<u64> = self
                        .input
                        .edges
                        .iter()
                        .filter_map(|(a, b)| {
                            if from_to {
                                (*a == id).then_some(*b)
                            } else {
                                (*b == id).then_some(*a)
                            }
                        })
                        .collect();
                    if ids.is_empty() {
                        ui.label("none");
                    }
                    for other in ids {
                        if let Some(t) = self.input.nodes.iter().find(|t| t.id == other) {
                            let text = RichText::new(format!("{}  {}", t.id, t.title))
                                .color(t.state.color());
                            if ui.link(text).clicked() {
                                jump = Some(other);
                            }
                        }
                    }
                }
                // the title and the text of the task come after the links, the title as `#`
                ui.add_space(8.0);
                ui.separator();
                let text = format!("# {title}\n\n{body}");
                CommonMarkViewer::new().show(ui, &mut self.markdown, &text);
                for (i, n) in notes.iter().enumerate() {
                    let who = if n.k == "C" { "C  owner" } else { "A  agent" };
                    let first = n.text.lines().next().unwrap_or("");
                    let first: String = first.chars().take(48).collect();
                    ui.add_space(4.0);
                    egui::CollapsingHeader::new(format!("{who}: {first}"))
                        .id_salt((id, i))
                        .default_open(false)
                        .show(ui, |ui| {
                            CommonMarkViewer::new().show(ui, &mut self.markdown, &n.text);
                        });
                }
            });
        if jump.is_some() {
            self.selected = jump;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.take_messages();
        if self.relayout {
            // the work reads left to right: a blocking task stands left of the one it blocks
            let s = &self.settings;
            // `row_dist` is the step between levels, `col_dist` the step inside a level
            let (row_dist, col_dist, orientation) = if s.vertical {
                (
                    s.card_h + s.level_gap,
                    s.card_w + s.row_gap,
                    LayoutHierarchicalOrientation::TopDown,
                )
            } else {
                (
                    s.card_w + s.level_gap,
                    s.card_h + s.row_gap,
                    LayoutHierarchicalOrientation::LeftRight,
                )
            };
            let state = LayoutStateLayered {
                triggered: false,
                row_dist,
                col_dist,
                orientation,
            };
            set_layout_state(ui, state, None);
            self.relayout = false;
        }
        egui::Panel::right("details")
            .default_size(320.0)
            .show(ui, |ui| self.panel(ui));
        // typing rebuilds and refits only when the set of the drawn tasks changes
        if self
            .built_for
            .iter()
            .copied()
            .ne(self.shown().nodes.iter().map(|t| t.id))
        {
            self.rebuild();
            self.fit_frames = FIT_FRAMES;
        }
        self.paint();
        egui::CentralPanel::default().show(ui, |ui| {
            let fit = self.fit_frames > 0;
            self.fit_frames = self.fit_frames.saturating_sub(1);
            // the fit frames are not painted: the fit sizes the view by the card centres and a
            // small graph is zoomed to the full screen for a frame before the cap below applies
            if !fit {
                self.wheel_zoom(ui);
            }
            let out = ui
                .scope(|ui| {
                    if fit {
                        ui.set_invisible();
                        ui.ctx().request_repaint();
                    }
                    GraphView::<LayoutStateLayered, LayoutLayered>::new()
                        .with_navigations(
                            &SettingsNavigation::new()
                                .with_fit_to_screen_enabled(fit)
                                .with_zoom_and_pan_enabled(true),
                        )
                        .with_interactions(
                            &SettingsInteraction::new()
                                .with_dragging_enabled(true)
                                .with_node_clicking_enabled(true),
                        )
                        .with_styles(&SettingsStyle::new().with_labels_always(true))
                        .show(ui, &mut self.graph)
                })
                .inner;
            if fit {
                let mut meta = MetadataFrame::new(None).load(ui);
                if meta.zoom > MAX_FIT_ZOOM {
                    let centre = out.response.rect.center().to_vec2();
                    let on_canvas = (centre - meta.pan) / meta.zoom;
                    meta.pan = centre - on_canvas * MAX_FIT_ZOOM;
                    meta.zoom = MAX_FIT_ZOOM;
                    meta.save(ui);
                }
            }
            self.route();
            self.draw_wires(ui, out.response.rect);
            let mut clicked = false;
            for c in &out.changes {
                if let GraphChange::NodeClicked { node } = c {
                    clicked = true;
                    self.selected = self.graph.node(*node).map(|n| n.payload().0);
                }
            }
            if !clicked && out.response.clicked() && self.graph.hovered_node().is_none() {
                self.selected = None;
            }
        });
    }
}
