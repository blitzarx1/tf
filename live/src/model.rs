//! The data the page draws: tasks and links as the cli gives them, the highlighted ids, and the
//! graph of `egui_graphs` built from them. No rule of tf is decided here: the cli computes the
//! graph and the cone, this only draws what it is given.

use eframe::egui::Color32;
use egui_graphs::Graph;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

/// The state of a task as the cli names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Todo,
    Question,
    Done,
    Rip,
    Backlog,
    Job,
}

impl State {
    fn color(self) -> Color32 {
        match self {
            State::Todo => Color32::from_rgb(86, 156, 214),
            State::Question => Color32::from_rgb(230, 180, 60),
            State::Done => Color32::from_rgb(106, 176, 76),
            State::Rip => Color32::from_rgb(120, 120, 120),
            State::Backlog => Color32::from_rgb(160, 120, 200),
            State::Job => Color32::from_rgb(64, 190, 180),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub state: State,
}

/// The graph as JSON: `{"nodes":[{"id":1,"title":"..","state":"todo"}],"edges":[[1,2]]}`, an edge
/// goes from the blocking task to the blocked one.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Input {
    pub nodes: Vec<Task>,
    #[serde(default)]
    pub edges: Vec<(u64, u64)>,
}

/// The payload of a node: the id of its task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payload(pub u64);

pub type TaskGraph = Graph<Payload, ()>;

const TITLE_CHARS: usize = 28;

fn label(t: &Task) -> String {
    let mut chars = t.title.chars();
    let mut title: String = chars.by_ref().take(TITLE_CHARS).collect();
    if chars.next().is_some() {
        title.push('…');
    }
    format!("{}\n{title}", t.id)
}

/// The graph of `input`; an edge with an unknown end is skipped.
pub fn build(input: &Input) -> TaskGraph {
    let mut g = TaskGraph::new();
    let mut index = HashMap::new();
    for t in &input.nodes {
        let n = g.add_node_with_label(Payload(t.id), label(t));
        index.insert(t.id, n);
    }
    for (from, to) in &input.edges {
        if let (Some(a), Some(b)) = (index.get(from), index.get(to)) {
            g.add_edge_with_label(*a, *b, (), String::new());
        }
    }
    paint(&mut g, input, &HashSet::new());
    g
}

/// Colours the nodes by state; with a non-empty `highlight` the other nodes are dimmed.
pub fn paint(g: &mut TaskGraph, input: &Input, highlight: &HashSet<u64>) {
    let states: HashMap<u64, State> = input.nodes.iter().map(|t| (t.id, t.state)).collect();
    let ids: Vec<_> = g.nodes_iter().map(|(i, n)| (i, n.payload().0)).collect();
    for (i, id) in ids {
        let Some(state) = states.get(&id) else {
            continue;
        };
        let color = if highlight.is_empty() || highlight.contains(&id) {
            state.color()
        } else {
            state.color().gamma_multiply(0.25)
        };
        if let Some(n) = g.node_mut(i) {
            n.set_color(color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Input {
        serde_json::from_str(
            r#"{"nodes":[
                {"id":1,"title":"first","state":"done"},
                {"id":2,"title":"second","state":"todo"},
                {"id":3,"title":"a title that is much longer than the limit of the label","state":"backlog"}],
                "edges":[[1,2],[2,3],[2,99]]}"#,
        )
        .unwrap()
    }

    #[test]
    fn graph_has_nodes_and_known_edges() {
        let g = build(&input());
        assert_eq!(g.node_count(), 3);
        assert_eq!(g.edge_count(), 2);
    }

    #[test]
    fn label_is_id_and_cut_title() {
        let i = input();
        assert_eq!(label(&i.nodes[0]), "1\nfirst");
        assert!(label(&i.nodes[2]).ends_with('…'));
    }

    #[test]
    fn highlight_dims_the_others() {
        let i = input();
        let mut g = build(&i);
        paint(&mut g, &i, &HashSet::from([2]));
        let color = |id: u64| {
            g.nodes_iter()
                .find(|(_, n)| n.payload().0 == id)
                .unwrap()
                .1
                .color()
                .unwrap()
        };
        assert_eq!(color(2), State::Todo.color());
        assert_ne!(color(1), State::Done.color());
    }
}
