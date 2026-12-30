//! The window that creates a task: one modal in the middle of the page with the project, the type, the
//! title, the description, the tags, the links and the images that are dropped on the page while it is open. It is opened with ctrl+n or by the link in the right bar, and the server has
//! `tf new` write what it sends. The project is there from the start: the one whose area takes the most of
//! the canvas (`largest`). What is typed stays until a task is created, also when the window is closed.

use crate::app::{chip, fit, flat_input, groom_model_row, hover, plain_chip, send, Msg, NAMES};
use crate::model::{self, Input, Kind, State, Tag};
use crate::theme::{self, colors};
use eframe::egui::{self, Key, RichText};
use std::collections::{BTreeMap, BTreeSet};

/// How far the window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stage {
    #[default]
    Closed,
    /// It was asked for: it is drawn once the canvas is measured for the project.
    Asked,
    Open,
    /// The server writes the task.
    Sent,
}

/// The fields that offer names while they are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Project,
    Tags,
}

/// How the new task is linked with another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    #[default]
    After,
    Before,
    Cause,
}

impl Link {
    const ALL: [Link; 3] = [Link::After, Link::Before, Link::Cause];

    fn name(self) -> &'static str {
        match self {
            Link::After => "blocked by",
            Link::Before => "blocks",
            Link::Cause => "caused by",
        }
    }
}

/// The id and the beginning of the title of a task, for a chip.
fn short(id: u64, title: &str) -> String {
    let mut start: String = title.chars().take(40).collect();
    if start.len() < title.len() {
        start.push('…');
    }
    format!("{id} {start}")
}

/// The most bytes of one image, and of all of them: the limits of the server (`images` of the cli).
const MOST: usize = 10 * 1024 * 1024;
const MOST_ALL: usize = 30 * 1024 * 1024;

/// An image that was dropped on the window.
pub struct Image {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Whether `bytes` start as a PNG, a JPEG, a GIF or a WebP does. The server looks again, and names the file by it.
fn is_image(bytes: &[u8]) -> bool {
    let webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    let starts: [&[u8]; 4] = [b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff", b"GIF87a", b"GIF89a"];
    webp || starts.iter().any(|s| bytes.starts_with(s))
}

/// Reads a dropped file for the window `round`; what is in it comes as `Msg::Dropped`. A browser reads it while
/// the page goes on.
fn read(file: egui::DroppedFileHandle, round: u64, ctx: &egui::Context) {
    let name = file.path().file_name().map(|n| n.to_string_lossy());
    let name = name.unwrap_or_default().into_owned();
    #[cfg(target_arch = "wasm32")]
    {
        let ctx = ctx.clone();
        // a large file is not read at all
        let size = file.web_file().map_or(0.0, |f| f.size());
        wasm_bindgen_futures::spawn_local(async move {
            let bytes = match size > MOST as f64 {
                true => Err("it is larger than 10 MB".to_string()),
                false => file.bytes_async().await,
            };
            send(Msg::Dropped(round, name, bytes));
            ctx.request_repaint();
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        send(Msg::Dropped(round, name, file.bytes()));
        ctx.request_repaint();
    }
}

#[derive(Default)]
pub struct NewTask {
    pub stage: Stage,
    /// The project that gets the task: a label of `Input::roots`.
    pub root: String,
    pub kind: Kind,
    pub title: String,
    pub desc: String,
    pub tags: Vec<String>,
    /// The tasks it is linked with, in the order they were chosen; a task has one link at most.
    pub links: Vec<(Link, u64)>,
    /// The kind of the next link.
    link_as: Link,
    link_query: String,
    /// The tasks that were selected on the page when the window opened: they are offered first.
    picked: Vec<u64>,
    /// The input of the links offers tasks; then `field` is None.
    linking: bool,
    pub images: Vec<Image>,
    /// How many dropped files are read now, and the number of the task that is typed: a file that was dropped for
    /// an earlier one is not for this one.
    reading: usize,
    round: u64,
    /// The id of the model for `create and groom`; empty for the one of the hook.
    pub groom_model: String,
    /// What is typed in the inputs of the project and of the tags.
    root_query: String,
    tag_query: String,
    /// The field whose names are offered, and the one of them the arrow keys chose.
    field: Option<Field>,
    at: Option<usize>,
    /// The input that gets the keyboard from the next frame on. Not at once: an input that is drawn later in this
    /// frame would read what was typed in the one before it.
    next: Option<&'static str>,
    /// Why the server did not create the task.
    pub why: String,
}

/// The ids of the inputs.
pub fn input_id(name: &str) -> egui::Id {
    egui::Id::unique(("new-task", name))
}

/// The registered project that holds the project `path` (`Task::projects`): the nearest one.
pub fn holder<'a>(path: &str, roots: &'a [String]) -> Option<&'a String> {
    let holds = |r: &&String| {
        let below = path.strip_prefix(r.as_str());
        below.is_some_and(|b| b.is_empty() || b.starts_with('/'))
            || *r == "~" && !path.starts_with('/')
    };
    // the home folder holds every other one
    let depth = |r: &&String| if *r == "~" { 0 } else { r.len() };
    roots.iter().filter(holds).max_by_key(depth)
}

/// The name whose areas take the most of `canvas`; of equal ones the first by name. None when no area is
/// in view.
pub fn largest(areas: &[(String, egui::Rect)], canvas: egui::Rect) -> Option<String> {
    let mut seen: BTreeMap<&str, f32> = BTreeMap::new();
    for (name, area) in areas {
        let part = area.intersect(canvas);
        if part.is_positive() {
            *seen.entry(name).or_default() += part.area();
        }
    }
    let mut best: Option<(&str, f32)> = None;
    for (name, size) in seen {
        if best.is_none_or(|(_, most)| size > most) {
            best = Some((name, size));
        }
    }
    best.map(|(name, _)| name.to_string())
}

impl NewTask {
    pub fn is_open(&self) -> bool {
        self.stage != Stage::Closed
    }

    /// Asks for the window; it stays as it is when it is there.
    pub fn ask(&mut self) {
        if !self.is_open() {
            self.stage = Stage::Asked;
        }
    }

    /// Opens the asked window for the project `root`, with the tasks `picked` on the page.
    pub fn open(&mut self, root: String, picked: Vec<u64>) {
        (self.root, self.picked) = (root, picked);
        self.link_query.clear();
        self.linking = false;
        self.root_query.clear();
        (self.field, self.at) = (None, None);
        (self.stage, self.next) = (Stage::Open, Some("title"));
        self.why.clear();
    }

    /// The names a field offers for what is typed in it, the closest first.
    fn names(&self, field: Field, input: &Input) -> Vec<String> {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        let (tags, chosen, query): (Vec<Tag>, BTreeSet<String>, _) = match field {
            Field::Project => {
                count.extend(input.roots.iter().map(|r| (r.as_str(), 0)));
                for t in &input.nodes {
                    if let Some(n) = count.get_mut(t.root.as_str()) {
                        *n += 1;
                    }
                }
                (vec![], [self.root.clone()].into(), &self.root_query)
            }
            Field::Tags => {
                let tags = input.tags.iter().filter(|t| t.root == self.root);
                let tags: Vec<Tag> = tags.cloned().collect();
                let described = input.tags.iter().filter(|t| t.root == self.root);
                count.extend(described.map(|t| (t.name.as_str(), 0)));
                let mine = input.nodes.iter().filter(|t| t.root == self.root);
                for tag in mine.flat_map(|t| &t.tags) {
                    *count.entry(tag).or_default() += 1;
                }
                (tags, self.tags.iter().cloned().collect(), &self.tag_query)
            }
        };
        let fit = fit(&count, &tags, &chosen, query);
        fit.into_iter()
            .take(NAMES)
            .map(|(n, _)| n.to_string())
            .collect()
    }

    /// The typed tag, when the project has none of that name: it is offered as a new one.
    fn new_tag(&self, input: &Input) -> Option<String> {
        let word = self.tag_query.trim();
        let same = |t: &str| t == word;
        let known = input
            .tags
            .iter()
            .any(|t| t.root == self.root && same(&t.name));
        let mut mine = input.nodes.iter().filter(|t| t.root == self.root);
        let used = mine.any(|t| t.tags.iter().any(|t| same(t)));
        let none = word.is_empty() || word.contains(char::is_whitespace);
        (!none && !known && !used && !self.tags.iter().any(|t| same(t))).then(|| word.to_string())
    }

    /// Puts what was chosen in its field.
    fn take(&mut self, field: Field, name: String) {
        match field {
            Field::Project => {
                self.root = name;
                self.root_query.clear();
            }
            Field::Tags => {
                self.tags.push(name);
                self.tag_query.clear();
            }
        }
        self.at = None;
    }

    /// A field with chips: what is chosen, the input, and the names it offers under it. Enter takes the
    /// chosen name or the first, the arrow keys choose, a click takes one.
    fn pick_ui(&mut self, ui: &mut egui::Ui, field: Field, input: &Input) {
        let (id, hint) = match field {
            Field::Project => (input_id("project"), "another project"),
            Field::Tags => (input_id("tags"), "add a tag"),
        };
        let has = ui.memory(|m| m.has_focus(id));
        if has && self.field != Some(field) {
            (self.field, self.at) = (Some(field), None);
            self.linking = false;
        }
        let color = |name: &str| match field {
            Field::Project => theme::project(name),
            Field::Tags => theme::tag(name),
        };
        let query_is_empty = match field {
            Field::Project => self.root_query.is_empty(),
            Field::Tags => self.tag_query.is_empty(),
        };
        let key = |k| has && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if field == Field::Tags && query_is_empty && key(Key::Backspace) {
            self.tags.pop();
        }
        // the input loses the keyboard with enter: it is taken here, so that it stays
        let enter = key(Key::Enter);
        let (down, up) = (key(Key::ArrowDown), key(Key::ArrowUp));
        let chips = match field {
            Field::Project => !self.root.is_empty(),
            Field::Tags => !self.tags.is_empty(),
        };
        if chips {
            let mut out = None;
            ui.horizontal_wrapped(|ui| match field {
                Field::Project => {
                    let sense = egui::Sense::hover();
                    ui.add(chip(&self.root, color(&self.root)).sense(sense))
                        .on_hover_text("the task goes to the `tf.md` of this project");
                }
                Field::Tags => {
                    for (i, t) in self.tags.iter().enumerate() {
                        let r = ui.add(chip(&format!("{t} ×"), color(t)));
                        let says = model::meaning(&input.tags, &self.root, t);
                        if hover(r, says.unwrap_or_default()).clicked() {
                            out = Some(i);
                        }
                    }
                }
            });
            if let Some(i) = out {
                self.tags.remove(i);
            }
        }
        let query = match field {
            Field::Project => &mut self.root_query,
            Field::Tags => &mut self.tag_query,
        };
        if flat_input(ui, query, hint, id).changed() {
            self.at = None;
        }
        if self.field != Some(field) {
            return;
        }
        let mut offers: Vec<(String, bool)> = self
            .names(field, input)
            .into_iter()
            .map(|n| (n, false))
            .collect();
        if field == Field::Tags {
            offers.extend(self.new_tag(input).map(|n| (n, true)));
        }
        if down && !offers.is_empty() {
            let next = self.at.map_or(0, |at| at + 1);
            self.at = Some(next.min(offers.len() - 1));
        }
        if up {
            self.at = self.at.and_then(|at| at.checked_sub(1));
        }
        let mut taken = None;
        ui.horizontal_wrapped(|ui| {
            for (i, (name, new)) in offers.iter().enumerate() {
                let text = match new {
                    true => format!("new tag {name}"),
                    false => name.clone(),
                };
                let mut c = chip(&text, color(name));
                if self.at == Some(i) {
                    c = c.stroke(egui::Stroke::new(2.0, colors().gold));
                }
                let says = match field {
                    Field::Project => None,
                    Field::Tags => model::meaning(&input.tags, &self.root, name),
                };
                if hover(ui.add(c), says.unwrap_or_default()).clicked() {
                    taken = Some(name.clone());
                }
            }
            if offers.is_empty() && field == Field::Project {
                ui.weak("no such project");
            }
        });
        let empty = match field {
            Field::Project => self.root_query.trim().is_empty(),
            Field::Tags => self.tag_query.trim().is_empty(),
        };
        if enter {
            if !empty || self.at.is_some() {
                let at = self.at.unwrap_or(0);
                taken = offers.into_iter().nth(at).map(|(name, _)| name);
            } else if field == Field::Project {
                self.next = Some("title");
            }
        }
        if let Some(name) = taken {
            self.take(field, name);
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
    }

    /// The tasks the input of the links offers. With a text the ones it finds, the closest first; with none the
    /// ones that were selected on the page, then the newest open ones of the project. A task that is linked
    /// already is none of them, nor is a card of a plan.
    fn link_offers<'a>(&self, input: &'a Input) -> Vec<&'a model::Task> {
        let query = self.link_query.trim();
        let free = |t: &&model::Task| t.plan.is_none() && !self.links.iter().any(|l| l.1 == t.id);
        let newest = |t: &model::Task| std::cmp::Reverse(t.id);
        let all = input.nodes.iter().filter(free);
        if !query.is_empty() {
            let mut found: Vec<_> = all
                .filter_map(|t| Some((tf_search::task(query, &t.name(), &t.title, &t.body)?, t)))
                .collect();
            found.sort_by_key(|(fits, t)| (*fits, newest(t)));
            return found.into_iter().map(|(_, t)| t).take(NAMES).collect();
        }
        let picked = |t: &model::Task| self.picked.contains(&t.id);
        let open = |t: &model::Task| {
            !matches!(t.state, State::Done | State::Rip)
                && t.kind != Kind::Job
                && t.root == self.root
        };
        let mut some: Vec<_> = all.filter(|t| picked(t) || open(t)).collect();
        some.sort_by_key(|t| (!picked(t), newest(t)));
        some.truncate(NAMES);
        some
    }

    /// The links: the chosen ones, where a click takes one out, the kind of the next one, and the input that finds
    /// a task. The keys are the ones of `pick_ui`.
    fn links_ui(&mut self, ui: &mut egui::Ui, input: &Input) {
        let id = input_id("links");
        let has = ui.memory(|m| m.has_focus(id));
        if has && !self.linking {
            (self.field, self.at, self.linking) = (None, None, true);
        }
        let key = |k| has && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        if self.link_query.is_empty() && key(Key::Backspace) {
            self.links.pop();
        }
        let enter = key(Key::Enter);
        let (down, up) = (key(Key::ArrowDown), key(Key::ArrowUp));
        let mut out = None;
        if !self.links.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (i, (link, other)) in self.links.iter().enumerate() {
                    let task = input.nodes.iter().find(|t| t.id == *other);
                    let title = task.map_or("", |t| t.title.as_str());
                    let text = format!("{} {} ×", link.name(), short(*other, title));
                    let color = task.map_or(colors().muted, model::Task::color);
                    if hover(ui.add(chip(&text, color)), title).clicked() {
                        out = Some(i);
                    }
                }
            });
        }
        if let Some(i) = out {
            self.links.remove(i);
        }
        ui.horizontal_wrapped(|ui| {
            for link in Link::ALL {
                let b = match self.link_as == link {
                    true => chip(link.name(), colors().green),
                    false => plain_chip(link.name()),
                };
                let says = match link {
                    Link::After => "the task you find is done first",
                    Link::Before => "the task you find waits for the new one",
                    Link::Cause => "the new task came from the one you find; it orders nothing",
                };
                if ui.add(b).on_hover_text(says).clicked() {
                    self.link_as = link;
                    self.next = Some("links");
                }
            }
        });
        if flat_input(ui, &mut self.link_query, "find a task by words or id", id).changed() {
            self.at = None;
        }
        if !self.linking {
            return;
        }
        let offers = self.link_offers(input);
        if down && !offers.is_empty() {
            let next = self.at.map_or(0, |at| at + 1);
            self.at = Some(next.min(offers.len() - 1));
        }
        if up {
            self.at = self.at.and_then(|at| at.checked_sub(1));
        }
        let mut taken = None;
        ui.horizontal_wrapped(|ui| {
            for (i, t) in offers.iter().enumerate() {
                let mut c = chip(&short(t.id, &t.title), t.color());
                if self.at == Some(i) {
                    c = c.stroke(egui::Stroke::new(2.0, colors().gold));
                }
                let says = format!("{}\n\n{} · {}", t.title, t.status().0, t.root);
                if hover(ui.add(c), &says).clicked() {
                    taken = Some(t.id);
                }
            }
            if offers.is_empty() && !self.link_query.trim().is_empty() {
                ui.weak("no such task");
            }
        });
        // with nothing typed enter takes only what the arrow keys chose
        if enter && (self.at.is_some() || !self.link_query.trim().is_empty()) {
            taken = offers.get(self.at.unwrap_or(0)).map(|t| t.id);
        }
        if let Some(other) = taken {
            self.links.push((self.link_as, other));
            self.link_query.clear();
            self.at = None;
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
    }

    /// The types, of which one is always on: it has its colour, and a click on another one takes it.
    fn kind_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for kind in Kind::ALL {
                let b = match self.kind == kind {
                    true => chip(kind.name(), kind.color().unwrap_or(colors().green)),
                    false => plain_chip(kind.name()),
                };
                let says = match kind {
                    Kind::Task => "a plain task",
                    Kind::Bug => "something works wrong: the root cause is found first",
                    Kind::Question => "it is answered, not implemented",
                    Kind::Job => "work that is done many times, run with `tf -j`",
                };
                if ui.add(b).on_hover_text(says).clicked() {
                    self.kind = kind;
                }
            }
        });
    }

    /// Takes the files that were dropped on the page, while the window waits for the owner.
    fn drops(&mut self, ctx: &egui::Context) {
        let files = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if self.stage != Stage::Open || files.is_empty() {
            return;
        }
        self.why.clear();
        for file in files {
            self.reading += 1;
            read(file, self.round, ctx);
        }
    }

    /// A file that was dropped for the task `round` is read: an image is attached, any other one is refused.
    pub fn dropped(&mut self, round: u64, name: String, bytes: Result<Vec<u8>, String>) {
        if round != self.round {
            return;
        }
        self.reading = self.reading.saturating_sub(1);
        let all: usize = self.images.iter().map(|i| i.bytes.len()).sum();
        let bytes = bytes.and_then(|b| match b.len() {
            n if n > MOST => Err("it is larger than 10 MB".into()),
            _ if !is_image(&b) => Err("it is no PNG, JPEG, GIF or WebP image".into()),
            n if all + n > MOST_ALL => Err("the images are larger than 30 MB together".into()),
            _ => Ok(b),
        });
        match bytes {
            Ok(bytes) => self.images.push(Image { name, bytes }),
            Err(why) => {
                let gap = if self.why.is_empty() { "" } else { "\n" };
                self.why += &format!("{gap}`{name}` is not attached: {why}");
            }
        }
    }

    /// The images as chips, where a click takes one out, and where to drop one.
    fn images_ui(&mut self, ui: &mut egui::Ui) {
        let over = ui.input(|i| !i.raw.hovered_files.is_empty());
        let mut out = None;
        ui.horizontal_wrapped(|ui| {
            for (i, image) in self.images.iter().enumerate() {
                let c = chip(&format!("{} ×", image.name), colors().teal);
                let size = image.bytes.len().div_ceil(1024);
                if hover(ui.add(c), &format!("{size} KB: a click takes it out")).clicked() {
                    out = Some(i);
                }
            }
            let (text, color) = match (over, self.reading) {
                (true, _) => ("drop images here", colors().gold),
                (_, 0) => ("drop PNG, JPEG, GIF or WebP files here", colors().muted),
                _ => ("reading …", colors().muted),
            };
            ui.label(RichText::new(text).small().color(color));
        });
        if let Some(i) = out {
            self.images.remove(i);
        }
    }

    /// The request of the task as it is typed: a line of JSON, then the bytes of the images.
    fn body(&self, groom: bool) -> Vec<u8> {
        let image = |i: &Image| serde_json::json!({"name": i.name, "size": i.bytes.len()});
        let links = |as_: Link| -> Vec<u64> {
            let of = self.links.iter().filter(|l| l.0 == as_);
            of.map(|l| l.1).collect()
        };
        let head = serde_json::json!({
            "root": self.root,
            "type": self.kind.name(),
            "title": self.title.trim(),
            "desc": self.desc,
            "tags": self.tags,
            "after": links(Link::After),
            "before": links(Link::Before),
            "cause": links(Link::Cause),
            "groom": groom,
            "model": self.groom_model,
            "images": self.images.iter().map(image).collect::<Vec<_>>(),
        });
        let mut out = head.to_string().into_bytes();
        out.push(b'\n');
        for i in &self.images {
            out.extend_from_slice(&i.bytes);
        }
        out
    }

    /// Draws the window while it is open. Returns the request when the owner creates the task. No key gets
    /// past it to the page.
    pub fn ui(&mut self, ctx: &egui::Context, input: &Input) -> Option<Vec<u8>> {
        self.drops(ctx);
        if !matches!(self.stage, Stage::Open | Stage::Sent) {
            return None;
        }
        let key = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if key(egui::Modifiers::NONE, Key::Escape) && self.stage == Stage::Open {
            self.stage = Stage::Closed;
            keep_keys(ctx);
            ctx.request_repaint();
            return None;
        }
        // the first frame of a window only measures it, and an input does not keep the keyboard in it
        if let Some(name) = self.next.filter(|_| self.stage == Stage::Open) {
            let id = input_id(name);
            match ctx.memory(|m| m.has_focus(id)) {
                true => self.next = None,
                false => ctx.memory_mut(|m| m.request_focus(id)),
            }
        }
        // before the inputs, for which it is a new line
        let all =
            key(egui::Modifiers::CTRL, Key::Enter) || key(egui::Modifiers::COMMAND, Key::Enter);
        let mut create = all.then_some(false);
        let page = ctx.content_rect();
        let width = (page.width() - 48.0).clamp(200.0, 560.0);
        let label = |ui: &mut egui::Ui, text: &str| {
            ui.add_space(6.0);
            ui.label(RichText::new(text).small().color(colors().muted));
        };
        let mut cancel = false;
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(14.0);
        let modal = egui::Modal::new(egui::Id::unique("new-task")).frame(frame);
        modal.show(ctx, |ui| {
            ui.set_width(width);
            ui.label(RichText::new("new task").strong());
            let most = (page.height() - 160.0).max(80.0);
            let scroll = egui::ScrollArea::vertical().max_height(most);
            scroll.show(ui, |ui| {
                ui.add_enabled_ui(self.stage == Stage::Open, |ui| {
                    label(ui, "project");
                    self.pick_ui(ui, Field::Project, input);
                    label(ui, "type");
                    self.kind_ui(ui);
                    label(ui, "title");
                    let id = input_id("title");
                    // taken before the inputs: the description would get it as a new line
                    let enter = ui.memory(|m| m.has_focus(id))
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
                    let title = flat_input(ui, &mut self.title, "one sentence", id);
                    if enter {
                        self.next = Some("description");
                    }
                    label(ui, "description");
                    let desc = desc_input(ui, &mut self.desc);
                    if title.has_focus() || desc.has_focus() {
                        (self.field, self.linking) = (None, false);
                    }
                    label(ui, "tags");
                    self.pick_ui(ui, Field::Tags, input);
                    label(ui, "links");
                    self.links_ui(ui, input);
                    label(ui, "images");
                    self.images_ui(ui);
                });
            });
            if !self.why.is_empty() {
                ui.add_space(6.0);
                let why = RichText::new(&self.why).color(colors().orange);
                ui.add(egui::Label::new(why).wrap());
            }
            label(ui, "for the grooming");
            ui.add_enabled_ui(self.stage == Stage::Open, |ui| {
                groom_model_row(ui, &input.models, &mut self.groom_model);
            });
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let ready = self.ready();
                ui.add_enabled_ui(ready, |ui| {
                    let text = RichText::new("create").color(colors().ink).strong();
                    let b = egui::Button::new(text).fill(colors().green);
                    let says = match self.kind {
                        Kind::Job => "a job, the last of the file (ctrl+enter)",
                        _ => "a draft, the last of the open tasks (ctrl+enter)",
                    };
                    if ui.add(b).on_hover_text(says).clicked() {
                        create = Some(false);
                    }
                    let says =
                        "the model above then writes it clearly and finds its tags and links; \
                                you accept what it finds";
                    let b = egui::Button::new("create and groom");
                    let b = ui.add_enabled(self.kind != Kind::Job, b);
                    let b = b.on_disabled_hover_text("a job is not groomed");
                    if b.on_hover_text(says).clicked() {
                        create = Some(true);
                    }
                });
                if self.stage == Stage::Sent {
                    ui.weak("is written …");
                } else {
                    cancel = ui.button("cancel").on_hover_text("esc").clicked();
                }
            });
        });
        keep_keys(ctx);
        if self.next.is_some() && self.stage == Stage::Open {
            ctx.request_repaint();
        }
        if cancel {
            self.stage = Stage::Closed;
            ctx.request_repaint();
            return None;
        }
        let groom = create.filter(|_| self.ready())?;
        (self.stage, self.why) = (Stage::Sent, String::new());
        ctx.request_repaint();
        Some(self.body(groom))
    }

    fn ready(&self) -> bool {
        let typed = !self.title.trim().is_empty() && !self.root.is_empty();
        self.stage == Stage::Open && typed && self.reading == 0
    }

    /// The task is written: the window closes and is empty the next time.
    pub fn created(&mut self) {
        *self = NewTask {
            round: self.round + 1,
            ..NewTask::default()
        };
    }

    /// The task is not written: the window stays, with all that was typed.
    pub fn refused(&mut self, why: &str) {
        (self.stage, self.why) = (Stage::Open, why.trim().to_string());
    }
}

/// The keys, the text and the wheel of this frame stop at the window.
fn keep_keys(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.events
            .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
        i.smooth_scroll_delta = egui::Vec2::ZERO;
    });
}

fn desc_input(ui: &mut egui::Ui, text: &mut String) -> egui::Response {
    let r = ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.extreme_bg_color = colors().input;
        v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        v.selection.stroke = egui::Stroke::new(1.0, colors().blue);
        ui.add(
            egui::TextEdit::multiline(text)
                .id(input_id("description"))
                .hint_text("what is wanted and why, in markdown")
                .margin(egui::vec2(8.0, 7.0))
                .desired_rows(6)
                .desired_width(f32::INFINITY),
        )
    });
    r.inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, w: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, 0.0), egui::vec2(w, 10.0))
    }

    #[test]
    fn the_project_with_the_largest_part_in_view_wins() {
        let canvas = at(0.0, 100.0);
        let named = |v: &[(&str, egui::Rect)]| {
            let v: Vec<_> = v.iter().map(|(n, r)| (n.to_string(), *r)).collect();
            largest(&v, canvas)
        };
        // the big one is out of view for the most part
        let got = named(&[("a", at(90.0, 900.0)), ("b", at(20.0, 30.0))]);
        assert_eq!(got.as_deref(), Some("b"));
        // the areas of one project count together
        let got = named(&[
            ("b", at(0.0, 30.0)),
            ("a", at(40.0, 20.0)),
            ("a", at(70.0, 20.0)),
        ]);
        assert_eq!(got.as_deref(), Some("a"));
        // equal ones go by name, whatever their order
        let got = named(&[("b", at(0.0, 30.0)), ("a", at(40.0, 30.0))]);
        assert_eq!(got.as_deref(), Some("a"));
        assert_eq!(named(&[("a", at(200.0, 30.0))]), None);
    }

    #[test]
    fn a_dropped_image_is_attached_and_any_other_file_is_refused() {
        let png = |n: usize| [b"\x89PNG\r\n\x1a\n".to_vec(), vec![0; n]].concat();
        let mut w = NewTask::default();
        (w.stage, w.title, w.root, w.reading) = (Stage::Open, "x".into(), "a".into(), 4);
        w.dropped(0, "a.png".into(), Ok(png(1)));
        assert!(!w.ready(), "it waits for the files that are read");
        w.dropped(0, "b.txt".into(), Ok(b"text".to_vec()));
        w.dropped(0, "c.png".into(), Ok(png(MOST)));
        w.dropped(0, "d.png".into(), Err("gone".into()));
        assert!(w.ready() && w.images.len() == 1);
        for part in ["`b.txt` is not attached: it is no PNG", "10 MB", "gone"] {
            assert!(w.why.contains(part), "{}", w.why);
        }
        // the bytes come after the line of the text
        let body = w.body(false);
        let at = body.iter().position(|b| *b == b'\n').unwrap();
        let head: serde_json::Value = serde_json::from_slice(&body[..at]).unwrap();
        assert_eq!(
            head["images"],
            serde_json::json!([{"name": "a.png", "size": 9}])
        );
        assert_eq!(body[at + 1..], png(1));
        // a file for a task that is created already is not for the next one
        w.created();
        w.dropped(0, "late.png".into(), Ok(png(1)));
        assert!(w.images.is_empty());
        for _ in 0..4 {
            w.dropped(1, "e.png".into(), Ok(png(MOST - 8)));
        }
        assert_eq!(w.images.len(), 3);
        assert!(w.why.contains("30 MB"));
    }

    #[test]
    fn the_links_offer_the_selected_tasks_then_the_newest_open_ones() {
        let input: Input = serde_json::from_str(
            r#"{"nodes":[{"id":11,"title":"the login page","state":"todo","root":"a"},
            {"id":12,"title":"a login","state":"done","root":"a"},
            {"id":13,"title":"colours","state":"backlog","root":"a"},
            {"id":14,"title":"other","state":"todo","root":"b"},
            {"id":15,"title":"notes","state":"todo","type":"job","root":"a"}]}"#,
        )
        .unwrap();
        let ids =
            |w: &NewTask| -> Vec<u64> { w.link_offers(&input).iter().map(|t| t.id).collect() };
        let mut w = NewTask::default();
        w.open("a".into(), vec![12, 14]);
        assert_eq!(ids(&w), [14, 12, 13, 11]);
        // a text finds a task of any project and any status, by its words or its id
        w.link_query = "login".into();
        assert_eq!(ids(&w), [12, 11]);
        w.link_query = "14".into();
        assert_eq!(ids(&w), [14]);
        // a task that is linked is not offered again, and each link goes under its kind
        w.links = vec![(Link::Before, 14), (Link::After, 11), (Link::Cause, 12)];
        assert!(ids(&w).is_empty());
        let body = w.body(false);
        let head: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let of = |k: &str| head[k][0].as_u64();
        assert_eq!(
            (of("after"), of("before"), of("cause")),
            (Some(11), Some(14), Some(12))
        );
    }

    #[test]
    fn a_project_is_held_by_the_nearest_registered_folder() {
        let roots = ["dev", "dev/tf", "~"].map(String::from);
        let of = |p| holder(p, &roots).map(String::as_str);
        assert_eq!(of("dev/tf"), Some("dev/tf"));
        assert_eq!(of("dev/tf/sub"), Some("dev/tf"));
        assert_eq!(of("dev/tfx"), Some("dev"));
        assert_eq!(of("other"), Some("~"));
        assert_eq!(of("/srv/x"), None);
        assert_eq!(holder("other", &roots[..2]), None);
    }
}
