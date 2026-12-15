//! The egui app: one central panel with the graph.

use crate::model::{self, Input, TaskGraph};
use egui_graphs::{
    set_layout_state, GraphView, LayoutHierarchical, LayoutHierarchicalOrientation,
    LayoutStateHierarchical, SettingsNavigation, SettingsStyle,
};
use std::cell::RefCell;
use std::collections::HashSet;

/// What the page tells the app.
pub enum Msg {
    Graph(Input),
    Highlight(HashSet<u64>),
}

thread_local! {
    static INBOX: RefCell<Vec<Msg>> = const { RefCell::new(Vec::new()) };
}

/// Queues a message for the app; it is taken on the next frame.
pub fn send(m: Msg) {
    INBOX.with(|i| i.borrow_mut().push(m));
}

pub struct App {
    input: Input,
    highlight: HashSet<u64>,
    graph: TaskGraph,
    relayout: bool,
}

impl App {
    pub fn new(_: &eframe::CreationContext<'_>) -> Self {
        let input = Input::default();
        Self {
            graph: model::build(&input),
            input,
            highlight: HashSet::new(),
            relayout: true,
        }
    }

    fn take_messages(&mut self) {
        let msgs: Vec<Msg> = INBOX.with(|i| std::mem::take(&mut *i.borrow_mut()));
        for m in msgs {
            match m {
                Msg::Graph(input) => {
                    self.input = input;
                    self.graph = model::build(&self.input);
                    self.relayout = true;
                }
                Msg::Highlight(h) => self.highlight = h,
            }
            model::paint(&mut self.graph, &self.input, &self.highlight);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _: &mut eframe::Frame) {
        self.take_messages();
        if self.relayout {
            // the work reads left to right: a blocking task stands left of the one it blocks
            let state = LayoutStateHierarchical {
                triggered: false,
                row_dist: 160.0,
                col_dist: 70.0,
                center_parent: true,
                orientation: LayoutHierarchicalOrientation::LeftRight,
            };
            set_layout_state(ui, state, None);
            self.relayout = false;
        }
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            GraphView::<LayoutStateHierarchical, LayoutHierarchical>::new()
                .with_navigations(&SettingsNavigation::new().with_fit_to_screen_enabled(true))
                .with_styles(&SettingsStyle::new().with_labels_always(true))
                .show(ui, &mut self.graph);
        });
    }
}
