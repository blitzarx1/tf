//! The node of the page: a card with the id and the title of a task, in the colour of its state.
//! A dimmed card (the task is outside the highlight) comes with a colour of low alpha, see
//! `model::paint`.

use eframe::egui::{
    epaint::{RectShape, TextShape},
    Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};
use egui_graphs::{DisplayNode, DrawContext, NodeProps};
use petgraph::{stable_graph::IndexType, EdgeType};
use std::cell::Cell;

/// The default size of a card in the canvas units; the layout spaces the nodes by it.
pub const W: f32 = 240.0;
pub const H: f32 = 80.0;

thread_local! {
    static SIZE: Cell<(f32, f32)> = const { Cell::new((W, H)) };
}

/// Sets the size of the cards; the settings of the page change it live.
pub fn set_size(w: f32, h: f32) {
    SIZE.with(|s| s.set((w, h)));
}

/// The size of a card now.
pub fn size() -> (f32, f32) {
    SIZE.with(Cell::get)
}

const PAPER: Color32 = Color32::from_rgb(38, 43, 51);
const PAPER_HOT: Color32 = Color32::from_rgb(52, 59, 70);
const TEXT: Color32 = Color32::from_rgb(232, 235, 240);
const MUTED: Color32 = Color32::from_rgb(150, 158, 170);

#[derive(Clone, Debug)]
pub struct Card {
    pos: Pos2,
    color: Option<Color32>,
    label: String,
    hot: bool,
    selected: bool,
}

impl<N: Clone> From<NodeProps<N>> for Card {
    fn from(p: NodeProps<N>) -> Self {
        Card {
            pos: p.location(),
            color: p.color(),
            label: p.label.to_string(),
            hot: p.hovered || p.dragged,
            selected: p.selected,
        }
    }
}

/// The card is dimmed when the colour it was given is not opaque.
fn dimmed(c: Color32) -> bool {
    c.a() < 200
}

impl<N: Clone, E: Clone, Ty: EdgeType, Ix: IndexType> DisplayNode<N, E, Ty, Ix> for Card {
    fn closest_boundary_point(&self, dir: Vec2) -> Pos2 {
        if dir.length() == 0.0 {
            return self.pos;
        }
        let t = |half: f32, d: f32| {
            if d == 0.0 {
                f32::INFINITY
            } else {
                half / d.abs()
            }
        };
        let (w, h) = size();
        self.pos + dir * t(w / 2.0, dir.x).min(t(h / 2.0, dir.y))
    }

    fn is_inside(&self, pos: Pos2) -> bool {
        let (w, h) = size();
        Rect::from_center_size(self.pos, Vec2::new(w, h)).contains(pos)
    }

    fn shapes(&mut self, ctx: &DrawContext) -> Vec<Shape> {
        let z = ctx.meta.canvas_to_screen_size(1.0);
        let (w, h) = size();
        let rect =
            Rect::from_center_size(ctx.meta.canvas_to_screen_pos(self.pos), Vec2::new(w, h) * z);
        let accent = self.color.unwrap_or(MUTED);
        let fade = |c: Color32| {
            if dimmed(accent) {
                c.gamma_multiply(0.3)
            } else {
                c
            }
        };
        let (width, edge) = if self.selected {
            (3.0, Color32::WHITE)
        } else if self.hot {
            (2.0, accent)
        } else {
            (1.0, accent.gamma_multiply(0.6))
        };
        let round = CornerRadius::same((6.0 * z).clamp(1.0, 30.0) as u8);
        let fill = fade(if self.hot || self.selected {
            PAPER_HOT
        } else {
            PAPER
        });
        let mut shapes: Vec<Shape> = vec![RectShape::new(
            rect,
            round,
            fill,
            Stroke::new((width * z).max(1.0), edge),
            StrokeKind::Inside,
        )
        .into()];
        let bar = Rect::from_min_size(rect.min, Vec2::new(7.0 * z, rect.height()));
        shapes.push(RectShape::filled(bar, round, accent).into());

        let (id, title) = self.label.split_once('\n').unwrap_or(("", &self.label));
        let x = rect.left() + 18.0 * z;
        let id_galley = ctx.ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                id.to_string(),
                FontId::new(12.0 * z, FontFamily::Monospace),
                fade(MUTED),
            )
        });
        let title_galley = ctx.ctx.fonts_mut(|f| {
            f.layout(
                title.to_string(),
                FontId::new(15.0 * z, FontFamily::Proportional),
                fade(TEXT),
                (w - 30.0) * z,
            )
        });
        let id_pos = Pos2::new(x, rect.top() + 7.0 * z);
        let title_pos = Pos2::new(x, id_pos.y + id_galley.size().y + 3.0 * z);
        shapes.push(TextShape::new(id_pos, id_galley, MUTED).into());
        shapes.push(TextShape::new(title_pos, title_galley, TEXT).into());
        shapes
    }

    fn update(&mut self, state: &NodeProps<N>) {
        *self = Card::from(state.clone());
    }
}
