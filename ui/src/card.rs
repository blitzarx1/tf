//! The node of the page: a card with the title of a task and the time it was made, in the colour of its
//! status. An icon beside the time copies the id; a badge with one letter names the type, in the colour
//! of the type (`spot` says what of them is under the pointer).
//! A faded card comes with a colour of low alpha, a selected one with the mark of the library,
//! see `model::paint`; the focused ones are named by `set_focused`. A card of a plan has a dashed
//! border: it is no task yet; a question that waits for its answer has a mark that breathes.
//! On the ground of the tab `areas` the node is a circle in the colour of the status with the title under
//! it (`set_nodes`), in the same looks.

use crate::model::{self, transient, Kind, Payload, Priority, State, Task};
use crate::theme::{self, colors};
use eframe::egui::{
    epaint::{shape_transform::adjust_colors, text::LayoutJob, RectShape, TextShape},
    Color32, Context, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, StrokeKind,
    Vec2,
};
use egui_graphs::{DisplayNode, DrawContext, NodeProps};
use petgraph::{
    stable_graph::{DefaultIx, IndexType},
    Directed, EdgeType,
};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

/// What parts the marks of the first line of a card (`model::label`).
const DOT: &str = "  · ";

/// The default size of a card in the canvas units; the layout spaces the nodes by it.
pub const W: f32 = 240.0;
pub const H: f32 = 96.0;

/// The diameter of a node, and the room it has with its title under it, both with the node in the middle.
pub const NODE: f32 = 28.0;
pub const ROOM: (f32, f32) = (120.0, 72.0);
/// From this zoom on every node has its title.
const TITLES: f32 = 0.6;

thread_local! {
    static NODES: Cell<bool> = const { Cell::new(false) };
    static SIZE: Cell<(f32, f32)> = const { Cell::new((W, H)) };
    static FOCUSED: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
    static REWORKED: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
    static NEW_TAGS: RefCell<BTreeMap<u64, Vec<String>>> = const { RefCell::new(BTreeMap::new()) };
    static AWAITING: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
    static COPIED: Cell<Option<u64>> = const { Cell::new(None) };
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

/// Names the tags of the reworked tasks that `tf.md` does not have yet: their chips are dashed.
pub fn set_new_tags(of: BTreeMap<u64, Vec<String>>) {
    NEW_TAGS.with(|t| *t.borrow_mut() = of);
}

/// Names the questions that wait for an answer.
pub fn set_awaiting(ids: BTreeSet<u64>) {
    AWAITING.with(|f| *f.borrow_mut() = ids);
}

/// Names the task whose id was copied a moment ago: its icon is a check mark.
pub fn set_copied(id: Option<u64>) {
    COPIED.with(|c| c.set(id));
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
pub(crate) fn outline(rect: Rect, round: f32) -> Vec<Pos2> {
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

/// Whether the cards are drawn as nodes, from now on.
pub fn set_nodes(on: bool) {
    NODES.with(|n| n.set(on));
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
    /// It is wholly there, whatever `set_seen` says of the card of its task.
    whole: bool,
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
            whole: false,
        }
    }
}

/// The card is dimmed when the colour it was given is not opaque.
fn dimmed(c: Color32) -> bool {
    c.a() < 200
}

/// A place on a card that is more than the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// The icon that copies the id.
    Copy,
    /// The badge of the type.
    Badge,
}

/// The font of the first line of a card at the zoom `z`.
fn line_font(z: f32) -> FontId {
    FontId::new(11.0 * z, FontFamily::Monospace)
}

/// The side of the badge of a type at the zoom 1.
pub const BADGE: f32 = 18.0;

/// The badge of the type `kind` in the square `at`: a filled round with the first letter of the type,
/// for there is no room for the word, which the pointer on it says. It is the same on a card and in
/// the bars. A plain task has none.
pub fn badge(ctx: &Context, at: Rect, kind: Kind, fade: impl Fn(Color32) -> Color32) -> Vec<Shape> {
    let Some(color) = kind.color() else {
        return Vec::new();
    };
    let z = at.width() / BADGE;
    let font = FontId::new(14.0 * z, FontFamily::Proportional);
    let ink = fade(colors().ink);
    let name = kind.name().chars().take(1).collect();
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(name, font, ink));
    let round = CornerRadius::same((9.0 * z) as u8);
    let pos = at.center() - galley.size() / 2.0;
    vec![
        RectShape::filled(at, round, fade(color)).into(),
        TextShape::new(pos, galley, ink).into(),
    ]
}

/// Where the badge of the type is on the card that has `rect` of the screen, at the zoom `z`.
fn badge_place(rect: Rect, z: f32) -> Rect {
    let size = Vec2::splat(BADGE * z);
    let corner = rect.right_top() + Vec2::new(-6.0, 4.0) * z;
    Rect::from_min_size(corner - Vec2::new(size.x, 0.0), size)
}

/// Where the icon that copies the id is: after the time.
fn copy_place(ctx: &Context, rect: Rect, z: f32) -> Rect {
    let time = crate::model::utc(0).chars().count() as f32;
    let one = ctx.fonts_mut(|f| f.glyph_width(&line_font(z), '0'));
    let at = rect.left_top() + Vec2::new(18.0 * z + time * one + 5.0 * z, 6.0 * z);
    Rect::from_min_size(at, Vec2::splat(13.0 * z))
}

/// What is under the pointer at `at` on the card of the task `id` that has `rect` of the screen. The
/// badge is there only for a task with a type: the caller knows it.
pub fn spot(ctx: &Context, rect: Rect, z: f32, id: u64, at: Pos2) -> Option<Spot> {
    // a small icon is hit from a little beside it too
    if !transient(id) && copy_place(ctx, rect, z).expand(2.0 * z).contains(at) {
        return Some(Spot::Copy);
    }
    badge_place(rect, z).contains(at).then_some(Spot::Badge)
}

/// The icon that copies, two sheets of paper, or a check mark once it did.
fn copy_icon(at: Rect, z: f32, done: bool, color: Color32, paper: Color32) -> Vec<Shape> {
    let line = Stroke::new(1.2 * z, color);
    if done {
        let p = |x: f32, y: f32| at.min + Vec2::new(x, y) * at.size();
        let check = vec![p(0.1, 0.55), p(0.4, 0.85), p(0.95, 0.15)];
        return vec![Shape::line(check, Stroke::new(1.8 * z, color))];
    }
    let round = CornerRadius::same((1.5 * z).clamp(0.0, 20.0) as u8);
    let size = at.size() * 0.68;
    let sheet = |min: Pos2| {
        let rect = Rect::from_min_size(min, size);
        RectShape::new(rect, round, paper, line, StrokeKind::Inside).into()
    };
    vec![sheet(at.min), sheet(at.max - size)]
}

/// The id line of a card without the marks that are drawn and not written: the type, which is a badge,
/// and whether the task is cancelled, which strikes its title.
fn id_line(line: &str) -> (String, Option<Kind>, bool) {
    let rip = |mark: &&str| *mark == State::Rip.name();
    let kind = line.split(DOT).find_map(Kind::of_mark);
    let rest = line
        .split(DOT)
        .filter(|mark| Kind::of_mark(mark).is_none() && !rip(mark));
    let struck = line.split(DOT).any(|mark| rip(&mark));
    (rest.collect::<Vec<_>>().join(DOT), kind, struck)
}

impl Card {
    /// The card of a task, out of any graph.
    pub fn of(t: &Task) -> Card {
        Card {
            id: t.id,
            pos: Pos2::ZERO,
            color: Some(t.color()),
            label: model::label(t, model::TITLE_CHARS),
            hot: false,
            selected: false,
            whole: true,
        }
    }

    /// The shapes of the card with its middle at `at`, for a painter other than the graph view.
    pub fn shapes_at(mut self, at: Pos2, ctx: &DrawContext) -> Vec<Shape> {
        self.pos = at;
        DisplayNode::<Payload, (), Directed, DefaultIx>::shapes(&mut self, ctx)
    }

    /// It is a circle, and not a card. The card of a tooltip never is.
    fn is_node(&self) -> bool {
        !self.whole && NODES.with(Cell::get)
    }

    /// The border of its state: how wide it is and its colour, None for the plain look.
    fn border(&self) -> Option<(f32, Color32)> {
        if FOCUSED.with(|f| f.borrow().contains(&self.id)) {
            Some((3.0, colors().gold))
        } else if self.selected {
            Some((3.0, colors().selected))
        } else {
            None
        }
    }

    /// The circle of the task, with a ring for its state, and the title under it when there is room, or when
    /// the task is the one that is looked at.
    fn node_shapes(&self, ctx: &DrawContext) -> Vec<Shape> {
        let z = ctx.meta.canvas_to_screen_size(1.0);
        let at = ctx.meta.canvas_to_screen_pos(self.pos);
        let seen = SEEN.with(|s| s.borrow().get(&self.id).copied());
        let seen = seen.unwrap_or(1.0);
        let room = Rect::from_center_size(at, Vec2::from(ROOM) * z).expand(12.0);
        if !ctx.painter.clip_rect().intersects(room) || seen <= 0.0 {
            return Vec::new();
        }
        let color = self.color.unwrap_or(colors().muted);
        let fade = |c: Color32| match dimmed(color) {
            true => c.gamma_multiply(0.3),
            false => c,
        };
        let r = NODE / 2.0 * z;
        let border = self.border();
        let ring = border.or(self.hot.then_some((2.0, colors().text)));
        // not in `tf.md` yet: the ring is dashed, and the circle lets the ground through
        let dashed = transient(self.id) || REWORKED.with(|r| r.borrow().contains(&self.id));
        let mut shapes = Vec::new();
        let fill = if dashed {
            color.gamma_multiply(0.35)
        } else {
            color
        };
        shapes.push(Shape::circle_filled(at, r, fill));
        // a ring of a pixel is seen from far away too
        let stroke = |(w, c): (f32, Color32)| Stroke::new((w * z).max(1.5), c);
        if dashed {
            let stroke = stroke(ring.unwrap_or((1.5, color)));
            let line = outline(Rect::from_center_size(at, Vec2::splat(2.0 * r)), r);
            let (dash, gap) = ((6.0 * z).max(2.0), (4.0 * z).max(1.5));
            shapes.extend(Shape::dashed_line(&line, stroke, dash, gap));
        } else if let Some(ring) = ring {
            let stroke = stroke(ring);
            shapes.push(Shape::circle_stroke(
                at,
                r + 1.5 * z + stroke.width / 2.0,
                stroke,
            ));
        }
        if AWAITING.with(|a| a.borrow().contains(&self.id)) {
            let light = pulse(ctx.ctx.input(|i| i.time));
            let color = colors().orange.gamma_multiply(light);
            let corner = at + Vec2::new(0.8, -0.8) * r;
            shapes.push(Shape::circle_filled(
                corner,
                (5.0 * z).max(2.0),
                fade(color),
            ));
        }
        let looked_at = border.is_some() || self.hot;
        if z >= TITLES || looked_at {
            shapes.extend(self.title_under(
                ctx,
                at + Vec2::new(0.0, r + 4.0 * z),
                looked_at,
                &fade,
            ));
        }
        if seen < 1.0 {
            for s in &mut shapes {
                adjust_colors(s, move |c| *c = c.gamma_multiply(seen));
            }
        }
        shapes
    }

    /// The title of a node, its top in the middle at `top`: two rows at most. One that is looked at is read
    /// at every zoom, and lies wholly over its neighbours.
    fn title_under(
        &self,
        ctx: &DrawContext,
        top: Pos2,
        looked_at: bool,
        fade: &dyn Fn(Color32) -> Color32,
    ) -> Vec<Shape> {
        let z = ctx.meta.canvas_to_screen_size(1.0);
        let z = if looked_at { z.max(1.0) } else { z };
        let mut lines = self.label.splitn(3, '\n');
        let (id, title) = match (lines.next(), lines.next()) {
            (Some(id), Some(title)) => (id, title),
            (only, _) => ("", only.unwrap_or("")),
        };
        let (_, _, struck) = id_line(id);
        let color = fade(colors().text);
        let font = FontId::new(12.0 * z, FontFamily::Proportional);
        let mut job = LayoutJob::simple(title.to_string(), font, color, ROOM.0 * z);
        if struck {
            job.sections[0].format.strikethrough = Stroke::new(1.2 * z, color);
        }
        job.halign = eframe::egui::Align::Center;
        job.wrap.max_rows = 2;
        job.wrap.overflow_character = Some('…');
        let galley = ctx.ctx.fonts_mut(|f| f.layout_job(job));
        // the areas under it add up to a pale ground, where no text can be read
        let ground = match looked_at {
            true => colors().panel,
            false => fade(colors().panel).gamma_multiply(0.7),
        };
        let under = galley.rect.translate(top.to_vec2());
        let under = under.expand2(Vec2::new(4.0, 1.0) * z);
        let mut shapes =
            vec![
                RectShape::filled(under, CornerRadius::same((4.0 * z).min(20.0) as u8), ground)
                    .into(),
            ];
        shapes.push(TextShape::new(top, galley, color).into());
        shapes
    }

    /// The priority and the tags as a row of chips at the bottom of the card, each in its colour; the ones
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
        let new = NEW_TAGS.with(|t| t.borrow().get(&self.id).cloned());
        let new = new.unwrap_or_default();
        for (i, tag) in tags.iter().enumerate() {
            let dashed = new.iter().any(|t| t == tag);
            let dark = if dashed { fade(colors().text) } else { dark };
            let rest = tags.len() - i;
            let (tag, color) = match Priority::of_mark(tag) {
                Some(p) => (p.name(), p.color()),
                None => (*tag, theme::tag(tag)),
            };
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
            let color = fade(color);
            let round = CornerRadius::same((height / 2.0) as u8);
            if dashed {
                let line = outline(r.shrink(0.6 * z), height / 2.0);
                let stroke = Stroke::new(1.2 * z, color);
                shapes.extend(Shape::dashed_line(&line, stroke, 4.0 * z, 2.5 * z));
            } else {
                shapes.push(RectShape::filled(r, round, color).into());
            }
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
        if self.is_node() {
            return self.pos + dir.normalized() * NODE / 2.0;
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
        // a card that is not drawn takes no pointer
        let seen = SEEN.with(|s| s.borrow().get(&self.id).copied());
        if seen.is_some_and(|s| s <= 0.0) {
            return false;
        }
        if self.is_node() {
            return self.pos.distance(pos) <= NODE / 2.0;
        }
        let (w, h) = size();
        Rect::from_center_size(self.pos, Vec2::new(w, h)).contains(pos)
    }

    fn shapes(&mut self, ctx: &DrawContext) -> Vec<Shape> {
        if self.is_node() {
            return self.node_shapes(ctx);
        }
        let z = ctx.meta.canvas_to_screen_size(1.0);
        let (w, h) = size();
        let rect =
            Rect::from_center_size(ctx.meta.canvas_to_screen_pos(self.pos), Vec2::new(w, h) * z);
        // out of view: laying out its texts is most of the work of a card
        let seen = SEEN.with(|s| s.borrow().get(&self.id).copied());
        let seen = seen.filter(|_| !self.whole).unwrap_or(1.0);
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
        let (width, edge) = match self.border() {
            Some(border) => border,
            None if self.hot => (2.0, accent),
            None => (1.0, accent.gamma_multiply(0.6)),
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
        let (id, kind, struck) = id_line(id);
        // the type is a filled badge in the corner, as the chip of the filter that is on: it is a
        // block of colour also where no text can be read
        let mut right = rect.right() - 6.0 * z;
        if let Some(kind) = kind {
            let at = badge_place(rect, z);
            shapes.extend(badge(ctx.ctx, at, kind, fade));
            right = at.left() - 4.0 * z;
        }
        if let Some(mut dot) = awaits {
            dot.translate(Vec2::new(right - rect.right() + 4.0 * z, 0.0));
            shapes.push(dot);
            right -= 16.0 * z;
        }
        let one_line = |text: String, room: f32| {
            ctx.ctx.fonts_mut(|f| {
                let mut job = LayoutJob::simple(text, line_font(z), fade(colors().muted), room);
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                job.wrap.overflow_character = Some('…');
                f.layout_job(job)
            })
        };
        // the time, the icon and the marks; a card of a plan has a key, and nothing to copy
        let (id, marks) = match id.split_once(' ').filter(|_| !transient(self.id)) {
            Some(_) => match id.split_once(DOT) {
                Some((time, marks)) => (time.to_string(), marks.to_string()),
                None => (id, String::new()),
            },
            None => (id, String::new()),
        };
        let id_galley = one_line(id, right - x);
        let id_pos = Pos2::new(x, rect.top() + 7.0 * z);
        if !transient(self.id) {
            let at = copy_place(ctx.ctx, rect, z);
            let done = COPIED.with(Cell::get) == Some(self.id);
            let color = fade(if done { colors().green } else { colors().muted });
            shapes.extend(copy_icon(at, z, done, color, fill));
            let from = at.right() + 6.0 * z;
            if !marks.is_empty() && right - from > 10.0 * z {
                let marks = one_line(marks, right - from);
                let pos = Pos2::new(from, id_pos.y);
                shapes.push(TextShape::new(pos, marks, colors().muted).into());
            }
        }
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
            if struck {
                // as thick as a stroke of the letters, at every zoom
                job.sections[0].format.strikethrough = Stroke::new(1.2 * z, fade(colors().text));
            }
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
    fn the_icon_and_the_badge_are_apart_and_on_the_card_at_every_zoom() {
        let ctx = Context::default();
        for z in [0.2, 0.7, 1.0, 2.5] {
            // the fonts are there after the first frame
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::new(40.0, 30.0), Vec2::new(W, H) * z);
                let (copy, badge) = (copy_place(ui.ctx(), rect, z), badge_place(rect, z));
                assert!(rect.contains_rect(copy) && rect.contains_rect(badge), "{z}");
                assert!(copy.right() < badge.left(), "{z}: {copy} {badge}");
                let at = |id, p| spot(ui.ctx(), rect, z, id, p);
                assert_eq!(at(1, copy.center()), Some(Spot::Copy));
                assert_eq!(at(1, badge.center()), Some(Spot::Badge));
                assert_eq!(at(1, rect.center()), None);
                // a card of a plan has no id to copy
                assert_eq!(at(crate::model::TRANSIENT, copy.center()), None);
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn a_node_is_hit_in_its_circle_and_a_card_in_its_box() {
        let card = Card {
            id: 1,
            pos: Pos2::new(10.0, 10.0),
            color: None,
            label: String::new(),
            hot: false,
            selected: false,
            whole: false,
        };
        let inside = |x: f32, y: f32| {
            let at = Pos2::new(10.0 + x, 10.0 + y);
            DisplayNode::<Payload, (), Directed, DefaultIx>::is_inside(&card, at)
        };
        assert!(inside(100.0, 0.0) && inside(12.0, 12.0));
        set_nodes(true);
        assert!(inside(0.0, 13.0) && !inside(12.0, 12.0) && !inside(100.0, 0.0));
        let edge = DisplayNode::<Payload, (), Directed, DefaultIx>::closest_boundary_point(
            &card,
            Vec2::new(3.0, 4.0),
        );
        assert!((edge.distance(card.pos) - NODE / 2.0).abs() < 0.01);
        set_nodes(false);
    }

    #[test]
    fn the_type_leaves_the_id_line_for_its_badge() {
        let of = |line| id_line(line);
        assert_eq!(
            of("12  · draft  · bug  · blocked"),
            ("12  · draft  · blocked".to_string(), Some(Kind::Bug), false)
        );
        assert_eq!(of("12"), ("12".to_string(), None, false));
        // a cancelled task: no word of it, the title is struck
        assert_eq!(
            of("12  · bug  · rip"),
            ("12".to_string(), Some(Kind::Bug), true)
        );
        let q1 = of("q1  · awaiting answer  · question");
        assert_eq!(
            q1,
            (
                "q1  · awaiting answer".to_string(),
                Some(Kind::Question),
                false
            )
        );
    }
}
