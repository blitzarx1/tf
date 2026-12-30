//! References to tasks in any text: the ids of a line and of a markdown text become links, and the card
//! of a task shows beside the pointer that is on a link of it. An id is known by its form (the time a
//! task was made, ten digits or more) and by the task it names: any other number stays text.

use crate::card::{self, Card};
use crate::model::{self, Input};
use crate::theme::{self, colors};
use eframe::egui::{self, pos2, Id, LayerId, Order, Pos2, Rect, Response, RichText, Ui, Vec2};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use egui_graphs::{DrawContext, MetadataFrame, SettingsStyle};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// The digits of the shortest id: a shorter number in a text is a number.
const DIGITS: usize = 10;
/// The free room between the pointer and the card, in points.
const GAP: f32 = 14.0;

#[derive(Debug, PartialEq)]
pub enum Piece<'a> {
    Text(&'a str),
    Id(u64),
}

/// Where the known ids of `text` are. A number inside of a word, a path or a file name is none.
fn ids(text: &str, known: &dyn Fn(u64) -> bool) -> Vec<(Range<usize>, u64)> {
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '/');
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(from) = text[at..].find(|c: char| c.is_ascii_digit()) {
        let from = at + from;
        let rest = &text[from..];
        let len = rest.find(|c: char| !c.is_ascii_digit());
        let to = from + len.unwrap_or(rest.len());
        at = to;
        let before = text[..from].chars().next_back();
        let mut after = text[to..].chars();
        let next = after.next();
        // the dot of `1798.md` goes on with the name, the one of a sentence ends it
        let name = next == Some('.') && after.next().is_some_and(word);
        let joined = name || next.is_some_and(word) || before.is_some_and(|c| word(c) || c == '.');
        if to - from < DIGITS || joined {
            continue;
        }
        if let Some(id) = text[from..to].parse().ok().filter(|id| known(*id)) {
            out.push((from..to, id));
        }
    }
    out
}

/// `text` cut at the known ids in it.
pub fn split<'a>(text: &'a str, known: &dyn Fn(u64) -> bool) -> Vec<Piece<'a>> {
    let mut out = Vec::new();
    let mut at = 0;
    for (range, id) in ids(text, known) {
        if range.start > at {
            out.push(Piece::Text(&text[at..range.start]));
        }
        out.push(Piece::Id(id));
        at = range.end;
    }
    if at < text.len() || out.is_empty() {
        out.push(Piece::Text(&text[at..]));
    }
    out
}

/// The markdown `text` with each known id as a formula, `$<id>$`: a formula is the one inline part the
/// markdown view lets the page draw by itself (`Texts::show`). An id in code is one when the code has
/// nothing but it and a sign of a link of tf (`<`, `>`, `^`). A code block and a link stay as they are, and
/// a `$` of the text stays a dollar.
pub fn rewrite(text: &str, known: &dyn Fn(u64) -> bool) -> String {
    // what is put in place of which part of the text
    let mut puts: Vec<(Range<usize>, String)> = Vec::new();
    // the parts where a dollar is no formula by itself
    let mut raw: Vec<Range<usize>> = Vec::new();
    let mut inside = 0;
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES;
    let quiet = |t: &Tag| matches!(t, Tag::CodeBlock(_) | Tag::Link { .. } | Tag::Image { .. });
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(t) if quiet(&t) => {
                inside += 1;
                if matches!(t, Tag::CodeBlock(_)) {
                    raw.push(range);
                }
            }
            Event::End(TagEnd::CodeBlock | TagEnd::Link | TagEnd::Image) => inside -= 1,
            Event::Text(_) if inside == 0 => {
                let found = ids(&text[range.clone()], known).into_iter();
                puts.extend(found.map(|(r, id)| {
                    let at = range.start + r.start..range.start + r.end;
                    (at, format!("${id}$"))
                }));
            }
            Event::Code(code) => {
                let bare = code.trim_start_matches(['<', '>', '^']);
                let sign = &code[..code.len() - bare.len()];
                match split(bare, known)[..] {
                    [Piece::Id(id)] if inside == 0 && sign.len() < 2 => {
                        // escaped: a `>` that starts a line is a quote
                        let sign = sign.chars().map(|c| format!("\\{c}")).collect::<String>();
                        puts.push((range, format!("{sign}${id}$")));
                    }
                    _ => raw.push(range),
                }
            }
            Event::Html(_) | Event::InlineHtml(_) => raw.push(range),
            _ => {}
        }
    }
    let covered = |at: usize| {
        let put = puts.iter().any(|(r, _)| r.contains(&at));
        put || raw.iter().any(|r| r.contains(&at))
    };
    let escaped = |at: usize| {
        let back = text[..at].bytes().rev().take_while(|b| *b == b'\\');
        back.count() % 2 == 1
    };
    let dollars = text.match_indices('$').map(|(at, _)| at);
    let dollars: Vec<_> = dollars
        .filter(|at| !covered(*at) && !escaped(*at))
        .map(|at| (at..at + 1, "\\$".to_string()))
        .collect();
    puts.extend(dollars);
    puts.sort_by_key(|(r, _)| r.start);
    let mut out = String::with_capacity(text.len() + 2 * puts.len());
    let mut at = 0;
    for (range, put) in puts {
        out.push_str(&text[at..range.start]);
        out.push_str(&put);
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// What the links of this frame do: the task under the pointer, and the clicked one, which the page focuses.
#[derive(Default)]
pub struct Links {
    pub hover: Cell<Option<u64>>,
    pub click: Cell<Option<u64>>,
}

impl Links {
    /// What the pointer does on the link `r` to the task `id`: a hover shows its card, a click focuses it.
    fn heed(&self, r: &Response, input: &Input, id: u64) {
        hover_card(r, input, id);
        if r.hovered() {
            self.hover.set(Some(id));
        }
        if r.clicked() {
            self.click.set(Some(id));
        }
    }

    /// A line of text, which wraps, with the ids in it as links; `look` gives the texts their size and colour.
    pub fn line(
        &self,
        ui: &mut Ui,
        input: &Input,
        text: &str,
        look: impl Fn(RichText) -> RichText,
    ) {
        let task = |id: u64| input.nodes.iter().find(|t| t.id == id);
        let pieces = split(text, &|id| task(id).is_some());
        if let [Piece::Text(text)] = pieces[..] {
            ui.add(egui::Label::new(look(RichText::new(text))).wrap());
            return;
        }
        ui.scope(|ui| {
            // the rows stand as close as those of a label
            ui.spacing_mut().interact_size.y = 0.0;
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for piece in pieces {
                    match piece {
                        Piece::Text(text) => drop(ui.label(look(RichText::new(text)))),
                        Piece::Id(id) => {
                            let color = link_color(task(id).is_some_and(rests));
                            let r = ui.link(look(RichText::new(id.to_string())).color(color));
                            self.heed(&r, input, id);
                        }
                    }
                }
            });
        });
    }
}

/// The task is closed or in the backlog.
pub fn rests(t: &model::Task) -> bool {
    use model::State;
    matches!(t.state, State::Done | State::Rip | State::Backlog)
}

/// A link to a task has the colour of a link whatever the state is, faded for a task that `rests`.
pub fn link_color(rests: bool) -> egui::Color32 {
    match rests {
        true => colors().link_faded,
        false => colors().link,
    }
}

/// The markdown texts of the page.
#[derive(Default)]
pub struct Texts {
    cache: CommonMarkCache,
    /// The rewritten texts by the ones they come from, of the tasks of one update.
    done: HashMap<String, String>,
    /// Every task, and whether it `rests`.
    known: Rc<HashMap<u64, bool>>,
    update: Option<u64>,
}

impl Texts {
    /// Shows the markdown `text`, with the ids of tasks in it as links. `update` counts the changes of `input`.
    pub fn show(&mut self, ui: &mut Ui, (input, update): (&Input, u64), links: &Links, text: &str) {
        if self.update != Some(update) {
            self.update = Some(update);
            self.known = Rc::new(input.nodes.iter().map(|t| (t.id, rests(t))).collect());
            self.done.clear();
        }
        if !self.done.contains_key(text) {
            let new = rewrite(text, &|id| self.known.contains_key(&id));
            self.done.insert(text.to_string(), new);
        }
        // the function of the view may borrow nothing: the links it draws are handed out
        let drawn: Rc<RefCell<Vec<(u64, Response)>>> = Rc::default();
        let (known, out) = (self.known.clone(), drawn.clone());
        let draw = move |ui: &mut Ui, tex: &str, _: bool| {
            let id = tex.parse().ok();
            match id.and_then(|id| Some((id, *known.get(&id)?))) {
                Some((id, rests)) => {
                    let r = ui.link(RichText::new(tex).color(link_color(rests)));
                    out.borrow_mut().push((id, r));
                }
                None => drop(ui.label(tex)),
            }
        };
        let view = CommonMarkViewer::new().render_math_fn(Some(&draw));
        view.show(ui, &mut self.cache, &self.done[text]);
        for (id, r) in drawn.borrow().iter() {
            links.heed(r, input, *id);
        }
    }
}

/// Where the card of `size` goes on `screen` for the pointer at `at`: over it, on the side with more room.
/// Under the pointer is the next line, and the hint of a button.
fn place(at: Pos2, size: Vec2, screen: Rect) -> Rect {
    let x = match at.x < screen.center().x {
        true => at.x + GAP,
        false => at.x - GAP - size.x,
    };
    let last = (screen.max - size).max(screen.min);
    let min = pos2(x, at.y - GAP - size.y).clamp(screen.min, last);
    Rect::from_min_size(min, size)
}

/// While the pointer is on `r`, the card of the task `id` is beside it, as the graph has it. It is only
/// painted, over everything: it never takes the click of what is under it.
pub fn hover_card(r: &Response, input: &Input, id: u64) {
    let at = r.ctx.pointer_hover_pos().filter(|_| r.hovered());
    let task = input.nodes.iter().find(|t| t.id == id);
    let (Some(at), Some(task)) = (at, task) else {
        return;
    };
    let place = place(at, card::size().into(), r.ctx.content_rect());
    let layer = LayerId::new(Order::Tooltip, Id::unique("the card of a link"));
    let painter = r.ctx.layer_painter(layer);
    let mut meta = MetadataFrame::new(None);
    (meta.zoom, meta.pan) = (1.0, Vec2::ZERO);
    let ctx = DrawContext {
        ctx: &r.ctx,
        painter: &painter,
        style: &SettingsStyle::new(),
        is_directed: true,
        meta: &meta,
    };
    let shade = r.ctx.global_style().visuals.popup_shadow;
    painter.add(shade.as_shape(place, 6));
    // the bars are quiet, the card is the one of the graph
    let card = theme::full(|| Card::of(task).shapes_at(place.center(), &ctx));
    painter.extend(card);
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u64 = 1_798_625_557;
    const B: u64 = 1_798_626_267;

    fn known(id: u64) -> bool {
        id == A || id == B
    }

    #[test]
    fn a_line_is_cut_at_the_known_ids() {
        use Piece::{Id, Text};
        let of = |text| split(text, &known);
        assert_eq!(
            of("after 1798625557, 1798626267."),
            [Text("after "), Id(A), Text(", "), Id(B), Text(".")]
        );
        assert_eq!(of("<1798625557"), [Text("<"), Id(A)]);
        assert_eq!(of("1798625557"), [Id(A)]);
        assert_eq!(of(""), [Text("")]);
        for text in [
            "1798625558 is no task",
            "42 tasks",
            "images/1798625557-1.png",
            ".worktrees/1798625557",
            "1798625557.md",
            "v1798625557",
            "11798625557",
            "0.1798625557",
        ] {
            assert_eq!(of(text), [Text(text)]);
        }
    }

    #[test]
    fn an_id_in_markdown_is_a_formula_and_a_dollar_stays_a_dollar() {
        let of = |text| rewrite(text, &known);
        assert_eq!(of("see 1798625557: it"), "see $1798625557$: it");
        assert_eq!(of("* **1798625557** x"), "* **$1798625557$** x");
        assert_eq!(of("# the 1798625557\n\nx"), "# the $1798625557$\n\nx");
        assert_eq!(of("it is `1798625557`"), "it is $1798625557$");
        assert_eq!(
            of("`<1798625557` `^1798626267`"),
            "\\<$1798625557$ \\^$1798626267$"
        );
        // a command, a block of code and a link stay
        for text in [
            "`tf work 1798625557`",
            "```\n1798625557 $x$\n```",
            "[1798625557](http://a.b/1798625557)",
            "`$HOME` and <b>",
            "nothing",
        ] {
            assert_eq!(of(text), text);
        }
        assert_eq!(of("$4 in, $20 out"), "\\$4 in, \\$20 out");
        assert_eq!(of("a \\$ b"), "a \\$ b");
        // the ids are found with letters of more than a byte before them
        assert_eq!(of("после 1798625557 – да"), "после $1798625557$ – да");
    }

    #[test]
    fn the_card_is_over_the_pointer_on_the_side_with_more_room() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 800.0));
        let size = egui::vec2(240.0, 96.0);
        let left = place(pos2(100.0, 400.0), size, screen);
        assert_eq!(left.left_bottom(), pos2(114.0, 386.0));
        let right = place(pos2(900.0, 400.0), size, screen);
        assert_eq!(right.right_bottom(), pos2(886.0, 386.0));
        assert_eq!(place(pos2(100.0, 5.0), size, screen).top(), 0.0);
        // a screen that is too small for it
        let small = Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 50.0));
        assert_eq!(place(pos2(10.0, 10.0), size, small).min, Pos2::ZERO);
    }
}
