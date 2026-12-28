//! The node of the page: a card with the id and the title of a task, in the colour of its status;
//! a mark beside the id names its type, in the colour of the type.
//! A faded card comes with a colour of low alpha, a selected one with the mark of the library,
//! see `model::paint`; the focused ones are named by `set_focused`. A card of a plan has a dashed
//! border: it is no task yet; a question that waits for its answer has a mark that breathes.

use crate::model::{transient, Kind, Payload};
use crate::theme::{self, colors};
use eframe::egui::{
    epaint::{shape_transform::adjust_colors, text::LayoutJob, RectShape, TextShape},
    Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
};
use egui_graphs::{DisplayNode, DrawContext, NodeProps};
use petgraph::{
    stable_graph::{DefaultIx, IndexType},
    Directed, EdgeType,
};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

/// The default size of a card in the canvas units; the layout spaces the nodes by it.
pub const W: f32 = 240.0;
pub const H: f32 = 96.0;

thread_local! {
    static SIZE: Cell<(f32, f32)> = const { Cell::new((W, H)) };
    static FOCUSED: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
    static REWORKED: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
    static AWAITING: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
    static SEEN: RefCell<BTreeMap<u64, f32>> = const { RefCell::new(BTreeMap::new()) };
}

/// Names the focused tasks: their cards have the golden border.
pub fn set_focused(ids: BTreeSet<u64>) {
    FOCUSED.with(|f| *f.borrow_mut() = ids);
}

/// Names the drafts drawn as a plan reworks them: a dashed border, as a card of the plan.
pub fn set_reworked(ids: BTreeSet<u64>) {
    REWORKED.with(|r| *r.borrow_mut() = ids);
}

/// Names the questions that wait for an answer.
pub fn set_awaiting(ids: BTreeSet<u64>) {
    AWAITING.with(|f| *f.borrow_mut() = ids);
}

/// Says how much of a card is seen, 0 (not drawn) to 1, for the cards that are not wholly there.
pub fn set_seen(of: BTreeMap<u64, f32>) {
    SEEN.with(|s| *s.borrow_mut() = of);
}

/// How bright a mark that breathes is at the time `t` of the page, 0.4 to 1.
pub fn pulse(t: f64) -> f32 {
    0.7 + 0.3 * (t * 3.0).sin() as f32
}

/// The outline of `rect` with corners of the radius `round`, as a closed line.
fn outline(rect: Rect, round: f32) -> Vec<Pos2> {
    const STEPS: usize = 4;
    let r = round.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let inner = rect.shrink(r);
    let corners = [
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
    ];
    let mut line = Vec::new();
    for (i, c) in corners.iter().enumerate() {
        for k in 0..=STEPS {
            let a = (i as f32 - 1.0 + k as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2;
            line.push(*c + Vec2::angled(a) * r);
        }
    }
    line.push(line[0]);
    line
}

/// Sets the size of the cards; the settings of the page change it live.
pub fn set_size(w: f32, h: f32) {
    SIZE.with(|s| s.set((w, h)));
}

/// The size of a card now.
pub fn size() -> (f32, f32) {
    SIZE.with(Cell::get)
}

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
            hot: p.dragged || p.hovered,
            selected: p.selected,
        }
    }
}

/// The card is dimmed when the colour it was given is not opaque.
fn dimmed(c: Color32) -> bool {
    c.a() < 200
}

/// The id line of a card without the mark of the type, and that type: it is drawn as a badge.
fn id_line(line: &str) -> (String, Option<Kind>) {
    const DOT: &str = "  · ";
    let kind = line.split(DOT).find_map(Kind::of_mark);
    let rest = line.split(DOT).filter(|mark| Kind::of_mark(mark).is_none());
    (rest.collect::<Vec<_>>().join(DOT), kind)
}

impl Card {
    /// The shapes of the card with its middle at `at`, for a painter other than the graph view.
    pub fn shapes_at(mut self, at: Pos2, ctx: &DrawContext) -> Vec<Shape> {
        self.pos = at;
        DisplayNode::<Payload, (), Directed, DefaultIx>::shapes(&mut self, ctx)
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
        let dark = fade(colors().ink);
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
                    let color = fade(colors().muted);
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
            let color = fade(theme::tag(tag));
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
        // out of view: laying out its texts is most of the work of a card
        let seen = SEEN.with(|s| s.borrow().get(&self.id).copied());
        let seen = seen.unwrap_or(1.0);
        if !ctx.painter.clip_rect().intersects(rect) || seen <= 0.0 {
            return Vec::new();
        }
        let accent = self.color.unwrap_or(colors().muted);
        let fade = |c: Color32| {
            if dimmed(accent) {
                c.gamma_multiply(0.3)
            } else {
                c
            }
        };
        let (width, edge) = if FOCUSED.with(|f| f.borrow().contains(&self.id)) {
            (3.0, colors().gold)
        } else if self.selected {
            (3.0, colors().selected)
        } else if self.hot {
            (2.0, accent)
        } else {
            (1.0, accent.gamma_multiply(0.6))
        };
        let round = CornerRadius::same((6.0 * z).clamp(1.0, 30.0) as u8);
        let fill = fade(if self.hot || self.selected {
            colors().paper_hot
        } else {
            colors().paper
        });
        let stroke = Stroke::new((width * z).max(1.0), edge);
        // not in `tf.md` yet: the border is dashed, in whatever look the card is
        let dashed = transient(self.id) || REWORKED.with(|r| r.borrow().contains(&self.id));
        let solid = if dashed { Stroke::NONE } else { stroke };
        let mut shapes: Vec<Shape> =
            vec![RectShape::new(rect, round, fill, solid, StrokeKind::Inside).into()];
        if dashed {
            // a thin dashed line in a faint colour is lost: the plain look has a stronger one
            let stroke = Stroke::new(
                stroke.width.max(1.5 * z),
                if width > 1.0 { edge } else { accent },
            );
            let line = outline(rect.shrink(stroke.width / 2.0), 6.0 * z);
            shapes.extend(Shape::dashed_line(&line, stroke, 9.0 * z, 6.0 * z));
        }
        let mut awaits = None;
        if AWAITING.with(|a| a.borrow().contains(&self.id)) {
            let at = rect.right_top() + Vec2::new(-14.0, 14.0) * z;
            let color = colors()
                .orange
                .gamma_multiply(pulse(ctx.ctx.input(|i| i.time)));
            awaits = Some(Shape::circle_filled(at, 5.0 * z, fade(color)));
        }
        let inset = if dashed { 4.0 * z } else { 0.0 };
        let bar = Rect::from_min_size(rect.min, Vec2::new(7.0 * z, rect.height()))
            .shrink2(Vec2::new(0.0, inset));
        let bar = bar.translate(Vec2::new(inset, 0.0));
        shapes.push(RectShape::filled(bar, round, accent).into());

        let mut lines = self.label.splitn(3, '\n');
        let (id, title) = match (lines.next(), lines.next()) {
            (Some(id), Some(title)) => (id, title),
            (only, _) => ("", only.unwrap_or("")),
        };
        let tags: Vec<&str> = lines.next().unwrap_or("").split_whitespace().collect();
        let x = rect.left() + 18.0 * z;
        let (id, kind) = id_line(id);
        // the type is a filled badge in the corner, as the chip of the filter that is on: it is a
        // block of colour also where no text can be read
        let mut right = rect.right() - 6.0 * z;
        if let Some((kind, color)) = kind.and_then(|k| Some((k, k.color()?))) {
            let font = FontId::new(14.0 * z, FontFamily::Proportional);
            let ink = fade(colors().ink);
            let name = kind.name().to_string();
            let galley = ctx.ctx.fonts_mut(|f| f.layout_no_wrap(name, font, ink));
            let size = Vec2::new(galley.size().x + 10.0 * z, 18.0 * z);
            let badge = Rect::from_min_size(Pos2::new(right - size.x, rect.top() + 4.0 * z), size);
            let round = CornerRadius::same((9.0 * z) as u8);
            shapes.push(RectShape::filled(badge, round, fade(color)).into());
            let pos = badge.center() - galley.size() / 2.0;
            shapes.push(TextShape::new(pos, galley, ink).into());
            right = badge.left() - 4.0 * z;
        }
        if let Some(mut dot) = awaits {
            dot.translate(Vec2::new(right - rect.right() + 4.0 * z, 0.0));
            shapes.push(dot);
            right -= 16.0 * z;
        }
        let id_galley = ctx.ctx.fonts_mut(|f| {
            let font = FontId::new(12.0 * z, FontFamily::Monospace);
            let mut job = LayoutJob::simple(id, font, fade(colors().muted), right - x);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.wrap.overflow_character = Some('…');
            f.layout_job(job)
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
                fade(colors().text),
                (w - 30.0) * z,
            );
            job.wrap.max_rows = rows;
            job.wrap.overflow_character = Some('…');
            f.layout_job(job)
        });
        shapes.push(TextShape::new(id_pos, id_galley, colors().muted).into());
        shapes.push(TextShape::new(title_pos, title_galley, colors().text).into());
        self.tag_chips(ctx, rect, x, &tags, &fade, &mut shapes);
        if seen < 1.0 {
            for s in &mut shapes {
                adjust_colors(s, move |c| *c = c.gamma_multiply(seen));
            }
        }
        shapes
    }

    fn update(&mut self, state: &NodeProps<Payload>) {
        *self = Card::from(state.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_leaves_the_id_line_for_its_badge() {
        let of = |line| id_line(line);
        assert_eq!(
            of("12  · draft  · bug  · blocked"),
            ("12  · draft  · blocked".to_string(), Some(Kind::Bug))
        );
        assert_eq!(of("12"), ("12".to_string(), None));
        let q1 = of("q1  · awaiting answer  · question");
        assert_eq!(
            q1,
            ("q1  · awaiting answer".to_string(), Some(Kind::Question))
        );
    }
}
