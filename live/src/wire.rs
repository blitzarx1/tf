//! The edge shape of the graph draws nothing: the wires are drawn by the app in its own layer
//! (`route`), because an edge shape sees only its two cards and cannot go round the others.

use eframe::egui::{Pos2, Shape};
use egui_graphs::{DisplayEdge, DisplayNode, EdgeProps, Node};
use petgraph::{stable_graph::IndexType, EdgeType};

#[derive(Clone, Debug)]
pub struct NoEdge;

impl<E: Clone> From<EdgeProps<E>> for NoEdge {
    fn from(_: EdgeProps<E>) -> Self {
        NoEdge
    }
}

impl<N, E, Ty, Ix, D> DisplayEdge<N, E, Ty, Ix, D> for NoEdge
where
    N: Clone,
    E: Clone,
    Ty: EdgeType,
    Ix: IndexType,
    D: DisplayNode<N, E, Ty, Ix>,
{
    fn shapes(
        &mut self,
        _: &Node<N, E, Ty, Ix, D>,
        _: &Node<N, E, Ty, Ix, D>,
        _: &egui_graphs::DrawContext,
    ) -> Vec<Shape> {
        vec![]
    }

    fn update(&mut self, _: &EdgeProps<E>) {}

    fn is_inside(&self, _: &Node<N, E, Ty, Ix, D>, _: &Node<N, E, Ty, Ix, D>, _: Pos2) -> bool {
        false
    }
}
