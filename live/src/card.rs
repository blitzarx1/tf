//! The node of the page: a card with the id and the title of a task, in the colour of its state.
//! A dimmed card (the task is outside the highlight) comes with a colour of low alpha, see
//! `model::paint`. The card of the pinned task has a ring round it and a `pin` tab on its top
//! edge, which no highlight dims; it has them in every tab of the panel.

use crate::app::PIN;
use crate::model::Payload;
use eframe::egui::{
    epaint::{text::LayoutJob, RectShape, TextShape},
    Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};
use egui_graphs::{DisplayNode, DrawContext, NodeProps};
use petgraph::{stable_graph::IndexType, EdgeType};
use std::cell::Cell;

/// The default size of a card in the canvas units; the layout spaces the nodes by it.
pub const W: f32 = 240.0;
pub const H: f32 = 96.0;

thread_local! {
    static SIZE: Cell<(f32, f32)> = const { Cell::new((W, H)) };
    static PINNED: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Sets the pinned task: its card is drawn with the ring and the tab.
pub fn set_pinned(id: Option<u64>) {
    PINNED.with(|p| p.set(id));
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
    id: u64,
    pos: Pos2,
    color: Option<Color32>,
    label: String,
    hot: bool,
    selected: bool,
}

impl From<NodeProps<Payload>> for Card {
    fn from(p: NodeProps<Payload>) -> Self {
        Card {
            id: p.payload.0,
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

impl Card {
    /// The mark of the pinned task: a ring a little outside the card and a `pin` tab that stands on
    /// it at the top right. It is not the white border of the selected card, so a card may show
    /// both.
    fn pin_mark(&self, ctx: &DrawContext, rect: Rect, shapes: &mut Vec<Shape>) {
        let z = ctx.meta.canvas_to_screen_size(1.0);
        let ring = rect.expand(4.0 * z);
        shapes.push(
            RectShape::new(
                ring,
                CornerRadius::same((10.0 * z).clamp(1.0, 50.0) as u8),
                Color32::TRANSPARENT,
                Stroke::new((2.5 * z).max(1.5), PIN),
                StrokeKind::Outside,
            )
            .into(),
        );
        let dark = Color32::from_rgb(20, 22, 26);
        let galley = ctx.ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "pin".to_string(),
                FontId::new(10.0 * z, FontFamily::Proportional),
                dark,
            )
        });
        let size = Vec2::new(galley.size().x + 12.0 * z, 14.0 * z);
        let tab = Rect::from_min_size(
            Pos2::new(ring.right() - size.x - 10.0 * z, ring.top() - size.y),
            size,
        );
        let top = (5.0 * z).clamp(1.0, 30.0) as u8;
        let round = CornerRadius {
            nw: top,
            ne: top,
            sw: 0,
            se: 0,
        };
        shapes.push(RectShape::filled(tab, round, PIN).into());
        let pos = tab.center() - galley.size() / 2.0;
        shapes.push(TextShape::new(pos, galley, dark).into());
    }

    /// The tags as a row of chips at the bottom of the card, in the colour of the tag; the ones
    /// that do not fit the width are one `+N` chip.
    fn tag_chips(
        &self,
        ctx: &DrawContext,
        rect: Rect,
        x: f32,
        tags: &[&str],
        fade: &dyn Fn(Color32) -> Color32,
        shapes: &mut Vec<Shape>,
    ) {
        if tags.is_empty() {
            return;
        }
        let z = ctx.meta.canvas_to_screen_size(1.0);
        let (pad, gap, height) = (5.0 * z, 4.0 * z, 15.0 * z);
        let top = rect.bottom() - height - 6.0 * z;
        let right = rect.right() - 8.0 * z;
        let font = FontId::new(10.0 * z, FontFamily::Proportional);
        let dark = fade(Color32::from_rgb(20, 22, 26));
        let mut at = x;
        for (i, tag) in tags.iter().enumerate() {
            let rest = tags.len() - i;
            let galley = ctx
                .ctx
                .fonts_mut(|f| f.layout_no_wrap(tag.to_string(), font.clone(), dark));
            let more = ctx
                .ctx
                .fonts_mut(|f| f.layout_no_wrap(format!("+{rest}"), font.clone(), dark));
            let fits = |w: f32| at + w + 2.0 * pad <= right;
            // the last chip that fits must leave room for `+N` when tags follow it
            let room_after = rest == 1 || fits(galley.size().x + more.size().x + 2.0 * pad + gap);
            if !(fits(galley.size().x) && room_after) {
                if fits(more.size().x) {
                    let galley = more;
                    let color = fade(MUTED);
                    let r = Rect::from_min_size(
                        Pos2::new(at, top),
                        Vec2::new(galley.size().x + 2.0 * pad, height),
                    );
                    shapes.push(
                        RectShape::filled(r, CornerRadius::same((height / 2.0) as u8), color)
                            .into(),
                    );
                    let pos = r.center() - galley.size() / 2.0;
                    shapes.push(TextShape::new(pos, galley, dark).into());
                }
                return;
            }
            let r = Rect::from_min_size(
                Pos2::new(at, top),
                Vec2::new(galley.size().x + 2.0 * pad, height),
            );
            let color = fade(crate::app::tag_color(tag));
            shapes
                .push(RectShape::filled(r, CornerRadius::same((height / 2.0) as u8), color).into());
            let pos = r.center() - galley.size() / 2.0;
            shapes.push(TextShape::new(pos, galley, dark).into());
            at = r.right() + gap;
        }
    }
}

impl<E: Clone, Ty: EdgeType, Ix: IndexType> DisplayNode<Payload, E, Ty, Ix> for Card {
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
        if PINNED.with(Cell::get) == Some(self.id) {
            self.pin_mark(ctx, rect, &mut shapes);
        }

        let mut lines = self.label.splitn(3, '\n');
        let (id, title) = match (lines.next(), lines.next()) {
            (Some(id), Some(title)) => (id, title),
            (only, _) => ("", only.unwrap_or("")),
        };
        let tags: Vec<&str> = lines.next().unwrap_or("").split_whitespace().collect();
        let x = rect.left() + 18.0 * z;
        let id_galley = ctx.ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                id.to_string(),
                FontId::new(12.0 * z, FontFamily::Monospace),
                fade(MUTED),
            )
        });
        let id_pos = Pos2::new(x, rect.top() + 7.0 * z);
        let title_pos = Pos2::new(x, id_pos.y + id_galley.size().y + 3.0 * z);
        // the title gets the rows that fit above the chips (or above the bottom edge without
        // tags); the rest is cut with `…`
        let floor = if tags.is_empty() {
            rect.bottom() - 6.0 * z
        } else {
            rect.bottom() - 21.0 * z - 2.0 * z
        };
        let title_font = FontId::new(15.0 * z, FontFamily::Proportional);
        let row = ctx.ctx.fonts_mut(|f| f.row_height(&title_font)).max(1.0);
        let rows = (((floor - title_pos.y) / row).floor() as usize).max(1);
        let title_galley = ctx.ctx.fonts_mut(|f| {
            let mut job = LayoutJob::simple(
                title.to_string(),
                title_font.clone(),
                fade(TEXT),
                (w - 30.0) * z,
            );
            job.wrap.max_rows = rows;
            job.wrap.overflow_character = Some('…');
            f.layout_job(job)
        });
        shapes.push(TextShape::new(id_pos, id_galley, MUTED).into());
        shapes.push(TextShape::new(title_pos, title_galley, TEXT).into());
        self.tag_chips(ctx, rect, x, &tags, &fade, &mut shapes);
        shapes
    }

    fn update(&mut self, state: &NodeProps<Payload>) {
        *self = Card::from(state.clone());
    }
}
