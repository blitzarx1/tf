//! The window that creates a task: one modal in the middle of the page with the project, the type, the priority, the
//! title, the description, the tags, the links and the images that are dropped on the page while it is open. It is opened with ctrl+n or by the link in the right bar, and the server has
//! `tf new` write what it sends. While the description is typed the server has a small model propose the title, the
//! tags and the links (`propose`): the title is filled in until the owner types one, the others are offered. The project is there from the start: the one whose area takes the most of
//! the canvas (`largest`). A window that closes with a text in it hands it to the server, which keeps the last five
//! such unfinished tasks; the next window opens empty and offers them.
//!
//! The window has one size, and every part of it one place, whatever comes in: a row with nothing in it says what
//! comes there, a row with too much scrolls, and the names an input offers lie over the window.

use crate::app::{
    chip, fit, flat_input, flat_text, groom_model_row, hover, new_chip, plain_chip, send,
    title_count, Msg, NAMES,
};
use crate::model::{self, Input, Kind, Priority, Tag};
use crate::refs;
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
    /// It is closed, and waits for images that are still read before what was typed is kept.
    Leaving,
}

/// What the page asks the server about the unfinished tasks, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// The list of them.
    List,
    /// The bytes of the images of one.
    Images(u64),
    /// To put this one on the top: the body of `POST /drafts`.
    Keep(Vec<u8>),
}

/// An unfinished task the server keeps.
#[derive(Debug, Clone, Default, PartialEq)]
struct Kept {
    key: u64,
    root: String,
    kind: Kind,
    priority: Option<Priority>,
    title: String,
    desc: String,
    tags: Vec<String>,
    links: Vec<(Link, u64)>,
    model: String,
    /// The names and the sizes of its images.
    images: Vec<(String, usize)>,
}

impl Kept {
    fn parse(v: &serde_json::Value) -> Option<Kept> {
        let text = |name: &str| v[name].as_str().unwrap_or_default().to_string();
        let list = |name: &str| v[name].as_array().cloned().unwrap_or_default();
        let links = |link: Link, name: &str| {
            let ids = list(name).into_iter().filter_map(|x| x.as_u64());
            ids.map(|id| (link, id)).collect::<Vec<_>>()
        };
        let kind = text("type");
        let priority = text("priority");
        let tags = list("tags").into_iter();
        let image = |i: &serde_json::Value| {
            let size = usize::try_from(i["size"].as_u64()?).ok()?;
            Some((i["name"].as_str()?.to_string(), size))
        };
        Some(Kept {
            key: v["draft"].as_u64()?,
            root: text("root"),
            kind: Kind::ALL.into_iter().find(|k| k.name() == kind)?,
            priority: Priority::ALL.into_iter().find(|p| p.name() == priority),
            title: text("title"),
            desc: text("desc"),
            tags: tags.filter_map(|t| t.as_str().map(String::from)).collect(),
            links: [
                links(Link::After, "after"),
                links(Link::Before, "before"),
                links(Link::Cause, "cause"),
            ]
            .concat(),
            model: text("model"),
            images: list("images").iter().map(image).collect::<Option<_>>()?,
        })
    }

    /// What names it: its title, else the beginning of its description, else its project.
    fn name(&self) -> String {
        let line = |s: &str| s.lines().map(str::trim).find(|l| !l.is_empty()).map(cut);
        let name = line(&self.title).or_else(|| line(&self.desc));
        name.unwrap_or_else(|| self.root.clone())
    }

    /// What it holds, for the hover.
    fn says(&self) -> String {
        let mut out = format!("{} · {}", self.root, self.kind.name());
        match self.images.len() {
            0 => {}
            1 => out += " · 1 image",
            n => out += &format!(" · {n} images"),
        }
        for part in [&self.title, &self.desc] {
            if !part.trim().is_empty() {
                let start: String = part.trim().chars().take(400).collect();
                out += &format!("\n\n{start}");
            }
        }
        out
    }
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

/// The fewest characters of a description a model is asked about, and how long it rests before that, in seconds.
const ENOUGH: usize = 20;
const REST: f64 = 1.5;

/// What the model proposes for the task that is typed.
#[derive(Debug, Default)]
struct Proposed {
    title: String,
    tags: Vec<String>,
    /// The surest first, with how sure the model is, in percent.
    links: Vec<(Link, u64, u8)>,
}

/// The rows for the links the model advises: the server sends no more.
const ADVISED: usize = 5;

/// The width and the height of the window; a low or narrow page has a smaller one.
const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 800.0;

/// A row of the height `height` over the whole width, which keeps its place whatever is in it: what does not fit
/// scrolls sideways.
fn row<R>(ui: &mut egui::Ui, id: &str, height: f32, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let size = egui::vec2(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let part = egui::UiBuilder::new().id_salt(("row", id)).max_rect(rect);
    let mut part = ui.new_child(part);
    part.set_clip_rect(rect.intersect(ui.clip_rect()));
    part.style_mut().always_scroll_the_only_direction = true;
    let bar = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
    let area = egui::ScrollArea::horizontal()
        .id_salt(("scroll", id))
        .auto_shrink([false, false])
        .scroll_bar_visibility(bar);
    let shown = area.show(&mut part, |ui| {
        ui.horizontal_centered(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            content(ui)
        })
        .inner
    });
    shown.inner
}

/// Small and quiet: the name of a part, or what comes in an empty one.
pub(crate) fn quiet(text: &str) -> RichText {
    RichText::new(text).small().color(colors().muted)
}

/// The names an input offers, over the window and under the input `r`, while `open`.
fn over<R>(
    r: &egui::Response,
    open: bool,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    egui::Popup::from_response(r)
        .id(r.id.with("offers"))
        .open(open)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .align(egui::RectAlign::BOTTOM_START)
        .width(r.rect.width())
        .show(content)
}

/// What the proposals were asked for: the project, the type and the description.
type About = (String, Kind, String);

/// The beginning of a title, for a chip.
fn cut(title: &str) -> String {
    let mut start: String = title.chars().take(40).collect();
    if start.len() < title.len() {
        start.push('…');
    }
    start
}

/// The id and the beginning of the title of a task, for a chip.
fn short(id: u64, title: &str) -> String {
    format!("{id} {}", cut(title))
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
    /// None is set until the owner clicks one: the task counts as a medium one.
    pub priority: Option<Priority>,
    pub title: String,
    pub desc: String,
    pub tags: Vec<String>,
    /// The tasks it is linked with, in the order they were chosen; a task has one link at most.
    pub links: Vec<(Link, u64)>,
    /// The kind of the next link.
    link_as: Link,
    link_query: String,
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
    proposed: Proposed,
    /// The title that was filled in from a proposal: another one is of the owner, and stays.
    filled: String,
    /// What is typed now and since when, and what the model was asked about last.
    typed: (About, f64),
    asked: About,
    /// The model is asked now.
    proposing: bool,
    /// Why there is no proposal.
    unproposed: String,
    /// The unfinished tasks the server keeps, the last one first, and why it does not give or keep them.
    kept: Vec<Kept>,
    unkept: String,
    /// The key of the one that is typed on; 0 for a new one.
    draft: u64,
    /// The largest key this page gave.
    last_key: u64,
    /// The names and the sizes of the images of the picked one, until the server gave their bytes.
    fetching: Option<Vec<(String, usize)>>,
    /// What the page has to ask the server.
    pub asks: Vec<Ask>,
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
        match self.stage {
            Stage::Closed => self.stage = Stage::Asked,
            // it waits for its images: it is there again
            Stage::Leaving => self.stage = Stage::Open,
            _ => {}
        }
    }

    /// Nothing worth keeping is typed.
    fn is_empty(&self) -> bool {
        let text = self.title.trim().is_empty() && self.desc.trim().is_empty();
        text && self.tags.is_empty() && self.links.is_empty() && self.images.is_empty()
    }

    /// Asks the server to keep what is typed, on the top of the unfinished ones; an empty window is not kept.
    fn keep(&mut self, now_ms: u64) {
        if self.is_empty() {
            return;
        }
        if self.draft == 0 {
            self.last_key = now_ms.max(self.last_key + 1);
            self.draft = self.last_key;
        }
        self.asks.push(Ask::Keep(self.body(false)));
    }

    /// An empty window, closed; what comes late for this one does not reach it.
    fn clear(&mut self) {
        *self = NewTask {
            round: self.round + 1,
            kept: std::mem::take(&mut self.kept),
            unkept: std::mem::take(&mut self.unkept),
            last_key: self.last_key,
            asks: std::mem::take(&mut self.asks),
            ..NewTask::default()
        };
    }

    /// Closes the window and keeps what is typed, once its images are there.
    fn close(&mut self, now_ms: u64) {
        self.stage = Stage::Leaving;
        if self.reading == 0 && self.fetching.is_none() {
            self.keep(now_ms);
            self.clear();
        }
    }

    /// Goes on with the unfinished task `key`; what was typed before is kept.
    fn pick(&mut self, key: u64, roots: &[String], now_ms: u64) {
        let Some(k) = self.kept.iter().find(|k| k.key == key).cloned() else {
            return;
        };
        // before the other one is kept, which may push this one out
        if !k.images.is_empty() {
            self.asks.push(Ask::Images(key));
        }
        self.keep(now_ms);
        let root = match roots.contains(&k.root) {
            true => k.root,
            false => std::mem::take(&mut self.root),
        };
        self.clear();
        self.stage = Stage::Open;
        self.next = Some("description");
        (self.draft, self.root, self.kind) = (key, root, k.kind);
        self.priority = k.priority;
        (self.title, self.desc, self.groom_model) = (k.title, k.desc, k.model);
        (self.tags, self.links) = (k.tags, k.links);
        self.fetching = Some(k.images).filter(|i| !i.is_empty());
    }

    /// The server said which unfinished tasks it keeps, or why it does not.
    pub fn keeps(&mut self, said: Result<String, String>) {
        let list = said.and_then(|s| {
            serde_json::from_str::<Vec<serde_json::Value>>(&s).map_err(|_| "no answer".into())
        });
        match list {
            Ok(all) => {
                self.kept = all.iter().filter_map(Kept::parse).collect();
                self.unkept.clear();
            }
            Err(why) => self.unkept = why.trim().to_string(),
        }
    }

    /// The bytes of the images of the unfinished task `key` came, or why they do not.
    pub fn fetched(&mut self, key: u64, bytes: Result<Vec<u8>, String>, now_ms: u64) {
        if key != self.draft {
            return;
        }
        let Some(list) = self.fetching.take() else {
            return;
        };
        let cut = bytes.and_then(|bytes| {
            let (mut out, mut rest) = (Vec::new(), &bytes[..]);
            for (name, size) in list {
                let (own, left) = rest.split_at_checked(size).ok_or("they are not complete")?;
                let bytes = own.to_vec();
                out.push(Image { name, bytes });
                rest = left;
            }
            Ok(out)
        });
        match cut {
            Ok(images) => {
                // the ones that were dropped meanwhile come after
                self.images.splice(0..0, images);
            }
            Err(why) => {
                // the kept one has them still: this is another one from now on
                self.draft = 0;
                self.why = format!("its images are not there: {}", why.trim());
            }
        }
        if self.stage == Stage::Leaving {
            self.close(now_ms);
        }
    }

    /// The unfinished tasks as chips, the last one first: a click goes on with one.
    fn kept_ui(&mut self, ui: &mut egui::Ui, input: &Input, now_ms: u64) {
        let others = self.kept.iter().filter(|k| k.key != self.draft);
        let others: Vec<_> = others.map(|k| (k.key, k.name(), k.says())).collect();
        // files that are read now are for this one
        let free = self.stage == Stage::Open && self.reading == 0 && self.fetching.is_none();
        let mut picked = None;
        let height = ui.spacing().interact_size.y;
        row(ui, "unfinished", height, |ui| {
            ui.label(quiet("unfinished"));
            if !self.unkept.is_empty() {
                ui.label(quiet(&format!("they are not kept: {}", self.unkept)));
            } else if others.is_empty() {
                ui.label(quiet("a window you close with a text in it waits here").weak());
            }
            ui.add_enabled_ui(free, |ui| {
                for (key, name, says) in &others {
                    if hover(ui.add(plain_chip(name)), says).clicked() {
                        picked = Some(*key);
                    }
                }
            });
        });
        if let Some(key) = picked {
            self.pick(key, &input.roots, now_ms);
            ui.ctx().request_repaint();
        }
    }

    /// Opens the asked window for the project `root`.
    pub fn open(&mut self, root: String) {
        self.root = root;
        self.link_query.clear();
        self.linking = false;
        self.root_query.clear();
        (self.field, self.at) = (None, None);
        (self.stage, self.next) = (Stage::Open, Some("description"));
        self.why.clear();
        self.asks.push(Ask::List);
    }

    /// Opens the window for the project `root` with the link to the task `id` there. An open one stays as it is.
    pub fn open_linked(&mut self, root: String, link: Link, id: u64) {
        if self.is_open() {
            return;
        }
        self.open(root);
        self.links = vec![(link, id)];
    }

    /// What the model is asked at the time `now`, in seconds, once the description is long enough and rests: the
    /// number of the task and the body of `POST /propose`. One question at a time, and none twice.
    pub fn propose(&mut self, ctx: &egui::Context, now: f64) -> Option<(u64, String)> {
        let about = (self.root.clone(), self.kind, self.desc.trim().to_string());
        if about != self.typed.0 {
            self.typed = (about, now);
        }
        let (about, since) = &self.typed;
        let enough = about.2.chars().count() >= ENOUGH && !about.0.is_empty();
        if self.stage != Stage::Open || self.proposing || !enough || *about == self.asked {
            return None;
        }
        let left = REST - (now - since);
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            return None;
        }
        self.asked = about.clone();
        (self.proposing, self.unproposed) = (true, String::new());
        let body = serde_json::json!({
            "root": self.root,
            "type": self.kind.name(),
            "title": if self.title == self.filled { "" } else { self.title.trim() },
            "desc": self.desc,
            "tags": self.tags,
        });
        Some((self.round, body.to_string()))
    }

    /// The model answered about the task `round`: the JSON of its proposals, or why there are none. The ones for
    /// another task or another project are dropped.
    pub fn proposes(&mut self, round: u64, said: Result<String, String>) {
        if round != self.round {
            return;
        }
        self.proposing = false;
        let said = said.and_then(|s| {
            serde_json::from_str::<serde_json::Value>(&s).map_err(|_| "no answer".to_string())
        });
        let v = match said {
            _ if self.asked.0 != self.root => return,
            Ok(v) => v,
            Err(why) => {
                self.unproposed = why.trim().to_string();
                return;
            }
        };
        let list = |name: &str| v[name].as_array().cloned().unwrap_or_default();
        let link = |v: &serde_json::Value| {
            let link = match v["as"].as_str()? {
                "after" => Link::After,
                "before" => Link::Before,
                "cause" => Link::Cause,
                _ => return None,
            };
            let sure = u8::try_from(v["sure"].as_u64()?).ok()?;
            Some((link, v["id"].as_u64()?, sure))
        };
        let tags = list("tags").into_iter();
        self.proposed = Proposed {
            title: v["title"].as_str().unwrap_or("").to_string(),
            tags: tags.filter_map(|t| t.as_str().map(String::from)).collect(),
            links: list("links").iter().filter_map(link).collect(),
        };
    }

    /// Fills the proposed title in while the owner has typed none.
    fn fill_title(&mut self) {
        let own = !self.title.trim().is_empty() && self.title != self.filled;
        if !own && !self.proposed.title.is_empty() {
            self.title.clone_from(&self.proposed.title);
            self.filled.clone_from(&self.proposed.title);
        }
    }

    /// The proposed tags as chips in a row of their own: a click takes a dashed one, which stays where it is, and a
    /// second click gives it back.
    fn proposed_tags_ui(&mut self, ui: &mut egui::Ui, input: &Input) {
        let height = ui.spacing().interact_size.y;
        let mut clicked = None;
        row(ui, "advised tags", height, |ui| {
            ui.label(quiet("advised"));
            if self.proposed.tags.is_empty() {
                ui.label(quiet("the tags that fit the description").weak());
            }
            for t in &self.proposed.tags {
                let says = model::meaning(&input.tags, &self.root, t).unwrap_or_default();
                let c = match self.tags.contains(t) {
                    // with no border, as the dashed one: a pixel would move it
                    true => ui.add(chip(t, theme::tag(t)).stroke(egui::Stroke::NONE)),
                    false => new_chip(ui, t, theme::tag(t)),
                };
                if hover(c, says).clicked() {
                    clicked = Some(t.clone());
                }
            }
        });
        if let Some(t) = clicked {
            match self.tags.iter().position(|x| *x == t) {
                Some(at) => drop(self.tags.remove(at)),
                None => self.tags.push(t),
            }
        }
    }

    /// The proposed links, a row for each, the surest first: a click takes a dashed one, which stays where it is, and
    /// a second click gives it back.
    fn proposed_links_ui(&mut self, ui: &mut egui::Ui, input: &Input) {
        let height = ui.spacing().interact_size.y;
        let mut clicked = None;
        for i in 0..ADVISED {
            row(ui, &format!("advised link {i}"), height, |ui| {
                let Some((link, other, sure)) = self.proposed.links.get(i).copied() else {
                    if i == 0 {
                        ui.label(quiet("advised"));
                        let text = "up to five tasks this one may be tied to, the surest first";
                        ui.label(quiet(text).weak());
                    }
                    return;
                };
                let size = egui::vec2(34.0, height);
                let (at, percent) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter().text(
                    at.right_center(),
                    egui::Align2::RIGHT_CENTER,
                    format!("{sure}%"),
                    egui::TextStyle::Small.resolve(ui.style()),
                    colors().muted,
                );
                percent.on_hover_text("how sure the model is");
                let task = input.nodes.iter().find(|t| t.id == other);
                let title = task.map_or("", |t| t.title.as_str());
                let text = format!("{} {}", link.name(), short(other, title));
                let color = task.map_or(colors().muted, model::Task::color);
                let c = match self.links.iter().any(|x| x.1 == other) {
                    true => ui.add(chip(&text, color).stroke(egui::Stroke::NONE)),
                    false => new_chip(ui, &text, color),
                };
                refs::hover_card(&c, input, other);
                if c.clicked() {
                    clicked = Some((link, other));
                }
            });
        }
        if let Some((link, other)) = clicked {
            match self.links.iter().position(|x| x.1 == other) {
                Some(at) => drop(self.links.remove(at)),
                None => self.links.push((link, other)),
            }
        }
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
                // what was proposed is of the other project
                if self.root != name {
                    self.proposed = Proposed::default();
                }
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
        let mut out = None;
        let height = ui.spacing().interact_size.y;
        let name = match field {
            Field::Project => "project",
            Field::Tags => "tags",
        };
        row(ui, name, height, |ui| {
            ui.label(quiet(name));
            match field {
                Field::Project if self.root.is_empty() => {}
                Field::Project => {
                    let sense = egui::Sense::hover();
                    ui.add(chip(&self.root, color(&self.root)).sense(sense))
                        .on_hover_text("the task goes to the `tf.md` of this project");
                }
                Field::Tags if self.tags.is_empty() => {
                    ui.label(quiet("none yet: find one below, or take an advised one").weak());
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
            }
        });
        if let Some(i) = out {
            self.tags.remove(i);
        }
        let query = match field {
            Field::Project => &mut self.root_query,
            Field::Tags => &mut self.tag_query,
        };
        let typed = flat_input(ui, query, hint, id);
        if typed.changed() {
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
        let some = !offers.is_empty() || field == Field::Project;
        let shown = over(&typed, some, |ui| {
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
        });
        // a click beside the names and the input closes them
        if !has && shown.is_none_or(|s| s.response.clicked_elsewhere()) {
            self.field = None;
        }
        let empty = match field {
            Field::Project => self.root_query.trim().is_empty(),
            Field::Tags => self.tag_query.trim().is_empty(),
        };
        if enter {
            if !empty || self.at.is_some() {
                let at = self.at.unwrap_or(0);
                taken = offers.into_iter().nth(at).map(|(name, _)| name);
            } else if field == Field::Project {
                self.next = Some("description");
            }
        }
        if let Some(name) = taken {
            self.take(field, name);
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
    }

    /// The tasks the input of the links finds for its text, the closest first; none with no text. A task that is
    /// linked already is none of them, nor is a card of a plan.
    fn link_offers<'a>(&self, input: &'a Input) -> Vec<&'a model::Task> {
        let query = self.link_query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        let free = |t: &&model::Task| t.plan.is_none() && !self.links.iter().any(|l| l.1 == t.id);
        let all = input.nodes.iter().filter(free);
        let mut found: Vec<_> = all
            .filter_map(|t| Some((tf_search::task(query, &t.name(), &t.title, &t.body)?, t)))
            .collect();
        found.sort_by_key(|(fits, t)| (*fits, std::cmp::Reverse(t.id)));
        found.into_iter().map(|(_, t)| t).take(NAMES).collect()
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
        let height = ui.spacing().interact_size.y;
        row(ui, "links", height, |ui| {
            ui.label(quiet("links"));
            if self.links.is_empty() {
                ui.label(quiet("none yet: find a task below, or take an advised one").weak());
            }
            for (i, (link, other)) in self.links.iter().enumerate() {
                let task = input.nodes.iter().find(|t| t.id == *other);
                let title = task.map_or("", |t| t.title.as_str());
                let text = format!("{} {} ×", link.name(), short(*other, title));
                let color = task.map_or(colors().muted, model::Task::color);
                let c = ui.add(chip(&text, color));
                refs::hover_card(&c, input, *other);
                if c.clicked() {
                    out = Some(i);
                }
            }
        });
        if let Some(i) = out {
            self.links.remove(i);
        }
        row(ui, "kinds", height, |ui| {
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
        let typed = flat_input(ui, &mut self.link_query, "find a task by words or id", id);
        if typed.changed() {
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
        let some = !self.link_query.trim().is_empty();
        let shown = over(&typed, some, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, t) in offers.iter().enumerate() {
                    let mut c = chip(&short(t.id, &t.title), t.color());
                    if self.at == Some(i) {
                        c = c.stroke(egui::Stroke::new(2.0, colors().gold));
                    }
                    let c = ui.add(c);
                    refs::hover_card(&c, input, t.id);
                    if c.clicked() {
                        taken = Some(t.id);
                    }
                }
                if offers.is_empty() {
                    ui.weak("no such task");
                }
            });
        });
        if !has && shown.is_none_or(|s| s.response.clicked_elsewhere()) {
            self.linking = false;
        }
        if enter {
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

    /// The types, of which one is always on: it has its colour, and a click on another one takes it. After them the
    /// priorities, of which one may be on: a second click on it takes it off.
    fn kind_ui(&mut self, ui: &mut egui::Ui) {
        let height = ui.spacing().interact_size.y;
        row(ui, "type", height, |ui| {
            ui.label(quiet("type"));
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
            ui.add_space(8.0);
            ui.label(quiet("priority"));
            ui.add_enabled_ui(self.kind != Kind::Job, |ui| {
                for p in Priority::ALL {
                    let on = self.set_priority() == Some(p);
                    let b = match on {
                        true => chip(p.name(), p.color()),
                        false => plain_chip(p.name()),
                    };
                    let says = match on {
                        true => "a click takes the priority off",
                        false => "how much you want it; with none it counts as medium",
                    };
                    let b = ui.add(b).on_hover_text(says);
                    if b.on_disabled_hover_text("a job has no priority").clicked() {
                        self.priority = Some(p).filter(|_| !on);
                    }
                }
            });
        });
    }

    /// The priority the task gets: a job has none, whatever was picked before it was one.
    fn set_priority(&self) -> Option<Priority> {
        self.priority.filter(|_| self.kind != Kind::Job)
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
    pub fn dropped(
        &mut self,
        round: u64,
        name: String,
        bytes: Result<Vec<u8>, String>,
        now_ms: u64,
    ) {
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
        if self.stage == Stage::Leaving {
            self.close(now_ms);
        }
    }

    /// The images as chips, where a click takes one out, and where to drop one.
    fn images_ui(&mut self, ui: &mut egui::Ui) {
        let over = ui.input(|i| !i.raw.hovered_files.is_empty());
        let mut out = None;
        let height = ui.spacing().interact_size.y;
        row(ui, "images", height, |ui| {
            ui.label(quiet("images"));
            for (i, image) in self.images.iter().enumerate() {
                let c = chip(&format!("{} ×", image.name), colors().teal);
                let size = image.bytes.len().div_ceil(1024);
                if hover(ui.add(c), &format!("{size} KB: a click takes it out")).clicked() {
                    out = Some(i);
                }
            }
            let reading = self.reading + usize::from(self.fetching.is_some());
            let (text, color) = match (over, reading) {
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
            "draft": (self.draft != 0).then_some(self.draft),
            "root": self.root,
            "type": self.kind.name(),
            "priority": self.set_priority().map(Priority::name),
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
    pub fn ui(&mut self, ctx: &egui::Context, input: &Input, now_ms: u64) -> Option<Vec<u8>> {
        self.drops(ctx);
        if !matches!(self.stage, Stage::Open | Stage::Sent) {
            return None;
        }
        let key = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if key(egui::Modifiers::NONE, Key::Escape) && self.stage == Stage::Open {
            self.close(now_ms);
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
        let width = (page.width() - 48.0).clamp(200.0, WIDTH);
        let mut cancel = false;
        let frame = egui::Frame::popup(&ctx.global_style()).inner_margin(14.0);
        let modal = egui::Modal::new(egui::Id::unique("new-task")).frame(frame);
        modal.show(ctx, |ui| {
            ui.set_width(width);
            let height = ui.spacing().interact_size.y;
            let top = ui.cursor().top();
            ui.label(RichText::new("new task").strong());
            self.kept_ui(ui, input, now_ms);
            ui.separator();
            let head = ui.cursor().top() - top;
            // what stands under the fields: the error, the models and the buttons, with their gaps
            let foot = 5.0 * height + 40.0;
            let most = ((page.height() - 76.0).min(HEIGHT) - head - foot).max(80.0);
            let scroll = egui::ScrollArea::vertical()
                .max_height(most)
                .min_scrolled_height(most)
                .auto_shrink([false, false]);
            scroll.show(ui, |ui| {
                ui.add_enabled_ui(self.stage == Stage::Open, |ui| {
                    self.pick_ui(ui, Field::Project, input);
                    ui.add_space(4.0);
                    self.kind_ui(ui);
                    ui.add_space(4.0);
                    ui.label(quiet("description"));
                    let hint = "what is wanted and why, in markdown";
                    let rows = 6;
                    // a longer text scrolls in it
                    let line = ui.text_style_height(&egui::TextStyle::Body);
                    let room = egui::vec2(ui.available_width(), rows as f32 * line + 16.0);
                    let desc = ui.allocate_ui(room, |ui| {
                        ui.set_min_size(room);
                        let area = egui::ScrollArea::vertical()
                            .id_salt("description")
                            .max_height(room.y)
                            .auto_shrink([false, false]);
                        let desc = &mut self.desc;
                        let of = area.show(ui, |ui| {
                            flat_text(ui, desc, hint, input_id("description"), rows)
                        });
                        of.inner
                    });
                    let desc = desc.inner;
                    let says = match self.proposing {
                        true => "proposing a title, tags and links …".to_string(),
                        false if !self.unproposed.is_empty() => {
                            format!("no proposal: {}", self.unproposed)
                        }
                        false => {
                            "a small model advises a title, tags and links once you pause".into()
                        }
                    };
                    row(ui, "model", height, |ui| ui.label(quiet(&says)));
                    let id = input_id("title");
                    // taken before the inputs, for the tags would get it too
                    let enter = ui.memory(|m| m.has_focus(id))
                        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
                    if !ui.memory(|m| m.has_focus(id)) {
                        self.fill_title();
                    }
                    title_count(ui, "title", &self.title);
                    let hint = "what is wanted, as the title of a commit";
                    let title = flat_input(ui, &mut self.title, hint, id);
                    if enter {
                        self.next = Some("tags");
                    }
                    if title.has_focus() || desc.has_focus() {
                        (self.field, self.linking) = (None, false);
                    }
                    ui.add_space(4.0);
                    self.pick_ui(ui, Field::Tags, input);
                    self.proposed_tags_ui(ui, input);
                    ui.add_space(4.0);
                    self.links_ui(ui, input);
                    self.proposed_links_ui(ui, input);
                    ui.add_space(4.0);
                    self.images_ui(ui);
                });
            });
            let size = egui::vec2(ui.available_width(), 2.0 * height);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let mut part = ui.new_child(egui::UiBuilder::new().id_salt("why").max_rect(rect));
            let area = egui::ScrollArea::vertical()
                .id_salt("why")
                .max_height(size.y);
            area.show(&mut part, |ui| {
                let why = RichText::new(&self.why).color(colors().orange);
                ui.add(egui::Label::new(why).wrap());
            });
            ui.add_enabled_ui(self.stage == Stage::Open, |ui| {
                row(ui, "grooming", height, |ui| {
                    ui.label(quiet("for the grooming:"));
                    groom_model_row(ui, &input.models, &mut self.groom_model);
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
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
                let open = self.stage != Stage::Sent;
                let b = ui.add_enabled(open, egui::Button::new("cancel"));
                cancel = b.on_hover_text("esc").clicked();
                if !open {
                    ui.weak("is written …");
                }
            });
        });
        keep_keys(ctx);
        if self.next.is_some() && self.stage == Stage::Open {
            ctx.request_repaint();
        }
        if cancel {
            self.close(now_ms);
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
        let there = self.reading == 0 && self.fetching.is_none();
        self.stage == Stage::Open && typed && there
    }

    /// The task is written: the window closes and is empty the next time.
    pub fn created(&mut self) {
        let key = self.draft;
        self.kept.retain(|k| k.key != key);
        self.clear();
    }

    /// The task is not written: the window stays, with all that was typed.
    pub fn refused(&mut self, why: &str) {
        (self.stage, self.why) = (Stage::Open, why.trim().to_string());
    }
}

/// The keys, the text and the wheel of this frame stop at the window.
pub(crate) fn keep_keys(ctx: &egui::Context) {
    ctx.input_mut(|i| {
        i.events
            .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
        i.smooth_scroll_delta = egui::Vec2::ZERO;
    });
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
        w.dropped(0, "a.png".into(), Ok(png(1)), 0);
        assert!(!w.ready(), "it waits for the files that are read");
        w.dropped(0, "b.txt".into(), Ok(b"text".to_vec()), 0);
        w.dropped(0, "c.png".into(), Ok(png(MOST)), 0);
        w.dropped(0, "d.png".into(), Err("gone".into()), 0);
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
        w.dropped(0, "late.png".into(), Ok(png(1)), 0);
        assert!(w.images.is_empty());
        for _ in 0..4 {
            w.dropped(1, "e.png".into(), Ok(png(MOST - 8)), 0);
        }
        assert_eq!(w.images.len(), 3);
        assert!(w.why.contains("30 MB"));
    }

    #[test]
    fn the_links_find_a_task_by_its_words_or_its_id_and_offer_nothing_before() {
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
        w.open("a".into());
        assert!(ids(&w).is_empty());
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
    fn a_description_that_rests_is_asked_about_once_and_an_answer_for_another_task_is_dropped() {
        let ctx = egui::Context::default();
        let mut w = NewTask::default();
        w.open("a".into());
        w.desc = "too short".into();
        assert_eq!((w.propose(&ctx, 0.0), w.propose(&ctx, 9.0)), (None, None));
        w.desc = "the login page is slow".into();
        assert_eq!(w.propose(&ctx, 10.0), None);
        // a key starts the rest again
        w.desc.push('!');
        assert_eq!(w.propose(&ctx, 11.0), None);
        assert_eq!(w.propose(&ctx, 12.0), None);
        let (round, body) = w.propose(&ctx, 12.5).unwrap();
        let body: serde_json::Value = serde_json::from_str(&body).unwrap();
        let want = serde_json::json!({"root": "a", "type": "task", "title": "", "desc": "the login page is slow!", "tags": []});
        assert_eq!((round, body), (0, want));
        // one at a time; what was typed meanwhile is asked about after the answer
        w.desc.push('?');
        assert_eq!((w.propose(&ctx, 13.0), w.propose(&ctx, 20.0)), (None, None));
        let said = |title: &str| {
            Ok(format!(
                r#"{{"title":"{title}","tags":["ui"],"links":[{{"id":3,"as":"after","sure":90}},{{"id":4,"as":"before","sure":20}}]}}"#
            ))
        };
        w.proposes(0, said("one"));
        assert_eq!(
            w.proposed.links,
            [(Link::After, 3, 90), (Link::Before, 4, 20)]
        );
        assert!(w.tags.is_empty() && w.links.is_empty());
        assert!(w.propose(&ctx, 21.0).is_some());
        // the title follows the proposals until the owner types one
        w.fill_title();
        assert_eq!(w.title, "one");
        w.proposes(0, said("two"));
        w.fill_title();
        assert_eq!(w.title, "two");
        w.title = "mine".into();
        w.proposes(0, said("three"));
        w.fill_title();
        assert_eq!(w.title, "mine");
        // a failure says why, and is not asked again for the same text
        w.proposes(0, Err("the hook is off\n".into()));
        assert_eq!(w.unproposed, "the hook is off");
        assert_eq!(w.propose(&ctx, 99.0), None);
        // another project asks anew, and has nothing of the first one
        w.take(Field::Project, "b".into());
        assert!(w.proposed.tags.is_empty());
        w.proposes(0, said("late"));
        assert!(w.proposed.tags.is_empty());
        assert_eq!(w.propose(&ctx, 100.0), None);
        assert!(w.propose(&ctx, 102.0).is_some());
        w.created();
        w.proposes(0, said("late"));
        assert!(w.proposed.title.is_empty());
    }

    /// What the server lists after it kept the bodies `asks` hold, the last one first.
    fn listed(asks: &[Ask]) -> String {
        let heads = asks.iter().rev().filter_map(|a| match a {
            Ask::Keep(body) => {
                let line = body.split(|b| *b == b'\n').next()?;
                serde_json::from_slice(line).ok()
            }
            _ => None,
        });
        serde_json::Value::Array(heads.collect()).to_string()
    }

    #[test]
    fn a_closed_window_is_kept_and_a_picked_one_comes_back_whole() {
        let png = |n: u8| [b"\x89PNG\r\n\x1a\n".to_vec(), vec![n]].concat();
        let roots = ["a", "b"].map(String::from);
        let mut w = NewTask::default();
        w.open("a".into());
        assert_eq!(std::mem::take(&mut w.asks), [Ask::List]);
        // nothing is typed: nothing is kept
        w.close(5);
        assert!(w.asks.is_empty() && !w.is_open());
        w.open("a".into());
        w.asks.clear();
        (w.title, w.desc, w.kind) = ("one".into(), "why".into(), Kind::Bug);
        w.priority = Some(Priority::High);
        (w.tags, w.links) = (vec!["ui".into()], vec![(Link::Before, 4)]);
        w.images = [1, 2]
            .map(|n| Image {
                name: format!("{n}.png"),
                bytes: png(n),
            })
            .into();
        // a file is still read: it is kept with it
        let round = w.round;
        w.reading = 1;
        w.close(7);
        assert!(w.asks.is_empty() && w.stage == Stage::Leaving);
        w.dropped(round, "3.png".into(), Ok(png(3)), 7);
        assert!(!w.is_open() && w.title.is_empty());
        let one = std::mem::take(&mut w.asks);
        w.keeps(Ok(listed(&one)));
        assert_eq!(w.kept[0].images.len(), 3);
        // another one is typed, and the first is picked: its images are asked for before the other is kept
        w.open("b".into());
        w.asks.clear();
        w.desc = "\ntwo\nmore".into();
        w.pick(7, &roots, 7);
        let asks = std::mem::take(&mut w.asks);
        assert!(matches!(&asks[..], [Ask::Images(7), Ask::Keep(_)]));
        w.keeps(Ok(listed(&[one[0].clone(), asks[1].clone()])));
        assert_eq!(w.kept[0].name(), "two");
        assert_eq!(w.kept[0].key, 8, "a key is given once");
        assert_eq!((w.root.as_str(), w.title.as_str()), ("a", "one"));
        assert_eq!((w.desc.as_str(), w.kind), ("why", Kind::Bug));
        assert_eq!(w.priority, Some(Priority::High));
        assert_eq!(
            (&w.tags[..], &w.links[..]),
            (&["ui".into()][..], &[(Link::Before, 4)][..])
        );
        assert!(!w.ready(), "its images are not there");
        w.fetched(7, Ok([png(1), png(2), png(3)].concat()), 9);
        assert!(w.ready() && w.images[2].bytes == png(3) && w.images[2].name == "3.png");
        // it keeps its key, and its task takes it out of the list
        w.close(9);
        assert_eq!(listed(&w.asks), listed(&one));
        w.pick(7, &roots, 9);
        w.created();
        assert!(w.kept.iter().all(|k| k.key != 7));
    }

    #[test]
    fn a_picked_task_whose_images_or_project_are_gone_does_not_replace_the_kept_one() {
        let mut w = NewTask::default();
        let kept = r#"[{"draft":3,"root":"gone","type":"task","title":"x","images":[{"name":"i.png","size":9}]}]"#;
        w.keeps(Ok(kept.into()));
        w.open("a".into());
        w.pick(3, &["a".to_string()], 1);
        assert_eq!(w.root, "a");
        w.fetched(3, Err("gone".into()), 1);
        assert!(w.why.contains("gone") && w.draft == 0 && w.ready());
        w.keeps(Err("no store".into()));
        assert_eq!((w.unkept.as_str(), w.kept.len()), ("no store", 1));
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
